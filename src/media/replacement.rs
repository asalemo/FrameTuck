use super::*;
use sha2::{Digest, Sha256};
use std::collections::HashSet;

// Only explicit desktop and CLI actions set Transform::replace. Presets, previews,
// watcher events and restored sessions cannot turn it on.
const CONFLICT: &str = "Un fichier occupe déjà le chemin de destination.";
const CHANGED: &str = "Source modifiée, réanalyse requise";
const INVALID: &str = "Sauvegarde inaccessible";
const PREFIX: &str = "FrameTuck-";

#[derive(serde::Serialize, serde::Deserialize, Debug)]
pub struct Receipt {
    pub source: PathBuf,
    pub target: PathBuf,
    pub backup: PathBuf,
    #[serde(default)]
    pub original_bytes: Option<u64>,
    #[serde(default)]
    pub converted_bytes: Option<u64>,
    original_sha256: String,
    encoded_sha256: String,
}

fn regular(path: &Path) -> Result<fs::Metadata> {
    let metadata = fs::symlink_metadata(path).map_err(err)?;
    if !metadata.file_type().is_file() {
        return Err(INVALID.into());
    }
    Ok(metadata)
}
// Hold identities only during a replacement, not throughout the entire library scan.
struct Snapshot {
    handle: same_file::Handle,
    len: u64,
    modified: SystemTime,
}
impl Snapshot {
    fn take(path: &Path) -> Result<Self> {
        let meta = regular(path)?;
        Ok(Self {
            handle: same_file::Handle::from_path(path).map_err(err)?,
            len: meta.len(),
            modified: meta.modified().map_err(err)?,
        })
    }
    fn check(&self, path: &Path) -> Result<()> {
        let now = Self::take(path)?;
        if now.len != self.len || now.modified != self.modified || now.handle != self.handle {
            return Err(CHANGED.into());
        }
        Ok(())
    }
}
fn target_path(source: &Path, format: &str) -> Result<PathBuf> {
    if !matches!(format, "mkv" | "mp4" | "mov" | "webm")
        || !source.is_absolute()
        || !is_video(source)
        || source
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("Sélection invalide".into());
    }
    let dir = source.parent().ok_or(INVALID)?;
    validate_root(dir)?;
    if dir.is_symlink() {
        return Err("Destination redirigée".into());
    }
    Ok(
        if source
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(format))
        {
            source.to_owned()
        } else {
            source.with_extension(format)
        },
    )
}
fn require_empty(path: &Path) -> Result<()> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(err(e)),
        Ok(_) => Err(format!("{CONFLICT} {}", path.display())),
    }
}

pub(super) fn target(root: &Path, v: &Video, o: &Options) -> Result<PathBuf> {
    if o.transform.output.is_some() {
        return Err("Destination incompatible".into());
    }
    verify_source(root, v)?;
    let dest = target_path(&v.path, &o.format)?;
    if dest != v.path {
        require_empty(&dest)?
    }
    Ok(dest)
}

pub fn preflight(
    root: &Path,
    videos: &[Video],
    ids: &[usize],
    o: &Options,
) -> Result<Vec<PathBuf>> {
    o.modes()?;
    if let Some(base) = &o.transform.backup_dir {
        output_dir(base, Some(base))?;
    }
    let mut seen = HashSet::new();
    ids.iter()
        .map(|&id| {
            let v = videos.get(id).ok_or("Sélection invalide")?;
            o.modes_for(v)?;
            let path = target(root, v, o)?;
            let owner = path.parent().ok_or(INVALID)?.canonicalize().map_err(err)?;
            let mut name = path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or(INVALID)?
                .to_string();
            if cfg!(any(windows, target_os = "macos")) {
                name = name.to_lowercase()
            }
            if !seen.insert(owner.join(&name)) {
                return Err(format!("{} · {name}", "Deux vidéos auraient le même nom."));
            }
            Ok(path)
        })
        .collect()
}

