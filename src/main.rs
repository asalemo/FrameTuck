#![cfg_attr(windows, windows_subsystem = "windows")]
mod engine;
mod queue;
mod services;
use frametuck_core::{batch, media, profiles, source, system, watch};
use source::Library;
static WATCH: Mutex<Option<watch::Watch>> = Mutex::new(None);
use media::*;
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicU8, Ordering::SeqCst},
    },
};
use tauri::ipc::Channel;

static STATUS: AtomicU8 = AtomicU8::new(0);
static LIBRARY: Mutex<Option<Library>> = Mutex::new(None);
struct Job;
impl Job {
    fn begin() -> Result<Self> {
        STATUS
            .compare_exchange(0, 1, SeqCst, SeqCst)
            .map_err(|_| "Traitement en cours")?;
        system::arm(false);
        Ok(Self)
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        batch::set_pressure(false);
        STATUS.store(0, SeqCst);
    }
}
fn stopped() -> bool {
    STATUS.load(SeqCst) == 2
}
#[tauri::command]
fn cancel() {
    let _ = STATUS.try_update(SeqCst, SeqCst, |s| matches!(s, 1 | 3).then_some(2));
}
fn select_path(window: &tauri::Window, file: bool) -> Result<String> {
    #[cfg(windows)]
    let owner = window.hwnd().map_err(err)?.0 as isize;
    #[cfg(not(windows))]
    let owner = {
        let _ = window;
        0
    };
    source::choose(file, owner)
}

