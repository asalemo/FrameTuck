use crate::media::{Result, cmd, err};
use semver::Version;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::Write;
const VERSION: &str = env!("CARGO_PKG_VERSION");

// The diagnostic is assembled exclusively from typed counters, numeric version
// prefixes, detected features and fixed backend labels. Never serialize a job,
// tool stderr, system paths, user profile or media metadata.
#[derive(Deserialize, Default)]
pub struct Counters {
    completed: u32,
    failed: u32,
    pending: u32,
}
fn numeric_version(report: &Value, key: &str) -> Option<String> {
    let s = report[key].as_str()?.trim_start_matches('n');
    let value = s
        .chars()
        .take(24)
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect::<String>();
    if value.is_empty() { None } else { Some(value) }
}
fn build_report(counts: Counters, runtime: Value, filters: (bool, bool), tests: Value) -> Value {
    json!({"application":"FrameTuck","version":VERSION,"os":std::env::consts::OS,
        "architecture":std::env::consts::ARCH,"logicalThreads":std::thread::available_parallelism().ok().map(|n|n.get()),
        "ffmpeg":numeric_version(&runtime,"ffmpeg"),"ffprobe":numeric_version(&runtime,"ffprobe"),
        "ssim":filters.0,"vmaf":filters.1,"hardware":tests,
        "history":{"completed":counts.completed,"failed":counts.failed,"pending":counts.pending}})
}
static TESTS: std::sync::Mutex<Value> = std::sync::Mutex::new(Value::Null);
pub fn remember(codec: &str, tests: &[Value]) {
    if !matches!(codec, "h264" | "hevc" | "av1" | "vp9") {
        return;
    }
    let checked = tests
        .iter()
        .filter_map(|r| {
            let name = r["mode"].as_str()?;
            if !crate::media::engines(codec).contains(&name) {
                return None;
            }
            Some(json!({"encoder":name,"ms":r["ms"].as_u64(),"ok":r["ms"].is_number()}))
        })
        .collect::<Vec<_>>();
    if let Ok(mut state) = TESTS.lock() {
        *state = json!({"codec":codec,"test":checked})
    }
}
fn save_report(dir: &std::path::Path, info: &Value) -> Result<std::path::PathBuf> {
    let mut file = tempfile::Builder::new()
        .prefix("FrameTuck-diagnostic-")
        .suffix(".json")
        .tempfile_in(dir)
        .map_err(err)?;
    file.write_all(&serde_json::to_vec_pretty(info).map_err(err)?)
        .map_err(err)?;
    let (_, path) = file.keep().map_err(err)?;
    Ok(path)
}

#[tauri::command]
pub async fn health_report(window: tauri::Window, counts: Counters, save: bool) -> Result<Value> {
    let job = crate::Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        let runtime = crate::media::runtime_check().unwrap_or(Value::Null);
        let info = build_report(
            counts,
            runtime,
            crate::media::filters_available(),
            TESTS.lock().map_err(err)?.clone(),
        );
        if !save {
            return Ok(info);
        }
        let base = crate::select_path(&window, false)?;
        if base.is_empty() {
            return Ok(Value::Null);
        }
        Ok(json!(save_report(std::path::Path::new(&base), &info)?))
    })
    .await
    .map_err(err)?
}