// The backup directory lives beside each source, including nested mount points.
// Verify every existing component. Never let a cleanup guard own user data.
fn archive(parent: &Path, kind: &str) -> Result<PathBuf> {
    let out = output_dir(parent, None)?;
    let mut base = parent.to_owned();
    for component in [out.file_name().ok_or(INVALID)?, std::ffi::OsStr::new(kind)] {
        let expected = base.canonicalize().map_err(err)?.join(component);
        base.push(component);
        if let Err(e) = fs::create_dir(&base)
            && e.kind() != std::io::ErrorKind::AlreadyExists
        {
            return Err(err(e));
        }
        if !base.is_dir() || base.is_symlink() || base.canonicalize().map_err(err)? != expected {
            return Err("Destination redirigée".into());
        }
    }
    Ok(Builder::new()
        .prefix(PREFIX)
        .rand_bytes(12)
        .tempdir_in(base)
        .map_err(err)?
        .keep())
}

fn digest(path: &Path, stop: &dyn Fn() -> bool) -> Result<String> {
    let meta = regular(path)?;
    let mut f = fs::File::open(path).map_err(err)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        if stop() {
            return Err("Arrêté".into());
        }
        let n = f.read(&mut buf).map_err(err)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    let after = regular(path)?;
    if after.len() != meta.len()
        || after.modified().map_err(err)? != meta.modified().map_err(err)?
    {
        return Err(CHANGED.into());
    }
    use base64::{Engine, engine::general_purpose::STANDARD};
    Ok(STANDARD.encode(hash.finalize()))
}

