//! Portable settings are intentionally narrower than a running job.
//! Use typed fields throughout so duplicate keys are rejected by serde too.
use crate::media::{Options, Result, err};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

const MAX: u64 = 16384;
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    #[serde(rename = "type")]
    kind: String,
    pub name: String,
    options: Settings,
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Settings {
    engine: String,
    codec: String,
    format: String,
    quality: u32,
    limit: u32,
    speed: String,
    target: u32,
    threshold: u32,
    min_gain: i32,
    tracks: Tracks,
    transform: Transform,
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Tracks {
    audio: String,
    sound: String,
    subtitles: String,
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Transform {
    workers: u8,
    threads: u8,
    fps: u32,
    crop: String,
    decimal: bool,
    exact: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    extra: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    hw_decode: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    min_vmaf: Option<u32>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    vmaf_mode: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    gpu_policy: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    vmaf_device: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    no_learning: Option<bool>,
}

fn check(ok: bool, field: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(format!("Profil invalide · {field}"))
    }
}
impl Profile {
    pub fn parse(raw: &str) -> Result<Self> {
        check(raw.len() <= MAX as usize, "16 KiB")?;
        let mut profile: Self = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("Profil invalide · {e}"))?;
        check(profile.kind == "FrameTuck/1", "type (FrameTuck/1)")?;
        profile.name = profile.name.trim().to_owned();
        check(
            !profile.name.is_empty()
                && profile.name.encode_utf16().count() <= 55
                && !profile.name.chars().any(char::is_control),
            "name",
        )?;
        profile.options()?;
        Ok(profile)
    }
    pub fn options(&self) -> Result<Options> {
        let o = &self.options;
        let tr = &o.transform;
        check(
            matches!(o.format.as_str(), "mp4" | "mkv" | "mov" | "webm"),
            "format",
        )?;
        check(
            matches!(o.codec.as_str(), "hevc" | "h264" | "av1" | "copy" | "vp9"),
            "codec",
        )?;
        check(
            matches!(o.speed.as_str(), "fast" | "standard" | "thorough"),
            "speed",
        )?;
        check((16..=36).contains(&o.quality), "quality (16–36)")?;
        check(
            matches!(
                o.min_gain,
                -1 | 0 | 5 | 10 | 15 | 20 | 25 | 30 | 40 | 50 | 60 | 75 | 90
            ),
            "minGain",
        )?;
        check(
            matches!(o.limit, 0 | 480 | 720 | 1080 | 1440 | 2160),
            "limit",
        )?;
        check(o.target <= 1_000_000, "target")?;
        check(
            o.threshold == 0 || (o.target == 0 && (90..=99).contains(&o.threshold)),
            "threshold / target",
        )?;
        check(
            matches!(o.tracks.audio.as_str(), "all" | "first" | "none"),
            "tracks.audio",
        )?;
        check(
            matches!(
                o.tracks.sound.as_str(),
                "copy" | "aac128" | "aac192" | "opus128" | "opus192"
            ),
            "tracks.sound",
        )?;
        check(
            matches!(
                o.tracks.subtitles.as_str(),
                "all" | "first" | "none" | "forced"
            ),
            "tracks.subtitles",
        )?;
        check(
            (1..=4).contains(&tr.workers) && (o.engine != "dual" || matches!(tr.workers, 2 | 3)),
            "transform.workers",
        )?;
        check(
            matches!(tr.threads, 0 | 1 | 2 | 4 | 6 | 8 | 12 | 16 | 24 | 32),
            "transform.threads",
        )?;
        check(
            matches!(tr.fps, 0 | 12 | 15 | 24 | 25 | 30 | 48 | 50 | 60 | 120),
            "transform.fps",
        )?;
        check(
            matches!(
                tr.crop.as_str(),
                "" | "16:9" | "9:16" | "1:1" | "4:3" | "4:5"
            ),
            "transform.crop",
        )?;
        check(
            !tr.exact || (o.format == "mp4" && o.target != 0),
            "transform.exact / target / format",
        )?;
        check(
            tr.min_vmaf.is_none_or(|n| (80..=99).contains(&n)),
            "transform.min_vmaf",
        )?;
        let opts: Options =
            serde_json::from_value(serde_json::to_value(o).map_err(err)?).map_err(err)?;
        opts.modes()
            .map_err(|e| format!("engine · {} · {e}", o.engine))?;
        Ok(opts)
    }
    pub fn read(path: &Path) -> Result<Self> {
        let meta = path.symlink_metadata().map_err(err)?;
        check(
            meta.is_file() && meta.len() <= MAX,
            "16 KiB / fichier ordinaire",
        )?;
        let mut raw = String::new();
        fs::File::open(path)
            .map_err(err)?
            .take(MAX + 1)
            .read_to_string(&mut raw)
            .map_err(err)?;
        Self::parse(&raw)
    }
    pub fn save(&self, dir: &Path, snapshot: bool) -> Result<PathBuf> {
        if !snapshot {
            shared_name(&self.name)?;
        }
        let contents = serde_json::to_vec_pretty(self).map_err(err)?;
        check(contents.len() <= MAX as usize, "16 KiB")?;
        let key = if snapshot {
            contents.clone()
        } else {
            self.name.to_lowercase().into_bytes()
        };
        use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
        let id = URL_SAFE_NO_PAD.encode(Sha256::digest(key));
        let path = dir.join(format!("FrameTuck-{}.ftprofile", &id[..20]));
        if snapshot && path.exists() {
            check(
                serde_json::to_vec_pretty(&Self::read(&path)?).map_err(err)? == contents,
                "Conflit",
            )?;
            return Ok(path);
        }
        let mut tmp = tempfile::Builder::new()
            .prefix(".profile-")
            .tempfile_in(dir)
            .map_err(err)?;
        tmp.write_all(&contents).map_err(err)?;
        tmp.as_file().sync_all().map_err(err)?;
        tmp.persist_noclobber(&path)
            .map_err(|e| format!("{} · {e}", self.name))?;
        Ok(path)
    }
}
fn portable_at(exe: &Path) -> Option<PathBuf> {
    let base = exe.parent()?;
    let marker = |dir: &Path| {
        dir.join("portable.ini")
            .symlink_metadata()
            .is_ok_and(|m| m.is_file())
    };
    if marker(base) {
        return Some(base.join("FrameTuckData"));
    }
    if base.file_name().is_some_and(|s| s == "bin") && marker(base.parent()?) {
        return Some(base.parent()?.join("FrameTuckData"));
    }
    None
}

