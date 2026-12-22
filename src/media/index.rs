//! Disposable local scan results. Only the scanner supplies paths and identities.
use super::*;
use sha2::{Digest, Sha256};
use std::io::Write;

fn entry(path: &Path, size: u64, modified: SystemTime, kind: &str) -> Option<PathBuf> {
    if std::env::var_os("FRAMETUCK_NO_CACHE").is_some() {
        return None;
    }
    let root = crate::profiles::config().ok()?.join("scan-cache-v1");
    let mut hash = Sha256::new();
    hash.update(path.as_os_str().as_encoded_bytes());
    hash.update(size.to_le_bytes());
    hash.update(
        modified
            .duration_since(SystemTime::UNIX_EPOCH)
            .ok()?
            .as_nanos()
            .to_le_bytes(),
    );
    hash.update(env!("CARGO_PKG_VERSION"));
    if let Ok(Some(dir)) = tool_directory() {
        hash.update(dir.as_os_str().as_encoded_bytes())
    }
    let key = format!(
        "{:032x}",
        u128::from_le_bytes(hash.finalize()[..16].try_into().ok()?)
    );
    Some(root.join(&key[..2]).join(format!("{key}.{kind}")))
}

fn read(path: &Path) -> Option<Vec<u8>> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 524288 {
        return None;
    }
    let data = fs::read(path).ok()?;
    let payload = data.get(32..)?;
    if Sha256::digest(payload)[..] != data[..32] {
        return None;
    }
    Some(payload.to_vec())
}

fn save(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if data.len() > 524256 {
        return Ok(());
    }
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    if dir.symlink_metadata()?.is_symlink() {
        return Ok(());
    }
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(&Sha256::digest(data))?;
    file.write_all(data)?;
    file.persist(path)?;
    // Sample one in 16 insertions per shard to avoid listing it for every file.
    if path.file_name().unwrap().as_encoded_bytes()[2] == b'0' {
        let mut files = Vec::new();
        let mut bytes = 0;
        for item in dir.read_dir()?.flatten() {
            let p = item.path();
            if !matches!(
                p.extension().and_then(|s| s.to_str()),
                Some("meta" | "jpg64")
            ) || p
                .file_stem()
                .and_then(|s| s.to_str())
                .is_none_or(|s| s.len() != 32 || !s.bytes().all(|b| b.is_ascii_hexdigit()))
            {
                continue;
            }
            if let Ok(m) = p.symlink_metadata()
                && m.is_file()
            {
                bytes += m.len();
                files.push((m.modified()?, p, m.len()));
            }
        }
        files.sort_unstable();
        let mut count = files.len();
        for (_, p, len) in files {
            if bytes <= 2 * 1024 * 1024 && count <= 256 {
                break;
            }
            if fs::remove_file(p).is_ok() {
                count -= 1;
                bytes -= len
            }
        }
    }
    Ok(())
}

pub fn inspect(path: &Path, stop: &dyn Fn() -> bool) -> Result<Video> {
    if stop() {
        return Err("Arrêté".into());
    }
    let meta = path.metadata().map_err(err)?;
    let time = meta.modified().map_err(err)?;
    let file = entry(path, meta.len(), time, "meta");
    if let Some(mut v) = file
        .as_deref()
        .and_then(read)
        .and_then(|s| serde_json::from_slice::<Video>(&s).ok())
        && v.modified == time
        && v.size == meta.len()
    {
        v.path = path.to_owned();
        v.cached = true;
        return Ok(v);
    }
    let v = probe(path, stop)?;
    if let Some(file) = file
        && v.modified == time
        && v.size == meta.len()
        && let Ok(data) = serde_json::to_vec(&v)
    {
        let _ = save(&file, &data);
    }
    Ok(v)
}

pub(super) fn thumbnail(v: &Video, generate: impl FnOnce() -> Result<String>) -> Result<String> {
    let file = entry(&v.path, v.size, v.modified, "jpg64");
    if let Some(url) = file
        .as_deref()
        .and_then(read)
        .and_then(|s| String::from_utf8(s).ok())
        && url.starts_with("data:image/jpeg;base64,")
    {
        return Ok(url);
    }
    let url = generate()?;
    if let Some(file) = file {
        let _ = save(&file, url.as_bytes());
    }
    Ok(url)
}