// No cancellation point between publishing the replacement and keeping its
// counterpart. Same extension: link the original, then rename in one operation.
// New extension: publish without overwrite, then move the old name to a fresh
// private directory. On failure roll back only the link we just created.
fn install(current: &Path, next: &Path, dest: &Path, keep: &Path) -> Result<()> {
    install_using(current, next, dest, keep, |a, b| fs::hard_link(a, b))
}
fn install_using(
    current: &Path,
    next: &Path,
    dest: &Path,
    keep: &Path,
    link: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> Result<()> {
    require_empty(keep)?;
    if current == dest {
        link(current, keep).map_err(err)?;
        if !same_file::is_same_file(current, keep).map_err(err)? {
            return Err(CHANGED.into());
        }
        if let Err(e) = fs::rename(next, dest) {
            if same_file::is_same_file(current, keep).unwrap_or(false) {
                let _ = fs::remove_file(keep);
            }
            return Err(err(e));
        }
    } else {
        require_empty(dest)?;
        link(next, dest).map_err(err)?;
        if let Err(e) = fs::rename(current, keep) {
            if same_file::is_same_file(next, dest).unwrap_or(false) {
                let _ = fs::remove_file(dest);
            }
            return Err(err(e));
        }
        // Only a private temp or backup link is left at 'next'.
        if same_file::is_same_file(next, dest).unwrap_or(false) {
            let _ = fs::remove_file(next);
        }
    }
    Ok(())
}

// Only reached after a complete decode, a size check and a final identity check.
fn publish(source: &Path, tmp: &Path, dest: &Path) -> Result<()> {
    if source == dest {
        return fs::rename(tmp, dest).map_err(err);
    }
    require_empty(dest)?;
    fs::hard_link(tmp, dest).map_err(err)?;
    if let Err(e) = fs::remove_file(source) {
        if same_file::is_same_file(tmp, dest).unwrap_or(false) {
            let _ = fs::remove_file(dest);
        }
        return Err(err(e));
    }
    Ok(())
}
fn copy_verified(
    from: &Path,
    dir: &Path,
    expected: &str,
    stop: &dyn Fn() -> bool,
) -> Result<tempfile::TempPath> {
    let mut tmp = Builder::new()
        .prefix(".backup-")
        .tempfile_in(dir)
        .map_err(err)?;
    let mut input = fs::File::open(from).map_err(err)?;
    let mut buf = vec![0; 1024 * 1024];
    loop {
        if stop() {
            return Err("Arrêté".into());
        }
        let n = input.read(&mut buf).map_err(err)?;
        if n == 0 {
            break;
        }
        std::io::Write::write_all(&mut tmp, &buf[..n]).map_err(err)?;
    }
    tmp.as_file().sync_all().map_err(err)?;
    let path = tmp.into_temp_path();
    if digest(&path, stop)? != expected {
        return Err(CHANGED.into());
    }
    Ok(path)
}
pub(super) fn commit(
    root: &Path,
    v: &Video,
    dest: &Path,
    tmp: &Path,
    policy: &Transform,
    gpu: bool,
    stop: &dyn Fn() -> bool,
) -> Result<(Option<Receipt>, &'static str)> {
    let input = Snapshot::take(&v.path)?;
    let candidate = Snapshot::take(tmp)?;
    // Require a complete video/audio decode in addition to the container, duration,
    // stream, and savings checks already applied by convert().
    let verify = |hw| {
        let mut c = tool("ffmpeg");
        c.args([
            "-nostdin",
            "-v",
            "error",
            "-xerror",
            "-abort_on",
            "empty_output",
            "-protocol_whitelist",
            "file,pipe",
        ]);
        let decoder = decode_input(&mut c, "nvenc", hw);
        c.arg("-i").arg(tmp).args(["-map", "0:v:0", "-map", "0:a?"]);
        require_surface(&mut c, decoder);
        run(c.args(["-f", "null", "-"]), stop, false)
    };
    let verifier = stages::timed_integrity(|| -> Result<&'static str> {
        if gpu {
            match verify(true) {
                Ok(_) => return Ok("NVDEC"),
                Err(e) if stop() || disk_full(&e) => return Err(e),
                Err(_) => {}
            }
        }
        verify(false)?;
        Ok(if gpu { "CPU (repli)" } else { "CPU" })
    })?;
    fs::OpenOptions::new()
        .write(true)
        .open(tmp)
        .map_err(err)?
        .sync_all()
        .map_err(err)?;
    verify_source(root, v)?;
    if stop() {
        return Err("Arrêté".into());
    }
    if candidate.len >= input.len {
        return Err("Aucun gain".into());
    }
    if policy.permanent {
        candidate.check(tmp)?;
        input.check(&v.path)?;
        publish(&v.path, tmp, dest)?;
        return Ok((None, verifier));
    }
    let parent = v.path.parent().ok_or(INVALID)?;
    let encoded_sha256 = digest(tmp, stop)?;
    let original_sha256 = digest(&v.path, stop)?;
    let base = policy.backup_dir.as_deref().unwrap_or(parent);
    if !base.is_absolute() || !base.is_dir() || base.is_symlink() {
        return Err(INVALID.into());
    }
    let slot = archive(base, "Originals")?;
    let backup = slot.join(v.path.file_name().ok_or(INVALID)?);
    let receipt = Receipt {
        original_bytes: Some(input.len),
        converted_bytes: Some(candidate.len),
        source: v.path.clone(),
        target: dest.to_owned(),
        backup,
        original_sha256,
        encoded_sha256,
    };
    verify_source(root, v)?;
    if stop() {
        return Err("Arrêté".into());
    }
    save_recovery(&slot, &receipt)?;
    if stop() {
        return Err("Arrêté".into());
    }
    candidate.check(tmp)?;
    input.check(&v.path)?;
    if base == parent {
        install(&v.path, tmp, dest, &receipt.backup)?;
    } else {
        let copy = copy_verified(&v.path, &slot, &receipt.original_sha256, stop)?;
        copy.persist_noclobber(&receipt.backup).map_err(err)?;
        candidate.check(tmp)?;
        input.check(&v.path)?;
        if stop() {
            return Err("Arrêté".into());
        }
        publish(&v.path, tmp, dest)?;
    }
    Ok((Some(receipt), verifier))
}

