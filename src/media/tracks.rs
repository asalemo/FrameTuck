use super::*;

#[derive(serde::Deserialize, PartialEq, Clone, Debug, serde::Serialize)]
pub struct Track {
    pub index: u64,
    pub kind: String,
    pub codec: String,
    pub language: String,
    pub channels: u64,
    pub forced: bool,
    pub bps: u64,
}
impl Track {
    pub(super) fn read(s: &Value) -> Result<Self> {
        let kind = s["codec_type"].as_str().ok_or("Type de piste absent")?;
        Ok(Self {
            index: s["index"].as_u64().ok_or("Index de piste absent")?,
            kind: kind.into(),
            codec: s["codec_name"].as_str().unwrap_or("unknown").into(),
            language: s["tags"]["language"].as_str().unwrap_or("und").into(),
            channels: s["channels"].as_u64().unwrap_or(0),
            forced: s["disposition"]["forced"] == 1,
            bps: s["bit_rate"]
                .as_str()
                .and_then(|b| b.parse().ok())
                .unwrap_or(if kind == "audio" { 192000 } else { 8000 }),
        })
    }
    pub(super) fn text(&self) -> bool {
        matches!(
            self.codec.as_str(),
            "ass" | "ssa" | "subrip" | "webvtt" | "mov_text" | "text"
        )
    }
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Settings {
    audio: String,
    sound: String,
    subtitles: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            audio: "all".into(),
            sound: "copy".into(),
            subtitles: "all".into(),
        }
    }
}
impl Settings {
    pub fn set_sound(&mut self, s: &str) {
        self.sound = s.into()
    }
    pub(super) fn sound(&self) -> &str {
        &self.sound
    }
    pub(super) fn recode(&self) -> bool {
        self.sound != "copy"
    }
    pub(super) fn validate(&self) -> Result<()> {
        if !matches!(self.audio.as_str(), "all" | "first" | "none")
            || !matches!(
                self.sound.as_str(),
                "copy" | "aac128" | "aac192" | "opus128" | "opus192"
            )
            || !matches!(self.subtitles.as_str(), "all" | "first" | "forced" | "none")
        {
            return Err("Pistes invalides".into());
        }
        Ok(())
    }
    pub(super) fn suffix(&self) -> String {
        if self == &Self::default() {
            String::new()
        } else {
            format!(".a-{}-{}.s-{}", self.audio, self.sound, self.subtitles)
        }
    }
}

impl Options {
    pub(super) fn streams(&self, v: &Video) -> Vec<Track> {
        if self.remux() {
            return v.tracks.clone();
        }
        let mut audio = false;
        let mut subs = false;
        let mut kept = Vec::new();
        for src in &v.tracks {
            let mut t = src.clone();
            match t.kind.as_str() {
                "audio" => {
                    if self.tracks.audio == "none" || (audio && self.tracks.audio == "first") {
                        continue;
                    }
                    audio = true;
                    if self.tracks.sound != "copy" {
                        t.codec = if self.tracks.sound.starts_with("opus") {
                            "opus"
                        } else {
                            "aac"
                        }
                        .into();
                        t.bps = if self.tracks.sound.ends_with("128") {
                            128000
                        } else {
                            192000
                        };
                        t.channels = 2;
                    }
                }
                "subtitle" => {
                    match self.tracks.subtitles.as_str() {
                        "none" => continue,
                        "first" if subs => continue,
                        "forced" if !t.forced => continue,
                        _ => {}
                    }
                    subs = true;
                    if self.format == "webm" && t.text() {
                        t.codec = "webvtt".into()
                    }
                    if matches!(self.format.as_str(), "mp4" | "mov") && t.text() {
                        t.codec = "mov_text".into()
                    }
                    if self.format == "mkv" && t.codec == "mov_text" {
                        t.codec = "subrip".into()
                    }
                }
                _ => {}
            }
            kept.push(t)
        }
        kept
    }
    pub(super) fn ancillary_bps(&self, v: &Video) -> u64 {
        self.streams(v)
            .iter()
            .fold(0u64, |sum, t| sum.saturating_add(t.bps))
    }
    pub(super) fn map_tracks(&self, v: &Video, c: &mut Command) -> Result<()> {
        let mut sub = 0;
        for t in self.streams(v) {
            c.arg("-map").arg(format!("0:{}", t.index));
            if t.kind == "subtitle" {
                if self.format == "mp4" && !t.text() {
                    return Err("Sous-titres image incompatibles avec MP4. Utilisez MKV ou retirez ces pistes.".into());
                }
                if v.tracks
                    .iter()
                    .any(|source| source.index == t.index && source.codec != t.codec)
                {
                    c.arg(format!("-c:s:{sub}")).arg(&t.codec);
                }
                sub += 1;
            }
        }
        if self.tracks.audio != "none"
            && self.tracks.sound != "copy"
            && v.tracks.iter().any(|t| t.kind == "audio")
        {
            c.args([
                "-c:a",
                if self.tracks.sound.starts_with("opus") {
                    "libopus"
                } else {
                    "aac"
                },
                "-ac:a",
                "2",
                "-b:a",
                if self.tracks.sound.ends_with("128") {
                    "128k"
                } else {
                    "192k"
                },
            ]);
        }
        Ok(())
    }
    pub(super) fn tracks_match(&self, src: &Video, out: &Video) -> bool {
        fn inventory(items: &[Track]) -> Vec<(&str, &str, u64)> {
            let mut result: Vec<_> = items
                .iter()
                .map(|t| (t.kind.as_str(), t.codec.as_str(), t.channels))
                .collect();
            result.sort_unstable();
            result
        }
        inventory(&self.streams(src)) == inventory(&out.tracks)
    }
}

pub fn extract_track(
    root: &Path,
    v: &Video,
    index: u64,
    output: Option<&Path>,
    stop: &dyn Fn() -> bool,
) -> Result<String> {
    let track = v
        .tracks
        .iter()
        .find(|t| t.index == index)
        .ok_or("Piste absente")?;
    let (ext, fmt, codec) = match track.kind.as_str() {
        "audio" => ("mka", "matroska", "copy"),
        "subtitle" if track.text() => ("srt", "srt", "subrip"),
        "subtitle" => ("mks", "matroska", "copy"),
        _ => return Err("Piste incompatible".into()),
    };
    let (dir, file) = destination(root, v, output)?;
    let dest = dir.join(format!("{file}.track-{index}.{ext}"));
    if dest.exists() {
        return Err("Déjà présent".into());
    }
    let tmp = Builder::new()
        .suffix(".part")
        .tempfile_in(&dir)
        .map_err(err)?
        .into_temp_path();
    run(
        tool("ffmpeg")
            .args([
                "-v",
                "error",
                "-nostdin",
                "-xerror",
                "-y",
                "-protocol_whitelist",
                "file,pipe",
                "-i",
            ])
            .arg(&v.path)
            .arg("-map")
            .arg(format!("0:{index}"))
            .args(["-map_chapters", "-1", "-c", codec, "-f", fmt])
            .arg(&tmp),
        stop,
        false,
    )?;
    if stop() {
        return Err("Arrêté".into());
    }
    if tmp.metadata().map_err(err)?.len() == 0 {
        return Err("Piste vide".into());
    }
    verify_source(root, v)?;
    tmp.persist_noclobber(&dest).map_err(err)?;
    Ok(dest.to_string_lossy().to_string())
}