#[tauri::command]
fn ui_language() -> Option<String> {
    #[cfg(windows)]
    {
        frametuck_core::windows_bin::ui_language()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[tauri::command]
async fn choose(window: tauri::Window, file: bool) -> Result<String> {
    tauri::async_runtime::spawn_blocking(move || select_path(&window, file))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn runtime() -> Result<Value> {
    tauri::async_runtime::spawn_blocking(desktop_runtime)
        .await
        .map_err(err)?
}
#[tauri::command]
async fn analyze(
    paths: Vec<PathBuf>,
    files_only: bool,
    recursive: bool,
    on_event: Channel<Value>,
) -> Result<Value> {
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        *WATCH.lock().map_err(err)? = None;
        *LIBRARY.lock().map_err(err)? = None;
        runtime_check()?;
        let (library, files) = source::load_live(
            paths,
            files_only,
            recursive,
            &stopped,
            &|path| {
                if let Some(name) = path.file_name()
                    && on_event
                        .send(json!({"discover":name.to_string_lossy()}))
                        .is_err()
                {
                    cancel()
                }
            },
            |v| {
                if on_event.send(v).is_err() {
                    cancel()
                }
            },
        )?;
        *LIBRARY.lock().map_err(err)? = Some(library);
        Ok(json!({"stopped":stopped(),"files":files}))
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn watch_folder(action: String) -> Result<Vec<Value>> {
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        let mut guard = WATCH.lock().map_err(err)?;
        if action == "stop" {
            *guard = None;
            return Ok(vec![]);
        }
        let mut library = LIBRARY.lock().map_err(err)?;
        let Library {
            root,
            videos,
            watchable,
            recursive,
        } = library.as_mut().ok_or("Analyse requise")?;
        if !*watchable {
            return Err("Analyse requise".into());
        }
        match action.as_str() {
            "start" => {
                *guard = Some(watch::Watch::begin(root, *recursive, stopped)?);
                Ok(vec![])
            }
            "poll" => guard.as_mut().ok_or("Surveillance inactive")?.poll(
                root,
                videos,
                std::time::Instant::now(),
                &stopped,
            ),
            _ => Err("Commande invalide".into()),
        }
    })
    .await
    .map_err(err)?
}
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn compress(
    ids: Vec<usize>,
    options: Options,
    estimate_only: bool,
    replace_originals: Option<bool>,
    permanent: Option<bool>,
    backup_dir: Option<PathBuf>,
    shutdown: Option<bool>,
    quiet: Option<bool>,
    on_event: Channel<Value>,
) -> Result<bool> {
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        let mut o = options;
        o.transform.quiet = quiet.unwrap_or(false);
        if replace_originals == Some(true) {
            if estimate_only || o.transform.output.is_some() || WATCH.lock().map_err(err)?.is_some()
            {
                return Err("Destination incompatible".into());
            }
            o.transform.replace = true;
            o.transform.permanent = permanent.unwrap_or(false);
            o.transform.backup_dir = backup_dir;
        }
        let library = LIBRARY.lock().map_err(err)?;
        if !estimate_only {
            queue::reset();
        }
        let completed = batch::run(
            library.as_ref().ok_or("Analyse requise")?,
            &ids,
            o,
            estimate_only,
            &stopped,
            &|| STATUS.load(SeqCst) == 3,
            |event| {
                if event["diskFull"] == true {
                    let _ = STATUS.compare_exchange(1, 3, SeqCst, SeqCst);
                } else if !estimate_only && let Some(lib) = library.as_ref() {
                    queue::remember(&event, lib);
                }
                if on_event.send(event).is_err() {
                    cancel()
                }
            },
        )?;
        system::arm(shutdown == Some(true) && completed);
        Ok(stopped())
    })
    .await
    .map_err(err)?
}
#[tauri::command]
fn pause(paused: bool) -> Result<()> {
    let (from, to) = if paused { (1, 3) } else { (3, 1) };
    STATUS
        .compare_exchange(from, to, SeqCst, SeqCst)
        .map_err(|_| "Le lot n’est plus actif")?;
    Ok(())
}
#[tauri::command]
async fn thumbnail(id: usize, at: Option<f64>) -> Result<String> {
    let video = {
        let library = LIBRARY.try_lock().map_err(err)?;
        library
            .as_ref()
            .and_then(|lib| lib.videos.get(id))
            .cloned()
            .ok_or("Vidéo absente")?
    };
    tauri::async_runtime::spawn_blocking(move || match at {
        Some(point) => media::poster(&video, point),
        None => media::thumbnail(&video),
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn extract(id: usize, index: u64, output: Option<PathBuf>) -> Result<String> {
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        let library = LIBRARY.lock().map_err(err)?;
        let Library { root, videos, .. } = library.as_ref().ok_or("Analyse requise")?;
        extract_track(
            root,
            videos.get(id).ok_or("Sélection invalide")?,
            index,
            output.as_deref(),
            &stopped,
        )
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn metric_choice() -> Result<String> {
    tauri::async_runtime::spawn_blocking(|| match filters_available() {
        (_, true) => Ok("vmaf".to_string()),
        (true, false) => Ok("ssim".to_string()),
        _ => Err("SSIM / VMAF indisponibles".into()),
    })
    .await
    .map_err(err)?
}
fn ssh_job_args(host: &str, path: &str, action: &str, backend: &str) -> Result<String> {
    if host.is_empty()
        || host.len() > 128
        || !host.as_bytes()[0].is_ascii_alphanumeric()
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err("Alias SSH invalide".into());
    }
    let engine = match backend {
        "v4l2m2m" => "--gpu v4l2m2m --codec h264 --quality 27",
        "cpu" => "--gpu cpu --codec hevc --quality 27",
        "auto" => "--gpu auto --codec hevc --quality 27",
        _ => return Err("Encodeur invalide".into()),
    };
    let tool = r#"if [ -x "$HOME/.local/bin/frametuck" ]; then set -- "$HOME/.local/bin/frametuck"; else set -- frametuck; fi; exec "$1""#;
    if action == "check" {
        return Ok(format!("{tool} check --json"));
    }
    if !matches!(action, "estimate" | "compress")
        || !path.starts_with('/')
        || path.trim_matches('/').is_empty()
        || path.len() > 2048
        || path.chars().any(char::is_control)
        || path.split('/').any(|p| matches!(p, ".." | "."))
    {
        return Err("Chemin distant invalide".into());
    }
    let quoted = path.replace('\'', r#"'\''"#);
    Ok(format!(
        "{tool} {action} --json --eco --min-gain 10 --format mp4 {engine} -- '{quoted}'"
    ))
}
#[test]
fn remote_arguments_preserve_literal_paths() {
    assert!(ssh_job_args("-oProxyCommand=test", "/videos", "compress", "cpu").is_err());
    assert!(ssh_job_args("pi", "/", "compress", "auto").is_err());
    assert!(ssh_job_args("pi", "/films", "restore", "cpu").is_err());
    let command = ssh_job_args("pi", "/media/L'été du lac", "estimate", "cpu").unwrap();
    assert!(command.ends_with(r#"-- '/media/L'\''été du lac'"#));
}
#[tauri::command]
async fn remote_job(host: String, path: String, action: String, backend: String) -> Result<Value> {
    let args = ssh_job_args(&host, &path, &action, &backend)?;
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move||{
        let _guard=job;
        #[cfg(windows)]
        let ssh_path=std::env::var_os("SystemRoot").map(PathBuf::from).ok_or("OpenSSH indisponible")?.join("System32/OpenSSH/ssh.exe");
        #[cfg(not(windows))]
        let ssh_path=PathBuf::from("/usr/bin/ssh");
        let mut ssh=cmd(&ssh_path.to_string_lossy());
        ssh.args(["-T","-oBatchMode=yes","-oStrictHostKeyChecking=yes","-oConnectTimeout=10","-oClearAllForwardings=yes","-oForwardAgent=no","-oServerAliveInterval=20","-oServerAliveCountMax=3","--",&host,&args]);
        let r=ssh_report(&mut ssh,stopped)?;
        Ok(json!({"version":r["version"],"runtime":r["runtime"]["ffmpeg"],"status":r["status"],"converted":r["converted"],"estimated":r["estimated"],"skipped":r["skipped"],"saved":r["savingBytes"]}))
    }).await.map_err(err)?
}
#[tauri::command]
async fn preview(id: usize, options: Options, at: Option<f64>) -> Result<Value> {
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        let library = LIBRARY.lock().map_err(err)?;
        let Library { videos, .. } = library.as_ref().ok_or("Analyse requise")?;
        let video = videos.get(id).ok_or("Sélection invalide")?;
        if at.is_some() {
            compare_at(video, &options, at, &stopped)
        } else {
            compare(video, &options, &stopped)
        }
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn scene_signals(ids: Vec<usize>) -> Result<Vec<Value>> {
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        let library = LIBRARY.lock().map_err(err)?;
        let videos = &library.as_ref().ok_or("Analyse requise")?.videos;
        if !(1..=12).contains(&ids.len()) {
            return Err("Sélection invalide".into());
        }
        let mut results = Vec::new();
        for id in ids {
            let video = videos.get(id).ok_or("Sélection invalide")?;
            let measures = scene_signal(video, &stopped).unwrap_or(Value::Null);
            if stopped() {
                return Err("Arrêté".into());
            }
            results.push(measures);
        }
        Ok(results)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn advise(ids: Vec<usize>, profiles: Vec<Options>, on_event: Channel<Value>) -> Result<bool> {
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        let library = LIBRARY.lock().map_err(err)?;
        let videos = &library.as_ref().ok_or("Analyse requise")?.videos;
        if !(1..=5).contains(&ids.len()) || !(2..=4).contains(&profiles.len()) {
            return Err("Sélection invalide".into());
        }
        for options in &profiles {options.modes()?;}
        for id in ids {
            let video = videos.get(id).ok_or("Sélection invalide")?;
            for (index,options) in profiles.iter().enumerate() {
                if stopped(){return Ok(true)}
                let impact = options.impact(video,id);
                let result = if impact["audit"]["blocked"] == true {
                    json!({"error":"Sous-titres image incompatibles avec MP4. Utilisez MKV ou retirez ces pistes."})
                } else {
                    estimate(video,options,None,&stopped,|_,_|{}).unwrap_or_else(|e|json!({"error":e}))
                };
                let event = json!({"index":index,"id":id,"result":result,"impact":impact});
                if on_event.send(event).is_err(){return Ok(true)}
            }
        }
        Ok(stopped())
    }).await.map_err(err)?
}
#[tauri::command]
fn impact(ids: Vec<usize>, options: Options) -> Result<Vec<Value>> {
    options.modes()?;
    let guard = LIBRARY.try_lock().map_err(err)?;
    let videos = &guard.as_ref().ok_or("Analyse requise")?.videos;
    ids.into_iter()
        .map(|id| {
            let v = videos.get(id).ok_or("Sélection invalide")?;
            Ok(options.impact(v, id))
        })
        .collect()
}
#[tauri::command]
async fn parallel_test(
    id: usize,
    options: Options,
    on_event: Channel<Value>,
) -> Result<Vec<Value>> {
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        let library = LIBRARY.lock().map_err(err)?;
        let v = library
            .as_ref()
            .and_then(|lib| lib.videos.get(id))
            .ok_or("Analyse requise")?;
        benchmark_parallel(v, &options, &stopped, |mode, jobs, rep| {
            let _ = on_event.send(json!({"mode":mode,"jobs":jobs,"rep":rep}));
        })
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn decode_test(id: usize, options: Options) -> Result<Vec<Value>> {
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        let library = LIBRARY.lock().map_err(err)?;
        let v = library
            .as_ref()
            .and_then(|lib| lib.videos.get(id))
            .ok_or("Analyse requise")?;
        benchmark_decode(v, &options, &stopped)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn diagnostics(codec: String) -> Result<Vec<Value>> {
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        let modes = engines(&codec);
        #[cfg(feature = "smoke")]
        let modes = if std::env::var_os("FRAMETUCK_BACKGROUND").is_some() {
            vec!["cpu"]
        } else {
            modes
        };
        let results: Vec<_> = modes
            .into_iter()
            .take_while(|_| !stopped())
            .map(|mode| match hardware(mode, &codec, &stopped) {
                Ok(ms) => json!({"mode":mode,"ms":ms}),
                Err(e) => json!({"mode":mode,"error":e}),
            })
            .collect();
        services::remember(&codec, &results);
        results
    })
    .await
    .map_err(err)
}
#[tauri::command]
fn reveal(output: Option<PathBuf>, id: Option<usize>) -> Result<()> {
    let library = LIBRARY.try_lock().map_err(err)?;
    let lib = library.as_ref().ok_or("Analyse requise")?;
    let root = id
        .and_then(|i| lib.videos.get(i))
        .and_then(|v| v.origin.as_ref())
        .unwrap_or(&lib.root);
    let dir = output_dir(root, output.as_deref())?;
    show_directory(&dir)
}
fn show_directory(dir: &std::path::Path) -> Result<()> {
    if !dir.is_dir() {
        return Err("Aucune copie disponible".into());
    }
    let program = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    cmd(program).arg(dir).spawn().map_err(err)?;
    Ok(())
}
#[tauri::command]
async fn replacement_plan(ids: Vec<usize>, options: Options) -> Result<Vec<PathBuf>> {
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        if WATCH.lock().map_err(err)?.is_some() {
            return Err("Destination incompatible".into());
        }
        let lib = LIBRARY.lock().map_err(err)?;
        let lib = lib.as_ref().ok_or("Analyse requise")?;
        replacement::preflight(&lib.root, &lib.videos, &ids, &options)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn recover_backup(slot: PathBuf) -> Result<replacement::Receipt> {
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        replacement::recover(&slot, &stopped)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn backup_inventory(
    receipts: Vec<replacement::Receipt>,
    paths: Vec<PathBuf>,
) -> Result<Value> {
    tauri::async_runtime::spawn_blocking(move || {
        // Query free space once per volume, including jobs with separate copies.
        let mut volumes = std::collections::BTreeMap::new();
        for path in paths
            .iter()
            .map(PathBuf::as_path)
            .chain(receipts.iter().filter_map(|r| r.source.parent()))
        {
            if path.is_absolute()
                && path.is_dir()
                && let Some(id) = system::volume(path)
            {
                volumes.entry(id).or_insert_with(|| system::free(path));
            }
        }
        let entries: Vec<_> = receipts.iter().map(|r| r.inspect()).collect();
        json!({"entries":entries,"volumes":volumes})
    })
    .await
    .map_err(err)
}
#[tauri::command]
async fn backup_batch(
    receipts: Vec<replacement::Receipt>,
    action: String,
    confirmed: bool,
    on_event: Channel<Value>,
) -> Result<bool> {
    if !confirmed || !matches!(action.as_str(), "restore" | "trash") || receipts.is_empty() {
        return Err("Sélection invalide".into());
    }
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        if WATCH.lock().map_err(err)?.is_some() {
            return Err("Destination incompatible".into());
        }
        for (index, r) in receipts.into_iter().enumerate() {
            if stopped() {
                break;
            }
            let result = if action == "restore" {
                r.restore(&stopped)
                    .map(|p| json!({"index":index,"restored":p}))
            } else {
                r.trash(&stopped, system::recycle)
                    .map(|_| json!({"index":index,"trashed":true}))
            };
            if on_event
                .send(result.unwrap_or_else(|e| json!({"index":index,"error":e})))
                .is_err()
            {
                cancel();
                break;
            }
        }
        Ok(stopped())
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn restore_original(receipt: replacement::Receipt) -> Result<PathBuf> {
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        if WATCH.lock().map_err(err)?.is_some() {
            return Err("Destination incompatible".into());
        }
        receipt.restore(&stopped)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
fn show_backup(receipt: replacement::Receipt) -> Result<()> {
    show_directory(receipt.location()?)
}
#[tauri::command]
async fn clip(
    id: usize,
    options: Option<Options>,
    position: u8,
    seconds: u8,
    at: Option<f64>,
) -> Result<Value> {
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        let lib = LIBRARY.lock().map_err(err)?;
        let item = lib
            .as_ref()
            .and_then(|l| l.videos.get(id))
            .ok_or("Sélection invalide")?;
        if at.is_some() {
            media::clip_at(item, options.as_ref(), position, seconds, at, &stopped)
        } else {
            media::clip(item, options.as_ref(), position, seconds, &stopped)
        }
    })
    .await
    .map_err(err)?
}
#[tauri::command]
fn validate_profile(raw: String) -> Result<profiles::Profile> {
    profiles::Profile::parse(&raw)
}

#[tauri::command]
async fn shared_profiles(
    window: tauri::Window,
    action: String,
    raw: Option<String>,
) -> Result<Value> {
    tauri::async_runtime::spawn_blocking(move || {
        match action.as_str() {
            "choose" => {
                let selected = select_path(&window, false)?;
                if !selected.is_empty() {
                    profiles::set_folder(Some(std::path::Path::new(&selected)))?;
                }
            }
            "detach" => profiles::set_folder(None)?,
            "list" | "save" => (),
            _ => return Err("Commande invalide".into()),
        }
        let directory = profiles::folder()?;
        let mut catalog = profiles::Catalog::default();
        if let Some(dir) = directory.as_deref() {
            match profiles::catalog(dir) {
                Ok(list) => catalog = list,
                Err(e) if action != "save" => catalog.errors.push(e),
                Err(e) => return Err(e),
            }
            if action == "save" {
                let p = profiles::Profile::parse(raw.as_deref().ok_or("Profil invalide")?)?;
                catalog.add(dir, &p)?;
                catalog = profiles::catalog(dir)?;
            }
        } else if action == "save" {
            return Err("Dossier inaccessible".into());
        }
        let fixed = std::env::var_os("FRAMETUCK_PROFILES").is_some_and(|s| !s.is_empty());
        Ok(json!({
            "directory": directory,
            "fixed": fixed,
            "profiles": catalog.profiles,
            "errors": catalog.errors,
        }))
    })
    .await
    .map_err(err)?
}

fn shell_argument(value: &str, windows: bool) -> Result<String> {
    if value.chars().any(char::is_control) || (windows && value.contains(['‘', '’', '‚', '‛']))
    {
        return Err("Nom invalide".into());
    }
    Ok(format!(
        "'{}'",
        value.replace('\'', if windows { "''" } else { "'\\''" })
    ))
}

#[tauri::command]
async fn cli_command(raw: String, ids: Vec<usize>, output: Option<PathBuf>) -> Result<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let profile = profiles::Profile::parse(&raw)?;
        let paths = {
            let lib = LIBRARY.try_lock().map_err(err)?;
            let lib = lib.as_ref().ok_or("Analyse requise")?;
            ids.iter()
                .map(|&id| {
                    lib.videos
                        .get(id)
                        .map(|v| v.path.clone())
                        .ok_or("Sélection invalide")
                })
                .collect::<std::result::Result<Vec<_>, _>>()?
        };
        if paths.is_empty() {
            return Err("Sélection invalide".into());
        }
        let exe = std::env::current_exe().map_err(err)?;
        let root = exe.parent().ok_or("Chemin invalide")?;
        let name = format!("frametuck{}", std::env::consts::EXE_SUFFIX);
        let mut binary = root.join("bin").join(&name);
        if !binary.is_file() {
            let sibling = root.join(&name);
            binary =
                if sibling.is_file() && !same_file::is_same_file(&sibling, &exe).unwrap_or(true) {
                    sibling
                } else {
                    PathBuf::from("frametuck")
                };
        }
        let snapshots = profiles::config()?.join("commands");
        std::fs::create_dir_all(&snapshots).map_err(err)?;
        let preset = profile.save(&snapshots, true)?;
        let quote =
            |p: &std::path::Path| shell_argument(p.to_str().ok_or("Nom invalide")?, cfg!(windows));
        let mut command = format!(
            "{}{} compress --profile {}",
            if cfg!(windows) { "& " } else { "" },
            quote(&binary)?,
            quote(&preset)?
        );
        if let Some(dir) = output {
            command.push_str(&format!(" --output {}", quote(&dir)?))
        }
        if let Some(tools) = media::tool_directory()? {
            command.push_str(&format!(" --ffmpeg-dir {}", quote(&tools)?))
        }
        command.push_str(" --");
        for path in paths {
            command.push(' ');
            command.push_str(&quote(&path)?)
        }
        if command.encode_utf16().count() > 30000 {
            return Err("Commande trop longue".into());
        }
        Ok(command)
    })
    .await
    .map_err(err)?
}

#[tauri::command]
async fn export_profile(window: tauri::Window, raw: String) -> Result<String> {
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        let profile = profiles::Profile::parse(&raw)?;
        let base = select_path(&window, false)?;
        if base.is_empty() {
            return Ok(String::new());
        }
        let path = profile.save(std::path::Path::new(&base), true)?;
        Ok(path.to_string_lossy().to_string())
    })
    .await
    .map_err(err)?
}
// Only a folder explicitly confirmed through the native picker may be saved.
// It belongs to this user and machine, never to an imported preset or a video folder.
fn tools_file() -> Result<PathBuf> {
    if let Some(root) = profiles::portable_dir() {
        return Ok(root.join("video-tools.json"));
    }
    #[cfg(all(windows, not(feature = "smoke")))]
    let root = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("Configuration inaccessible")?
        .join("local.squeeze.video");
    #[cfg(any(not(windows), feature = "smoke"))]
    let root = profiles::config()?;
    Ok(root.join("video-tools.json"))
}

fn saved_tools() -> Option<PathBuf> {
    let bytes = std::fs::read(tools_file().ok()?).ok()?;
    serde_json::from_slice::<Option<PathBuf>>(&bytes)
        .ok()
        .flatten()
        .filter(|p| p.is_absolute())
}

fn store_tools(file: &std::path::Path, base: Option<&std::path::Path>) -> Result<()> {
    if base.is_none() && !file.exists() {
        return Ok(());
    }
    let dir = file.parent().ok_or("Configuration inaccessible")?;
    std::fs::create_dir_all(dir).map_err(err)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(err)?;
    serde_json::to_writer(&mut tmp, &base).map_err(err)?;
    tmp.as_file().sync_all().map_err(err)?;
    tmp.persist(file).map_err(err)?;
    Ok(())
}

fn desktop_runtime() -> Result<Value> {
    // Restore once. An unavailable saved folder must not hide a working system install.
    static START: std::sync::Once = std::sync::Once::new();
    let mut restored = None;
    START.call_once(|| {
        if let Some(base) = saved_tools() {
            restored = select_tools(Some(base)).ok();
        }
    });
    let mut info = match restored {
        Some(info) => info,
        None => runtime_check().or_else(|e| engine::cached().ok_or(e))?,
    };
    info["portable"] = json!(profiles::portable_dir().is_some());
    info["remembered"] = json!(saved_tools().is_some());
    Ok(info)
}

#[tauri::command]
async fn configure_tools(window: tauri::Window, reset: bool, remember: bool) -> Result<Value> {
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = job;
        if reset {
            store_tools(&tools_file()?, None)?;
            clear_tool_directory()?;
            return desktop_runtime();
        }
        let path = select_path(&window, false)?;
        if path.is_empty() {
            return Ok(Value::Null);
        }
        let base = PathBuf::from(path);
        let old = tool_directory()?;
        let mut info = select_tools(Some(base))?;
        let base = tool_directory()?.ok_or("FFmpeg + FFprobe")?;
        info["remembered"] = json!(remember);
        info["portable"] = json!(profiles::portable_dir().is_some());
        if remember || saved_tools().is_some() {
            let saved = tools_file()
                .and_then(|file| store_tools(&file, remember.then_some(base.as_path())));
            if let Err(e) = saved {
                if old.is_some() {
                    let _ = select_tools(old);
                } else {
                    clear_tool_directory()?;
                }
                return Err(e);
            }
        }
        info["remembered"] = json!(remember);
        Ok(info)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
fn power(confirm: bool, sleep: Option<bool>) -> Result<()> {
    if confirm {
        system::finish(sleep == Some(true))
    } else {
        system::arm(false);
        Ok(())
    }
}
#[tauri::command]
async fn storage(
    ids: Vec<usize>,
    options: Options,
    output: Option<PathBuf>,
    replace_originals: Option<bool>,
    permanent: Option<bool>,
    backup_dir: Option<PathBuf>,
) -> Result<Vec<Value>> {
    tauri::async_runtime::spawn_blocking(move || {
        options.modes()?;
        let library = LIBRARY.lock().map_err(err)?;
        let lib = library.as_ref().ok_or("Analyse requise")?;
        let mut peak=std::collections::BTreeMap::<String,Vec<u64>>::new();
        let jobs=usize::from(options.transform.workers.max(if options.engine=="dual"{2}else{1}));
        let mut totals = std::collections::BTreeMap::<&std::path::Path, u64>::new();
        for id in ids {
            let v = lib.videos.get(id).ok_or("Sélection invalide")?;
            let base = if replace_originals == Some(true) {
                v.path.parent().ok_or("Destination inaccessible")?
            } else {
                output
                    .as_deref()
                    .or(v.origin.as_deref())
                    .unwrap_or(&lib.root)
            };
            let budget = if options.target > 0 {
                u64::from(options.target)
                    * if options.transform.decimal {
                        1_000_000
                    } else {
                        1_048_576
                    }
            } else {
                v.size
            };
            if replace_originals==Some(true){
                totals.entry(base).or_default();
                let key=system::volume(base).unwrap_or_else(||base.to_string_lossy().to_string());
                let slots=peak.entry(key).or_default();
                slots.push(budget);
                slots.sort_unstable_by(|a,b|b.cmp(a));
                slots.truncate(jobs);
                if permanent!=Some(true){
                  let total=totals.entry(backup_dir.as_deref().unwrap_or(base)).or_default();
                  *total=total.saturating_add(v.size);
                }
            }else{
                let total = totals.entry(base).or_default();
                *total = total.saturating_add(budget);
            }
        }
        let mut volumes =
            std::collections::BTreeMap::<String, (Vec<PathBuf>, u64, Option<u64>)>::new();
        for (base, bytes) in totals {
            let path = if replace_originals == Some(true) {
                base.to_owned()
            } else {
                output_dir(base, output.as_deref())?
            };
            let key = system::volume(base).unwrap_or_else(|| base.to_string_lossy().to_string());
            let bytes=peak.remove(&key).unwrap_or_default().into_iter().fold(bytes,u64::saturating_add);
            let (paths, budget, free) = volumes.entry(key).or_default();
            if paths.is_empty() {
                *free = system::free(base)
            }
            *budget = budget.saturating_add(bytes);
            paths.push(path)
        }
        Ok(volumes
            .into_iter()
            .map(|(volume,(paths, bytes, available))| json!({"volume":volume,"path":paths,"free":available,"budget":bytes}))
            .collect())
    })
    .await
    .map_err(err)?
}
#[tauri::command]
fn initial_folder() -> Option<String> {
    if cfg!(feature = "smoke") {
        return None;
    }
    let mut args = std::env::args_os().skip(1);
    let flag = args.next()?;
    let item = args.next()?;
    if flag == "--folder" || (flag == "--file" && PathBuf::from(&item).is_file()) {
        item.into_string().ok()
    } else {
        None
    }
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--check") {
        if desktop_runtime().is_err() {
            std::process::exit(1)
        }
        return;
    }
    let context = tauri::generate_context!();
    let builder = tauri::Builder::default();
    #[cfg(all(not(feature = "smoke"), not(target_os = "macos")))]
    let (builder, context) = {
        let mut context = context;
        let builder = if let Some(root) = profiles::portable_dir() {
            let window = context.config().app.windows[0].clone();
            context.config_mut().app.windows[0].create = false;
            builder.setup(move |app| {
                std::fs::create_dir_all(&root)?;
                tauri::WebviewWindowBuilder::from_config(app, &window)?
                    .data_directory(root.join("WebView"))
                    .build()?;
                Ok(())
            })
        } else {
            builder
        };
        (builder, context)
    };

    #[cfg(feature = "smoke")]
    let (builder, context) = smoke::configure(builder, context);
    #[cfg(feature = "smoke")]
    let builder = builder.invoke_handler(tauri::generate_handler![
        choose,
        ui_language,
        engine::install_engine,
        services::download_tools,
        services::health_report,
        services::check_release,
        services::release_page,
        services::notify_batch,
        replacement_plan,
        restore_original,
        recover_backup,
        backup_inventory,
        backup_batch,
        show_backup,
        clip,
        validate_profile,
        shared_profiles,
        cli_command,
        export_profile,
        configure_tools,
        power,
        storage,
        queue::queue_snapshot,
        queue::review_files,
        queue::activity,
        queue::compare_copy,
        queue::gpu_temperature,
        queue::pressure,
        remote_job,
        metric_choice,
        analyze,
        compress,
        cancel,
        pause,
        preview,
        parallel_test,
        decode_test,
        diagnostics,
        impact,
        scene_signals,
        advise,
        thumbnail,
        extract,
        watch_folder,
        reveal,
        runtime,
        initial_folder,
        smoke::report_test
    ]);
    #[cfg(not(feature = "smoke"))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        choose,
        ui_language,
        engine::install_engine,
        services::download_tools,
        services::health_report,
        services::check_release,
        services::release_page,
        services::notify_batch,
        replacement_plan,
        restore_original,
        recover_backup,
        backup_inventory,
        backup_batch,
        show_backup,
        clip,
        validate_profile,
        shared_profiles,
        cli_command,
        export_profile,
        configure_tools,
        power,
        storage,
        queue::queue_snapshot,
        queue::review_files,
        queue::activity,
        queue::compare_copy,
        queue::gpu_temperature,
        queue::pressure,
        remote_job,
        metric_choice,
        analyze,
        compress,
        cancel,
        pause,
        preview,
        parallel_test,
        decode_test,
        diagnostics,
        impact,
        scene_signals,
        advise,
        thumbnail,
        extract,
        watch_folder,
        reveal,
        runtime,
        initial_folder
    ]);
    builder
        .on_window_event(|_, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && STATUS.load(SeqCst) != 0
            {
                api.prevent_close();
                cancel()
            }
        })
        .run(context)
        .expect("Tauri startup failed");
}
#[cfg(feature = "smoke")]
mod smoke;
#[cfg(test)]
mod tests;