// Only relocated backups need the absolute source directory in the journal.
const JOURNAL: &str = ".frametuck-recovery.json";
#[derive(serde::Serialize, serde::Deserialize)]
struct Recovery {
    format: String,
    original: String,
    converted: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    external_parent: Option<PathBuf>,
}
fn save_recovery(slot: &Path, receipt: &Receipt) -> Result<()> {
    let record = Recovery {
        format: receipt
            .target
            .extension()
            .and_then(|s| s.to_str())
            .ok_or(INVALID)?
            .to_ascii_lowercase(),
        original: receipt.original_sha256.clone(),
        converted: receipt.encoded_sha256.clone(),
        external_parent: receipt
            .source
            .parent()
            .filter(|p| Some(*p) != slot.ancestors().nth(3))
            .map(Path::to_owned),
    };
    let file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(slot.join(JOURNAL))
        .map_err(err)?;
    serde_json::to_writer(&file, &record).map_err(err)?;
    file.sync_all().map_err(err)
}
fn valid_archive(base: &Path, originals: &Path) -> Result<bool> {
    let Some(dir) = originals.parent() else {
        return Ok(false);
    };
    Ok(base.is_absolute()
        && !base.is_symlink()
        && !dir.is_symlink()
        && originals == dir.join("Originals")
        && (dir == base.join(LEGACY) || dir == base.join(OUTPUT))
        && dir.canonicalize().map_err(err)?
            == base
                .canonicalize()
                .map_err(err)?
                .join(dir.file_name().ok_or(INVALID)?))
}
pub fn recover(slot: &Path, stop: &dyn Fn() -> bool) -> Result<Receipt> {
    let originals = slot.parent().ok_or(INVALID)?;
    let parent = originals.parent().and_then(Path::parent).ok_or(INVALID)?;
    if !slot.is_absolute()
        || slot.is_symlink()
        || originals.is_symlink()
        || !valid_archive(parent, originals)?
    {
        return Err(INVALID.into());
    }
    let file = slot.join(JOURNAL);
    regular(&file)?;
    let record: Recovery = serde_json::from_reader(fs::File::open(&file).map_err(err)?.take(32768))
        .map_err(|_| INVALID)?;
    let mut files = fs::read_dir(slot)
        .map_err(err)?
        .filter_map(|e| e.ok().map(|item| item.path()))
        .filter(|p| is_video(p));
    let backup = files.next().ok_or(INVALID)?;
    if files.next().is_some() {
        return Err(INVALID.into());
    }
    let parent = record.external_parent.as_deref().unwrap_or(parent);
    let source = parent.join(backup.file_name().ok_or(INVALID)?);
    let target = target_path(&source, &record.format)?;
    if target != source {
        require_empty(&source)?;
    }
    let receipt = Receipt {
        original_bytes: Some(regular(&backup)?.len()),
        converted_bytes: Some(regular(&target)?.len()),
        source,
        target,
        backup,
        original_sha256: record.original,
        encoded_sha256: record.converted,
    };
    receipt.checked_parent()?;
    if receipt.converted_bytes >= receipt.original_bytes
        || digest(&receipt.backup, stop)? != receipt.original_sha256
        || digest(&receipt.target, stop)? != receipt.encoded_sha256
    {
        return Err("Fichier modifié. Opération refusée.".into());
    }
    Ok(receipt)
}

