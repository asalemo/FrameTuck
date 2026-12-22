//! Desktop fallback only. Never download during CLI use or --check.
use super::*;
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::Path};

const DOWNLOAD: &str = "Téléchargement impossible";
const INTEGRITY: &str = "Archive non vérifiée";
const EXTRACT: &str = "Installation impossible";
const UNAVAILABLE: &str = "Installation manuelle requise";

struct Package {
    url: String,
    digest: &'static str,
    prefix: &'static str,
}

fn package(os: &str, arch: &str) -> Result<Package> {
    if (os, arch) == ("windows", "x86_64") {
        return Ok(Package{
   url:"https://github.com/GyanD/codexffmpeg/releases/download/8.1.2/ffmpeg-8.1.2-essentials_build.zip".into(),
   digest:"db580001caa24ac104c8cb856cd113a87b0a443f7bdf47d8c12b1d740584a2ec",
   prefix:"ffmpeg-8.1.2-essentials_build/bin/",
  });
    }
    let (suffix, digest) = match (os, arch) {
        ("windows", "aarch64") => (
            "winarm64-clang-gpl.zip",
            "e1e0373cb989440590ce2d124f40988e3165ed338971ae14a97476cd61284785",
        ),
        ("linux", "x86_64") => (
            "linux64-gpl.tar.xz",
            "1df84d04c4322902dba81c290508cdf3d89524d210b9fe03154bea6c4e3bfbb6",
        ),
        ("linux", "aarch64") => (
            "linuxarm64-gpl.tar.xz",
            "6522585818059cc886363fb1dee86ac9b8579fec3b914337fb92974ef9eb9884",
        ),
        ("macos", "aarch64") => (
            "macarm64-gpl.tar.xz",
            "d898cc819e7c4e9219d6410ddbdaada0838f14bec6ff89e283639915394cb43f",
        ),
        ("macos", "x86_64") => (
            "mac64-gpl.tar.xz",
            "d394180f1155f84857544a48a99869f5741ccc50c5a1f73d2797429a2b326448",
        ),
        _ => return Err(UNAVAILABLE.into()),
    };
    Ok(Package {
        url: format!(
            "https://github.com/jellyfin/jellyfin-ffmpeg/releases/download/v8.1.3-2/jellyfin-ffmpeg_8.1.3-2_portable_{suffix}"
        ),
        digest,
        prefix: "",
    })
}
fn utility(name: &str) -> Result<std::process::Command> {
    #[cfg(windows)]
    let path = PathBuf::from(std::env::var_os("SystemRoot").ok_or(EXTRACT)?)
        .join("System32")
        .join(format!("{name}.exe"));
    #[cfg(not(windows))]
    let path = Path::new("/usr/bin").join(name);
    if !path.is_absolute() || !path.is_file() {
        return Err(EXTRACT.into());
    }
    Ok(media::cmd(path.to_str().ok_or(EXTRACT)?))
}
fn verify(file: &Path, digest: &str) -> Result<()> {
    let mut hash = Sha256::new();
    let mut input = fs::File::open(file).map_err(|_| INTEGRITY)?;
    let mut buf = [0u8; 65536];
    loop {
        let n = input.read(&mut buf).map_err(|_| INTEGRITY)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    use std::fmt::Write;
    let mut actual = String::new();
    for b in hash.finalize() {
        write!(actual, "{b:02x}").unwrap();
    }
    if actual != digest {
        return Err(INTEGRITY.into());
    }
    Ok(())
}
fn fetch(pkg: &Package, path: &Path) -> Result<()> {
    let r = utility("curl")?
        .args([
            "-q",
            "--fail",
            "--silent",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "5",
            "--connect-timeout",
            "12",
            "--max-time",
            "240",
            "--max-filesize",
            "140000000",
            "--output",
        ])
        .arg(path)
        .arg(&pkg.url)
        .status();
    if !r.is_ok_and(|s| s.success()) {
        return Err(DOWNLOAD.into());
    }
    Ok(())
}
fn extract(pkg: &Package, archive: &Path, dest: &Path) -> Result<()> {
    verify(archive, pkg.digest)?;
    fs::create_dir_all(dest).map_err(|_| EXTRACT)?;
    let mut tar = utility("tar")?;
    tar.env_remove("TAR_OPTIONS")
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(dest);
    let names = ["ffmpeg", "ffprobe"].map(|s| format!("{s}{}", std::env::consts::EXE_SUFFIX));
    for n in &names {
        tar.arg(format!("{}{n}", pkg.prefix));
    }
    if !tar.status().is_ok_and(|s| s.success()) {
        return Err(EXTRACT.into());
    }
    for n in names {
        let source = dest.join(pkg.prefix).join(&n);
        let meta = source.symlink_metadata().map_err(|_| EXTRACT)?;
        if !meta.is_file() || meta.len() == 0 {
            return Err(EXTRACT.into());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&source, fs::Permissions::from_mode(0o700)).map_err(|_| EXTRACT)?;
        }
        if !pkg.prefix.is_empty() {
            fs::rename(source, dest.join(n)).map_err(|_| EXTRACT)?;
        }
    }
    Ok(())
}

