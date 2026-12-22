//! Shared studio, terminal and preset compatibility checks.
use super::*;

impl Options {
    pub fn remux(&self) -> bool {
        self.codec == "copy"
    }
    pub(super) fn validate_format(&self) -> Result<()> {
        let ok = match self.format.as_str() {
            "mkv" => matches!(
                self.codec.as_str(),
                "hevc" | "h264" | "av1" | "vp9" | "copy"
            ),
            "mp4" => matches!(self.codec.as_str(), "hevc" | "h264" | "av1" | "copy"),
            "mov" => matches!(self.codec.as_str(), "hevc" | "h264" | "copy"),
            "webm" => matches!(self.codec.as_str(), "av1" | "vp9" | "copy"),
            _ => false,
        };
        if !ok {
            return Err("Conteneur et codec incompatibles".into());
        }
        let sound = self.tracks.sound();
        if (self.format == "webm" && sound.starts_with("aac"))
            || (matches!(self.format.as_str(), "mov" | "mp4") && sound.starts_with("opus"))
        {
            return Err("Format audio incompatible".into());
        }
        let tr = &self.transform;
        if self.remux()
            && (self.target != 0
                || self.threshold != 0
                || self.limit != 0
                || tr.fps != 0
                || !tr.crop.is_empty()
                || tr.threads != 0
                || self.engine != "auto"
                || self.tracks != tracks::Settings::default()
                || tr.hw_decode
                || !tr.extra.is_empty())
        {
            return Err("Remux incompatible avec ces réglages".into());
        }
        self.extra_args()?;
        Ok(())
    }
    // Never pass a shell expression, file argument or arbitrary option to FFmpeg.
    pub(super) fn extra_args(&self) -> Result<Vec<&str>> {
        let error = "Options FFmpeg invalides";
        let text = &self.transform.extra;
        if text.len() > 128 || text.chars().any(|c| c.is_control()) {
            return Err(error.into());
        }
        let args: Vec<_> = text.split_ascii_whitespace().collect();
        let mut keys = std::collections::BTreeSet::new();
        let (pairs, rest) = args.as_chunks::<2>();
        if !rest.is_empty() {
            return Err(error.into());
        }
        for pair in pairs {
            let limit = match pair[0] {
                "-g" => 1..=1000,
                "-bf" if matches!(self.codec.as_str(), "h264" | "hevc") => 0..=8,
                "-refs" if matches!(self.codec.as_str(), "h264" | "hevc") => 1..=16,
                _ => return Err(error.into()),
            };
            if !keys.insert(pair[0])
                || !pair[1].bytes().all(|b| b.is_ascii_digit())
                || !pair[1].parse::<u32>().is_ok_and(|v| limit.contains(&v))
            {
                return Err(error.into());
            }
        }
        Ok(args)
    }
    pub fn modes_for(&self, v: &Video) -> Result<Vec<&'static str>> {
        let mut modes = self.modes()?;
        if self.remux() {
            if (self.format == "webm" && !matches!(v.codec.as_str(), "vp8" | "vp9" | "av1"))
                || (v.picture.rotation != 0 && !matches!(self.format.as_str(), "mov" | "mp4"))
            {
                return Err("Remux incompatible avec ce conteneur".into());
            }
        } else if v.picture.ten_bit {
            if self.codec == "h264" || (!v.picture.params().is_empty() && self.codec != "hevc") {
                return Err("Source 10 bits · utilisez H.265 ou le remux".into());
            }
            if v.picture.hdr() || !v.picture.params().is_empty() || self.engine == "auto" {
                modes.retain(|m| *m == "cpu");
                if modes.is_empty() {
                    return Err("HDR · utilisez Automatique ou CPU".into());
                }
            }
        }
        for t in self.streams(v) {
            let allowed = match self.format.as_str() {
                "webm" => matches!(
                    (t.kind.as_str(), t.codec.as_str()),
                    ("audio", "opus" | "vorbis") | ("subtitle", "webvtt")
                ),
                "mp4" | "mov" if t.kind == "subtitle" => t.codec == "mov_text",
                "mkv" if t.kind == "subtitle" => t.codec != "mov_text",
                _ => true,
            };
            if !allowed {
                return Err(format!(
                    "{} · {} → {}",
                    "Piste incompatible", t.codec, self.format
                ));
            }
        }
        Ok(modes)
    }
    pub(super) fn mux(&self, c: &mut Command) {
        let container = match self.format.as_str() {
            "mp4" | "mov" => {
                if self.codec == "hevc" {
                    c.args(["-tag:v", "hvc1"]);
                }
                c.args(["-movflags", "+faststart"]);
                &self.format
            }
            "webm" => "webm",
            _ => "matroska",
        };
        c.args(["-f", container]);
    }
}