pub fn portable_dir() -> Option<PathBuf> {
    static PORTABLE: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    PORTABLE
        .get_or_init(|| env::current_exe().ok().and_then(|path| portable_at(&path)))
        .clone()
}

#[cfg(test)]
#[test]
fn portable_marker_is_shared_with_bin_only() {
    let dir = tempfile::tempdir().unwrap();
    let main = dir.path().join("FrameTuck.exe");
    let cli = dir.path().join("bin/frametuck.exe");
    assert!(portable_at(&main).is_none());
    fs::write(dir.path().join("portable.ini"), "").unwrap();
    assert_eq!(portable_at(&main), Some(dir.path().join("FrameTuckData")));
    assert_eq!(portable_at(&cli), portable_at(&main));
    assert!(portable_at(&dir.path().join("other/application")).is_none());
}

pub fn config() -> Result<PathBuf> {
    #[cfg(feature = "smoke")]
    if let Some(p) = env::var_os("FRAMETUCK_TEST_CONFIG") {
        return Ok(PathBuf::from(p));
    }
    if let Some(root) = portable_dir() {
        return Ok(root);
    }
    let base = if cfg!(windows) {
        env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        env::var_os("HOME").map(|p| PathBuf::from(p).join("Library/Application Support"))
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .filter(|p| Path::new(p).is_absolute())
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
    };
    let base = base
        .filter(|p| p.is_absolute())
        .ok_or("Configuration inaccessible")?
        .join("FrameTuck");
    Ok(base)
}
pub fn folder() -> Result<Option<PathBuf>> {
    if let Some(path) = env::var_os("FRAMETUCK_PROFILES").filter(|p| !p.is_empty()) {
        return std::path::absolute(path).map(Some).map_err(err);
    }
    let file = config()?.join("profile-folder.json");
    match fs::read(file) {
        Ok(data) => serde_json::from_slice::<Option<PathBuf>>(&data).map_err(err),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(err(e)),
    }
}
pub fn set_folder(dir: Option<&Path>) -> Result<()> {
    if env::var_os("FRAMETUCK_PROFILES").is_some_and(|p| !p.is_empty()) {
        return Err("FRAMETUCK_PROFILES".into());
    }
    if let Some(p) = dir
        && (!p.is_absolute() || !p.is_dir())
    {
        return Err("Dossier inaccessible".into());
    }
    let base = config()?;
    fs::create_dir_all(&base).map_err(err)?;
    let mut tmp = tempfile::NamedTempFile::new_in(&base).map_err(err)?;
    serde_json::to_writer(&mut tmp, &dir).map_err(err)?;
    tmp.as_file().sync_all().map_err(err)?;
    tmp.persist(base.join("profile-folder.json")).map_err(err)?;
    Ok(())
}
// The studio and CLI use the same embedded JSON. Never execute a preset as JS.
pub fn presets() -> Result<&'static serde_json::Value> {
    static DATA: std::sync::OnceLock<Result<serde_json::Value>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        let raw = include_str!("../ui/presets.js")
            .strip_prefix("const presetData=")
            .ok_or("Catalogue invalide")?;
        serde_json::from_str(raw).map_err(err)
    })
    .as_ref()
    .map_err(Clone::clone)
}

