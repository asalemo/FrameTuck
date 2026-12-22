use super::media::*;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use walkdir::WalkDir;

const STABLE: Duration = Duration::from_secs(25);
#[derive(Default)]
pub struct Watch {
    root: PathBuf,
    recursive: bool,
    known: HashSet<PathBuf>,
    pending: HashMap<PathBuf, (u64, SystemTime, Instant)>,
}
impl Watch {
    fn files(root: &Path, recursive: bool, stop: impl Fn() -> bool) -> Result<Vec<PathBuf>> {
        let mut files = vec![];
        for item in WalkDir::new(root)
            .max_depth(if recursive { usize::MAX } else { 1 })
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| !e.file_name().eq_ignore_ascii_case(OUTPUT))
        {
            if stop() {
                return Err("Arrêté".into());
            }
            let e = item.map_err(err)?;
            if e.file_type().is_file() && is_video(e.path()) {
                files.push(e.into_path())
            }
        }
        Ok(files)
    }
    pub fn begin(root: &Path, recursive: bool, stop: impl Fn() -> bool) -> Result<Self> {
        let absolute = root.canonicalize().map_err(err)?;
        if !absolute.is_dir() {
            return Err("Dossier inaccessible".into());
        }
        let known = Self::files(root, recursive, stop)?.into_iter().collect();
        Ok(Self {
            root: absolute,
            recursive,
            known,
            pending: HashMap::new(),
        })
    }
    pub fn poll(
        &mut self,
        root: &Path,
        videos: &mut Vec<Video>,
        now: Instant,
        stop: &dyn Fn() -> bool,
    ) -> Result<Vec<Value>> {
        if root.canonicalize().map_err(err)? != self.root {
            return Err("Dossier modifié".into());
        }
        let mut results = vec![];
        let files = Self::files(root, self.recursive, stop)?;
        let current: HashSet<_> = files.iter().collect();
        self.pending.retain(|p, _| current.contains(p));
        // A long-running watcher should forget paths removed from the inbox.
        self.known.retain(|p| current.contains(p));
        for path in files {
            if stop() || results.len() >= 25 {
                break;
            }
            if self.known.contains(&path) {
                continue;
            }
            let Ok(meta) = path.metadata() else { continue };
            let Ok(time) = meta.modified() else { continue };
            let pending = self
                .pending
                .entry(path.clone())
                .or_insert((meta.len(), time, now));
            if (pending.0, pending.1) != (meta.len(), time) {
                *pending = (meta.len(), time, now);
                continue;
            }
            if meta.len() == 0 || now.duration_since(pending.2) < STABLE {
                continue;
            }
            if !path.canonicalize().map_err(err)?.starts_with(&self.root) {
                continue;
            }
            let name = path.strip_prefix(root).map_err(err)?.to_string_lossy();
            let result = probe(&path, stop);
            if stop() {
                break;
            }
            if !path
                .metadata()
                .is_ok_and(|m| m.len() == meta.len() && m.modified().ok() == Some(time))
            {
                continue;
            }
            match result {
                Ok(v) => {
                    results.push(describe(&v, videos.len(), &name));
                    videos.push(v);
                }
                Err(e) => results.push(json!({"error":e,"name":name})),
            }
            self.pending.remove(&path);
            self.known.insert(path);
        }
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn only_new_stable_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = root.join("old.mp4");
        assert!(
            cmd("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=s=320x180:d=1",
                    "-c:v",
                    "libx264"
                ])
                .arg(&file)
                .status()
                .unwrap()
                .success()
        );
        let mut w = Watch::begin(root, true, || false).unwrap();
        fs::create_dir(root.join(OUTPUT)).unwrap();
        fs::copy(&file, root.join(OUTPUT).join("ignore.mp4")).unwrap();
        let next = root.join("next.mp4");
        fs::write(&next, b"partial").unwrap();
        let t = Instant::now();
        let mut videos = vec![];
        let mut poll = |secs| {
            w.poll(root, &mut videos, t + Duration::from_secs(secs), &|| false)
                .unwrap()
        };
        assert!(poll(0).is_empty());
        fs::copy(file, &next).unwrap();
        assert!(poll(31).is_empty());
        assert!(poll(45).is_empty());
        let ready = poll(60);
        assert_eq!(ready.len(), 1);
        assert_eq!(ready[0]["name"], "next.mp4");
        assert_eq!(ready[0]["id"], 0);
        assert!(poll(91).is_empty());
        fs::remove_file(&next).unwrap();
        assert!(poll(95).is_empty());
        fs::copy(root.join("old.mp4"), &next).unwrap();
        assert!(poll(100).is_empty());
        assert_eq!(poll(128)[0]["id"], 1);
    }
}