impl Receipt {
    fn checked_parent(&self) -> Result<&Path> {
        let parent = self.source.parent().ok_or(INVALID)?;
        let format = self
            .target
            .extension()
            .and_then(|x| x.to_str())
            .ok_or(INVALID)?
            .to_ascii_lowercase();
        if target_path(&self.source, &format)? != self.target
            || self.backup.file_name() != self.source.file_name()
        {
            return Err(INVALID.into());
        }
        let slot = self.backup.parent().ok_or(INVALID)?;
        let originals = slot.parent().ok_or(INVALID)?;
        let base = slot.ancestors().nth(3).ok_or(INVALID)?;
        if !valid_archive(base, originals)?
            || !slot.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                n.starts_with(PREFIX)
                    && n.len() == PREFIX.len() + 12
                    && n[PREFIX.len()..].bytes().all(|b| b.is_ascii_alphanumeric())
            })
        {
            return Err(INVALID.into());
        }
        for path in [originals, slot] {
            if path.is_symlink()
                || path.canonicalize().map_err(err)?
                    != path
                        .parent()
                        .ok_or(INVALID)?
                        .canonicalize()
                        .map_err(err)?
                        .join(path.file_name().ok_or(INVALID)?)
            {
                return Err(INVALID.into());
            }
        }
        regular(&self.backup)?;
        Ok(parent)
    }
    pub fn location(&self) -> Result<&Path> {
        self.checked_parent()?;
        self.backup.parent().ok_or_else(|| INVALID.into())
    }
    pub fn inspect(&self) -> Value {
        let Ok(parent) = self.checked_parent() else {
            // A completed restore or recycle removes the reserved file. The
            // original folder still identifies the volume.
            if let Some(parent) = self
                .source
                .parent()
                .filter(|p| p.is_absolute() && p.is_dir())
            {
                return json!({"missing":true,"volume":crate::system::volume(parent)});
            }
            return json!({"missing":true});
        };
        let original = regular(&self.backup).ok().map(|m| m.len());
        let target = regular(&self.target).ok().map(|m| m.len());
        json!({"original":original,"converted":target,"volume":crate::system::volume(parent),
            "missing":original.is_none()||target.is_none()})
    }
    pub fn trash(
        &self,
        stop: &dyn Fn() -> bool,
        send: impl FnOnce(&Path) -> Result<()>,
    ) -> Result<()> {
        self.checked_parent()?;
        let backup = Snapshot::take(&self.backup)?;
        let current = Snapshot::take(&self.target)?;
        if current.len >= backup.len
            || digest(&self.backup, stop)? != self.original_sha256
            || digest(&self.target, stop)? != self.encoded_sha256
        {
            return Err("Fichier modifié. Opération refusée.".into());
        }
        backup.check(&self.backup)?;
        current.check(&self.target)?;
        if stop() {
            return Err("Arrêté".into());
        }
        send(&self.backup)
    }
    pub fn restore(&self, stop: &dyn Fn() -> bool) -> Result<PathBuf> {
        let parent = self.checked_parent()?;
        if self.target != self.source {
            require_empty(&self.source)?
        }
        let backup = Snapshot::take(&self.backup)?;
        let current = Snapshot::take(&self.target)?;
        if digest(&self.backup, stop)? != self.original_sha256
            || digest(&self.target, stop)? != self.encoded_sha256
        {
            return Err("Fichier modifié. Restauration refusée.".into());
        }
        let retained =
            archive(parent, "Conversions")?.join(self.target.file_name().ok_or(INVALID)?);
        if stop() {
            return Err("Arrêté".into());
        }
        backup.check(&self.backup)?;
        current.check(&self.target)?;
        if self.backup.ancestors().nth(4) == Some(parent) {
            install(&self.target, &self.backup, &self.source, &retained)?;
        } else {
            let copy = copy_verified(&self.backup, parent, &self.original_sha256, stop)?;
            backup.check(&self.backup)?;
            current.check(&self.target)?;
            if stop() {
                return Err("Arrêté".into());
            }
            install(&self.target, &copy, &self.source, &retained)?;
            if backup.check(&self.backup).is_ok() {
                let _ = fs::remove_file(&self.backup);
            }
        }
        Ok(retained)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disk_full_and_no_hardlinks_leave_original_unchanged() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("input.mkv");
        let candidate = temp.path().join("next.mp4");
        let keep = temp.path().join("backup.mkv");
        fs::write(&source, b"original").unwrap();
        fs::write(&candidate, b"smaller").unwrap();
        for kind in [
            std::io::ErrorKind::StorageFull,
            std::io::ErrorKind::Unsupported,
        ] {
            for dest in [&source, &temp.path().join("input.mp4")] {
                assert!(
                    install_using(&source, &candidate, dest, &keep, |_, _| Err(
                        std::io::Error::from(kind)
                    ))
                    .is_err()
                );
                assert_eq!(fs::read(&source).unwrap(), b"original");
                assert_eq!(fs::read(&candidate).unwrap(), b"smaller");
                assert!(!keep.exists());
                if *dest != source {
                    assert!(!dest.exists());
                }
            }
        }
    }
    #[test]
    fn lost_history_recovers_only_a_verified_pair() {
        let temp = tempfile::tempdir().unwrap();
        let parent = temp.path();
        let slot = archive(parent, "Originals").unwrap();
        let source = parent.join("test.mkv");
        let backup = slot.join("test.mkv");
        let next = parent.join("next.mp4");
        let target = parent.join("test.mp4");
        fs::write(&source, b"original").unwrap();
        fs::write(&next, b"smaller").unwrap();
        save_recovery(
            &slot,
            &Receipt {
                source: source.clone(),
                target: target.clone(),
                backup: backup.clone(),
                original_bytes: Some(8),
                converted_bytes: Some(7),
                original_sha256: digest(&source, &|| false).unwrap(),
                encoded_sha256: digest(&next, &|| false).unwrap(),
            },
        )
        .unwrap();
        assert!(recover(&slot, &|| false).is_err());
        assert!(
            !fs::read_to_string(slot.join(JOURNAL))
                .unwrap()
                .contains("test.mkv")
        );
        install(&source, &next, &target, &backup).unwrap();
        // Simulate exit before a UI event can persist the receipt.
        assert!(recover(&slot, &|| true).is_err());
        fs::write(&target, b"altered").unwrap();
        assert!(recover(&slot, &|| false).is_err());
        fs::write(&target, b"smaller").unwrap();
        let legacy = parent.join(LEGACY);
        fs::rename(parent.join(OUTPUT), &legacy).unwrap();
        let slot = legacy.join("Originals").join(slot.file_name().unwrap());
        let recovered = recover(&slot, &|| false).unwrap();
        recovered.restore(&|| false).unwrap();
        assert_eq!(fs::read(&source).unwrap(), b"original");
        assert!(recover(&slot, &|| false).is_err());
    }
    #[test]
    fn corrupted_candidate_and_late_conflict_keep_the_original() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let source = dir.join("capture.mp4");
        assert!(
            cmd("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=s=160x90:r=15:d=1",
                    "-c:v",
                    "libx264"
                ])
                .arg(&source)
                .status()
                .unwrap()
                .success()
        );
        let v = probe(&source, &|| false).unwrap();
        let data = fs::read(&source).unwrap();
        let tmp = dir.join("candidate.part");
        let target = dir.join("capture.mkv");
        fs::write(&tmp, b"damaged").unwrap();
        assert!(
            commit(
                dir,
                &v,
                &source,
                &tmp,
                &Transform::default(),
                false,
                &|| false
            )
            .is_err()
        );
        let permanent = Transform {
            replace: true,
            permanent: true,
            ..Default::default()
        };
        assert!(commit(dir, &v, &source, &tmp, &permanent, false, &|| false).is_err());
        assert_eq!(fs::read(&source).unwrap(), data);
        assert!(!dir.join(OUTPUT).exists());
        fs::write(&tmp, &data).unwrap();
        fs::write(&target, b"unrelated").unwrap();
        assert!(
            commit(
                dir,
                &v,
                &target,
                &tmp,
                &Transform::default(),
                false,
                &|| false
            )
            .is_err()
        );
        assert_eq!(fs::read(&source).unwrap(), data);
        assert_eq!(fs::read(&target).unwrap(), b"unrelated");
    }
}