fn shared_name(name: &str) -> Result<()> {
    let lower = name.to_lowercase();
    if presets()?["builtIns"].get(&lower).is_some()
        || lower.starts_with("--")
        || lower.ends_with(".json")
        || lower.ends_with(".ftprofile")
    {
        return Err(format!("{name} · Nom réservé. Choisissez un nom unique."));
    }
    Ok(())
}

#[derive(Default, Serialize)]
pub struct Catalog {
    pub profiles: Vec<Profile>,
    pub errors: Vec<String>,
    #[serde(skip)]
    names: std::collections::BTreeSet<String>,
    #[serde(skip)]
    count: usize,
}

impl Catalog {
    fn check_capacity(&self) -> Result<()> {
        check(self.count < 512, "512 profils maximum")
    }

    pub fn add(&self, dir: &Path, profile: &Profile) -> Result<()> {
        self.check_capacity()?;
        if self.names.contains(&profile.name.to_lowercase()) {
            return Err("Choisissez un nom unique.".into());
        }
        profile.save(dir, false)?;
        Ok(())
    }
}
pub fn catalog(dir: &Path) -> Result<Catalog> {
    let mut c = Catalog::default();
    let mut ambiguous = std::collections::BTreeSet::new();
    for f in fs::read_dir(dir).map_err(err)? {
        let path = f.map_err(err)?.path();
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("ftprofile"))
        {
            continue;
        }
        c.check_capacity()?;
        c.count += 1;
        let candidate = Profile::read(&path).and_then(|p| {
            shared_name(&p.name)?;
            Ok(p)
        });
        match candidate {
            Ok(p) if c.names.insert(p.name.to_lowercase()) => c.profiles.push(p),
            Ok(p) => {
                ambiguous.insert(p.name.to_lowercase());
                c.errors
                    .push(format!("{} · Choisissez un nom unique.", p.name));
            }
            Err(e) => c.errors.push(format!(
                "{} · {e}",
                path.file_name().unwrap_or_default().to_string_lossy()
            )),
        }
    }
    c.profiles
        .retain(|p| !ambiguous.contains(&p.name.to_lowercase()));
    c.profiles.sort_by_key(|p| p.name.to_lowercase());
    Ok(c)
}
pub fn resolve(name: &str, folder_override: Option<&Path>) -> Result<Options> {
    let path = Path::new(name);
    if path.extension().is_some_and(|ext| {
        ext.eq_ignore_ascii_case("json") || ext.eq_ignore_ascii_case("ftprofile")
    }) {
        return Profile::read(path)?.options();
    }
    let dir = match folder_override {
        Some(p) => p.to_owned(),
        None => folder()?.ok_or_else(|| format!("Profil inconnu · {name}"))?,
    };
    let c = catalog(&dir)?;
    c.profiles
        .into_iter()
        .find(|p| p.name.to_lowercase() == name.to_lowercase())
        .ok_or_else(|| format!("Profil inconnu · {name} {}", c.errors.join(" · ")))?
        .options()
}

