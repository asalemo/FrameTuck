use crate::media::{self, *};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::PathBuf;

pub struct Library {
    pub root: PathBuf,
    pub videos: Vec<Video>,
    pub watchable: bool,
    pub recursive: bool,
}

pub fn load(
    paths: Vec<PathBuf>,
    files_only: bool,
    recursive: bool,
    stop: &(dyn Fn() -> bool + Sync),
    send: impl FnMut(Value),
) -> Result<(Library, bool)> {
    load_live(paths, files_only, recursive, stop, &|_| {}, send)
}
pub fn load_live(
    paths: Vec<PathBuf>,
    files_only: bool,
    recursive: bool,
    stop: &(dyn Fn() -> bool + Sync),
    discovered: &(dyn Fn(&std::path::Path) + Sync),
    mut send: impl FnMut(Value),
) -> Result<(Library, bool)> {
    let first = paths.first().ok_or("Sélection invalide")?;
    if paths.iter().any(|p| !p.is_absolute()) {
        return Err("Chemin absolu requis".into());
    }
    if !files_only && paths.len() == 1 && first.is_dir() {
        let videos = media::scan_live(first, recursive, stop, discovered, send)?;
        return Ok((
            Library {
                root: first.clone(),
                videos,
                watchable: !stop(),
                recursive,
            },
            false,
        ));
    }
    let files = paths.iter().all(|p| !p.is_dir());
    if files_only && !files {
        return Err("Sélection invalide".into());
    }
    let mut groups = Vec::new();
    let mut roots = HashSet::new();
    let mut explicit = HashSet::new();
    let mut inputs = HashSet::new();
    for path in paths {
        let key = path.canonicalize().map_err(err)?;
        if path.is_symlink() || !inputs.insert(key.clone()) {
            continue;
        }
        let dir = path.is_dir();
        let base = if dir {
            path.clone()
        } else {
            explicit.insert(key);
            path.parent().ok_or("Sélection invalide")?.to_owned()
        };
        media::validate_root(&base)?;
        roots.insert(base.canonicalize().map_err(err)?);
        groups.push((path, base, dir))
    }
    let root = groups.first().ok_or("Sélection invalide")?.1.clone();
    let mut seen = HashSet::new();
    let mut videos = vec![];
    for (path, base, dir) in groups {
        if stop() {
            break;
        }
        let namespace = (roots.len() > 1).then(|| root_label(&base));
        let mut retained = Vec::new();
        let mut forward = |mut event: Value| {
            let relative = event["name"].as_str().unwrap_or_default().to_owned();
            if let Some(label) = &namespace {
                event["name"] = json!(format!("{label}/{relative}"));
            }
            if event["error"].is_null() {
                let file = base.join(&relative);
                let key = file.canonicalize().unwrap_or(file);
                let unique = seen.insert(key.clone());
                retained.push(unique);
                if !unique {
                    return;
                }
                event["id"] = json!(seen.len() - 1);
                event["explicit"] = json!(explicit.contains(&key));
                event["origin"] = json!(base);
            }
            send(event)
        };
        let batch = if dir {
            media::scan_live(&base, recursive, stop, discovered, &mut forward)?
        } else {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or("Nom invalide")?;
            if !is_video(&path) || !path.is_file() {
                forward(
                    json!({"name":name,"error":"Fichier inaccessible ou format non pris en charge"}),
                );
                continue;
            }
            discovered(&path);
            match media::inspect(&path, stop) {
                Ok(v) => {
                    forward(describe(&v, 0, name));
                    vec![v]
                }
                Err(e) => {
                    if !stop() {
                        forward(json!({"name":name,"error":e}))
                    }
                    continue;
                }
            }
        };
        if batch.len() != retained.len() {
            return Err("Analyse interrompue".into());
        }
        for (mut v, keep) in batch.into_iter().zip(retained) {
            if !keep {
                continue;
            }
            v.origin = Some(base.clone());
            v.namespace = namespace.clone();
            videos.push(v);
        }
        if videos.len() != seen.len() {
            return Err("Source modifiée, réanalyse requise".into());
        }
    }
    Ok((
        Library {
            root,
            videos,
            watchable: false,
            recursive,
        },
        files,
    ))
}

// Stable suffix distinguishes two directories with identical names on different drives.
fn root_label(base: &std::path::Path) -> String {
    let key = base.canonicalize().unwrap_or_else(|_| base.to_owned());
    let hash = key
        .as_os_str()
        .as_encoded_bytes()
        .iter()
        .fold(2166136261u32, |h, b| {
            (h ^ u32::from(*b)).wrapping_mul(16777619)
        });
    let name = base.file_name().unwrap_or_default().to_string_lossy();
    format!("{}-{hash:08x}", name.chars().take(40).collect::<String>())
}

#[cfg(feature = "desktop")]
pub fn choose(file: bool, _owner: isize) -> Result<String> {
    #[cfg(windows)]
    {
        crate::windows_bin::choose(file, _owner).map_err(err)
    }
    #[cfg(not(windows))]
    {
        choose_unix(file)
    }
}

#[cfg(all(feature = "desktop", not(windows)))]
fn choose_unix(file: bool) -> Result<String> {
    #[cfg(target_os = "macos")]
    let result = cmd("osascript")
        .args([
            "-e",
            if file {
                "POSIX path of (choose file)"
            } else {
                "POSIX path of (choose folder)"
            },
        ])
        .output();
    #[cfg(not(any(windows, target_os = "macos")))]
    let result = {
        let mut picker = cmd("zenity");
        picker.arg("--file-selection");
        if !file {
            picker.arg("--directory");
        }
        picker.output()
    };
    let out = result.map_err(|_| "Sélecteur indisponible. Saisissez le chemin du dossier.")?;
    Ok(String::from_utf8(out.stdout)
        .map_err(err)?
        .trim_end_matches(['\r', '\n'])
        .to_string())
}