// No repository is set in pre-publication builds. Only an explicit check
// contacts GitHub. No browser-supplied arbitrary URL, tag command or executable.
fn repository(repo: &str) -> Result<&str> {
    let valid = |s: &str| {
        !s.is_empty()
            && s.len() <= 100
            && !s.starts_with('.')
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    };
    if let Some((owner, name)) = repo.split_once('/')
        && valid(owner)
        && valid(name)
        && owner.len() <= 39
        && !owner.contains(['.', '_'])
        && !owner.starts_with('-')
        && !owner.ends_with('-')
    {
        Ok(repo)
    } else {
        Err("Dépôt invalide".into())
    }
}
fn release(data: &Value) -> Result<Value> {
    let bad = "Version indisponible";
    if data["draft"] != false || data["prerelease"] != false {
        return Err(bad.into());
    }
    let tag = data["tag_name"].as_str().ok_or(bad)?;
    let next = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).map_err(|_| bad)?;
    if !next.pre.is_empty() {
        return Err(bad.into());
    }
    let installed = Version::parse(VERSION).map_err(err)?;
    Ok(
        json!({"installed":VERSION,"latest":next.to_string(),"available":next.cmp_precedence(&installed).is_gt()}),
    )
}
#[tauri::command]
pub async fn check_release(repo: String) -> Result<Value> {
    let name = repository(&repo)?.to_string();
    tauri::async_runtime::spawn_blocking(move || {
        let url = format!("https://api.github.com/repos/{name}/releases/latest");
        let bad = "Version indisponible";
        let result = cmd(if cfg!(windows) { "curl.exe" } else { "curl" })
            .args([
                "-q",
                "--silent",
                "--fail",
                "--proto",
                "=https",
                "--max-filesize",
                "2097152",
                "--connect-timeout",
                "5",
                "--max-time",
                "12",
                "--user-agent",
                concat!("FrameTuck/", env!("CARGO_PKG_VERSION")),
                "-H",
                "Accept: application/vnd.github+json",
                &url,
            ])
            .output()
            .map_err(|_| bad)?;
        if !result.status.success() || result.stdout.len() > 2097152 {
            return Err(bad.into());
        }
        release(&serde_json::from_slice(&result.stdout).map_err(|_| bad)?)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
pub fn release_page(repo: String) -> Result<()> {
    let url = format!("https://github.com/{}/releases/latest", repository(&repo)?);
    open_page(&url)
}

#[tauri::command]
pub fn download_tools() -> Result<()> {
    open_page("https://ffmpeg.org/download.html")
}

fn open_page(url: &str) -> Result<()> {
    #[cfg(windows)]
    let mut c = cmd("rundll32.exe");
    #[cfg(windows)]
    c.arg("url.dll,FileProtocolHandler");
    #[cfg(target_os = "macos")]
    let mut c = cmd("open");
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut c = cmd("xdg-open");
    c.arg(url).spawn().map_err(err)?;
    Ok(())
}

#[tauri::command]
pub async fn notify_batch(message: String) -> Result<()> {
    if message.chars().count() > 220 || message.chars().any(|c| c.is_control()) {
        return Err("Sélection invalide".into());
    }
    if cfg!(any(test, feature = "smoke")) {
        return Ok(());
    }
    tauri::async_runtime::spawn_blocking(move||{
        #[cfg(windows)]
        let result=cmd("powershell.exe").args(["-NoProfile","-NonInteractive","-STA","-Command",r#"
            $ErrorActionPreference='Stop'
            Add-Type -AssemblyName System.Windows.Forms
            Add-Type -AssemblyName System.Drawing
            $tray=New-Object System.Windows.Forms.NotifyIcon
            try {
                $tray.Icon=[Drawing.SystemIcons]::Information
                $tray.Text='FrameTuck'
                $tray.Visible=$true
                $tray.ShowBalloonTip(5000,'FrameTuck',$env:FRAMETUCK_NOTICE,[Windows.Forms.ToolTipIcon]::Info)
                Start-Sleep -Seconds 6
            } finally { $tray.Dispose() }
        "#]).env("FRAMETUCK_NOTICE",message).status();
        #[cfg(target_os="macos")]
        let result=cmd("osascript").args(["-e",r#"display notification (system attribute "FRAMETUCK_NOTICE") with title "FrameTuck""#]).env("FRAMETUCK_NOTICE",message).status();
        #[cfg(not(any(windows,target_os="macos")))]
        let result=cmd("notify-send").args(["--","FrameTuck",&message]).status();
        if result.is_ok_and(|s|s.success()){Ok(())}else{Err("Notification indisponible".into())}
    }).await.map_err(err)?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_update_comparison_is_local_and_restricted() {
        for value in [
            "user/repo/extra",
            "../x",
            "https://example.net/x",
            "a/repo?x",
            "a/x y",
            "name/-/x",
        ] {
            assert!(repository(value).is_err())
        }
        assert!(repository("my-org/FrameTuck").is_ok());
        let release_data = |v: &str| json!({"tag_name":v,"draft":false,"prerelease":false});
        assert_eq!(
            release(&release_data(&format!(
                "v{}.0.0",
                semver::Version::parse(VERSION).unwrap().major + 1
            )))
            .unwrap()["available"],
            true
        );
        assert_eq!(release(&release_data(VERSION)).unwrap()["available"], false);
        assert!(release(&release_data("v2.0.0-rc.1")).is_err());
        assert!(release(&release_data("download")).is_err());
    }
    #[test]
    fn export_omits_paths_and_errors() {
        let dir = tempfile::tempdir().unwrap();
        remember(
            "hevc",
            &[
                json!({"mode":"cpu","error":"private/sample.mp4"}),
                json!({"mode":"private","ms":1}),
            ],
        );
        let info = build_report(
            Counters::default(),
            json!({"ffmpeg":"8.1-private","directory":"private/path","ffprobe":"private"}),
            (true, false),
            TESTS.lock().unwrap().clone(),
        );
        let name = save_report(dir.path(), &info).unwrap();
        let data = std::fs::read_to_string(name).unwrap();
        assert!(!data.contains("private") && !data.contains(".mp4"));
        assert_eq!(info["ffmpeg"], "8.1");
        assert_eq!(info["hardware"]["test"][0]["ok"], false)
    }
}