#[cfg(test)]
mod tests {
    use super::*;
    const RAW: &str = include_str!("../docs/examples/profiles/archive-96.json");
    #[test]
    fn vmaf_profile_round_trips() {
        let text = include_str!("../docs/examples/profiles/vmaf-92.json");
        let p = Profile::parse(text).unwrap();
        let exported = serde_json::to_string(&p).unwrap();
        assert_eq!(
            Profile::parse(&exported)
                .unwrap()
                .options()
                .unwrap()
                .transform
                .min_vmaf,
            92
        );
        assert!(Profile::parse(&text.replace("92", "100")).is_err());
    }
    #[test]
    fn typed_profiles_reject_silent_overrides() {
        for (old, new) in [
            ("minGain", "minGian"),
            ("\"minGain\": 20", "\"minGain\": 20, \"minGain\": 10"),
            ("\"fps\": 0", "\"fps\": 0, \"replace\": true"),
            ("\"fps\": 0", "\"fps\": 0, \"output\": \"x\""),
            ("\"copy\"", "\"flac\""),
            ("\"quality\": 21", "\"quality\": 45"),
            ("\"workers\": 1", "\"workers\": 7"),
            ("\"target\": 0", "\"target\": 10"),
            ("FrameTuck/1", "FrameTuck/9"),
        ] {
            assert!(Profile::parse(&RAW.replace(old, new)).is_err(), "{new}");
        }
        assert!(Profile::parse(&" ".repeat(16385)).is_err());
    }
    #[test]
    fn ambiguous_shared_names_cannot_shadow_cli_presets() {
        let folder = tempfile::tempdir().unwrap();
        for name in [
            "archive",
            "ARCHIVE",
            "--json",
            "digital.json",
            "My.ftprofile",
        ] {
            let profile = Profile::parse(&RAW.replace("Archive 96", name)).unwrap();
            let file = profile.save(folder.path(), true).unwrap();
            let c = catalog(folder.path()).unwrap();
            assert!(c.profiles.is_empty(), "{name}");
            assert!(profile.save(folder.path(), false).is_err());
            assert!(Profile::read(&file).is_ok());
        }
    }

    #[test]
    fn shared_profiles_survive_a_bad_neighbor() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        let p = Profile::parse(RAW).unwrap();
        let path = p.save(dir, false).unwrap();
        assert!(p.save(dir, false).is_err());
        fs::write(dir.join("bad.ftprofile"), "{").unwrap();
        assert_eq!(catalog(dir).unwrap().errors.len(), 1);
        assert_eq!(resolve("archive 96", Some(dir)).unwrap().min_gain, 20);
        fs::copy(path, dir.join("duplicate.ftprofile")).unwrap();
        assert!(resolve("Archive 96", Some(dir)).is_err());
        assert!(catalog(dir).unwrap().add(dir, &p).is_err());
        assert_eq!(p.save(dir, true).unwrap(), p.save(dir, true).unwrap());
    }
}