fn install(root: &Path, pkg: &Package) -> Result<Value> {
    fs::create_dir_all(root).map_err(|_| EXTRACT)?;
    let stage = tempfile::tempdir_in(root).map_err(|_| EXTRACT)?;
    let archive = stage.path().join("package");
    fetch(pkg, &archive)?;
    let installed = tempfile::Builder::new()
        .prefix("tools-")
        .tempdir_in(root)
        .map_err(|_| EXTRACT)?;
    let dest = installed.path().to_path_buf();
    extract(pkg, &archive, &dest)?;
    let old = tool_directory()?;
    let mut info = select_tools(Some(dest.clone())).map_err(|_| EXTRACT)?;
    if store_tools(&root.join("current.json"), dest.file_name().map(Path::new)).is_err() {
        if let Some(previous) = old {
            let _ = select_tools(Some(previous));
        } else {
            clear_tool_directory()?;
        }
        return Err(EXTRACT.into());
    }
    let _ = installed.keep();
    info["portable"] = json!(profiles::portable_dir().is_some());
    Ok(info)
}
fn root() -> Result<PathBuf> {
    if let Some(dir) = profiles::portable_dir() {
        return Ok(dir.join("engine"));
    }
    Ok(tools_file()?.parent().ok_or(EXTRACT)?.join("engine"))
}
pub(super) fn cached() -> Option<Value> {
    cached_in(root().ok()?)
}
fn cached_in(dir: PathBuf) -> Option<Value> {
    let data = fs::read(dir.join("current.json")).ok()?;
    let name: String = serde_json::from_slice(&data).ok()?;
    if !name.starts_with("tools-") {
        return None;
    }
    let path = dir.join(name);
    if path.parent() != Some(dir.as_path()) || path.is_symlink() {
        return None;
    }
    select_tools(Some(path)).ok()
}
#[tauri::command]
pub async fn install_engine() -> Result<Value> {
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _job = job;
        if let Ok(info) = desktop_runtime() {
            return Ok(info);
        }
        let pkg = package(std::env::consts::OS, std::env::consts::ARCH)?;
        install(&root()?, &pkg)
    })
    .await
    .map_err(err)?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_archive_is_never_extracted() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("file");
        fs::write(&file, b"abc").unwrap();
        verify(
            &file,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        )
        .unwrap();
        let dst = tmp.path().join("dest");
        assert_eq!(
            extract(&package("windows", "x86_64").unwrap(), &file, &dst).unwrap_err(),
            INTEGRITY
        );
        assert!(!dst.exists());
        assert!(package("linux", "x86").is_err());
    }
    #[test]
    #[ignore = "Downloads the pinned desktop package into a temporary directory"]
    fn live_engine() {
        let tmp = tempfile::tempdir().unwrap();
        let info = install(
            tmp.path(),
            &package(std::env::consts::OS, std::env::consts::ARCH).unwrap(),
        )
        .unwrap();
        assert!(info["ffmpeg"].is_string() && info["ffprobe"].is_string());
        clear_tool_directory().unwrap();
        let reused = cached_in(tmp.path().to_owned()).unwrap();
        assert_eq!(info["ffmpeg"], reused["ffmpeg"]);
        assert_eq!(info["ffprobe"], reused["ffprobe"]);
        assert!(filters_available().0);
        clear_tool_directory().unwrap();
    }
}
