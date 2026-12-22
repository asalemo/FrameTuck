use super::*;
use std::io::Write;

#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct Transform {
    pub fps: u32,
    pub workers: u8,
    #[serde(skip)]
    pub replace: bool,
    #[serde(skip)]
    pub permanent: bool,
    #[serde(skip)]
    pub backup_dir: Option<PathBuf>,
    #[serde(skip)]
    pub quiet: bool,
    #[serde(skip)]
    pub unavailable: Vec<&'static str>,
    pub threads: u8,
    pub crop: String,
    pub decimal: bool,
    pub exact: bool,
    pub extra: String,
    pub hw_decode: bool,
    #[serde(skip)]
    pub cpu_verify: bool,
    pub min_vmaf: u32,
    pub vmaf_mode: String,
    pub gpu_policy: String,
    pub vmaf_device: String,
    pub no_learning: bool,
    pub output: Option<PathBuf>,
}

pub(super) struct Geometry {
    pub w: u64,
    pub h: u64,
    pub fps: f64,
    pub filters: String,
}
impl Options {
    pub(super) fn check_transform(&self) -> Result<()> {
        let t = &self.transform;
        if matches!(t.gpu_policy.as_str(), "matched" | "predict")
            && (self.engine != "dual" || self.target != 0 || t.min_vmaf != 0 || self.threshold != 0)
        {
            return Err(format!("{} · dual / Q", t.gpu_policy));
        }
        if !matches!(
            t.gpu_policy.as_str(),
            "" | "fixed"
                | "matched"
                | "predict"
                | "smart"
                | "pipeline"
                | "performance"
                | "balanced"
                | "storage"
        ) || !matches!(
            t.vmaf_mode.as_str(),
            "" | "balanced" | "fast" | "archive" | "full"
        ) || !matches!(t.vmaf_device.as_str(), "" | "auto" | "cuda" | "cpu")
            || t.workers > 4
            || (self.engine == "dual"
                && (t.workers == 4
                    || (t.workers == 3
                        && !matches!(t.gpu_policy.as_str(), "" | "fixed" | "pipeline"))))
            || t.threads > 64
            || !matches!(
                t.crop.as_str(),
                "" | "16:9" | "9:16" | "1:1" | "4:3" | "4:5"
            )
            || !matches!(t.fps, 0 | 12 | 15 | 24 | 25 | 30 | 48 | 50 | 60 | 120)
        {
            return Err("Profil invalide".into());
        }
        if (t.permanent && (!t.replace || t.backup_dir.is_some()))
            || (t.backup_dir.is_some() && !t.replace)
        {
            return Err("Destination incompatible".into());
        }
        if t.exact && (self.target == 0 || self.format != "mp4") {
            return Err("Taille exacte réservée au MP4".into());
        }
        Ok(())
    }
    pub(super) fn geometry(&self, v: &Video) -> Geometry {
        let mut filters = Vec::new();
        let (mut width, mut height) = (v.w, v.h);
        if let Some((x, y)) = self.transform.crop.split_once(':') {
            let ratio = x.parse::<f64>().unwrap_or(1.) / y.parse::<f64>().unwrap_or(1.);
            let even = |value: f64| ((value / 2.).round() as u64).max(1) * 2;
            if width as f64 / height as f64 > ratio {
                width = even(height as f64 * ratio).min(width);
            } else {
                height = even(width as f64 / ratio).min(height);
            }
            if (width, height) != (v.w, v.h) {
                filters.push(format!("crop={width}:{height}"))
            }
        }
        let (w, h) = dimensions(width, height, self.limit);
        if (w, h) != (width, height) {
            filters.push(format!("scale={w}:{h}"))
        }
        let mut fps = v.fps;
        if self.transform.fps != 0 && fps > self.transform.fps as f64 {
            fps = self.transform.fps as f64;
            filters.push(format!("fps={fps}"));
        }
        Geometry {
            w,
            h,
            fps,
            filters: filters.join(","),
        }
    }
    pub(super) fn extra_suffix(&self) -> String {
        let mut suffix = String::new();
        if !self.transform.extra.trim().is_empty() {
            suffix.push_str(".ff");
            for (i, key) in self.transform.extra.split_ascii_whitespace().enumerate() {
                if i % 2 == 0 {
                    suffix.push_str(key)
                } else {
                    suffix.push_str(&key.parse::<u32>().unwrap_or_default().to_string())
                }
            }
        }
        if self.transform.exact {
            suffix.push_str(".exact")
        }
        if self.transform.fps != 0 {
            suffix.push_str(&format!(".{}fps", self.transform.fps))
        }
        if !self.transform.crop.is_empty() {
            suffix.push_str(&format!(".crop{}", self.transform.crop.replace(':', "x")))
        }
        suffix
    }
    pub fn impact(&self, v: &Video, id: usize) -> Value {
        let g = self.geometry(v);
        let budget = self.modes_for(v).and_then(|_| self.video_rate(v));
        let bps = budget.as_ref().ok().copied().flatten();
        let risky = bps.is_some_and(|b| {
            (b as f64) < g.w as f64 * g.h as f64 * (if g.fps > 0. { g.fps } else { 30. }) * 0.045
        });
        json!({"id":id,"audit":self.audit(v,None),"w":g.w,"h":g.h,"fps":g.fps,"bps":bps,"risk":risky,"error":budget.err()})
    }

    // Only the explicit exact-size MP4 mode may reserve unused container space.
    // Retry with a corrected bitrate first. Never allocate large filler regions.
    pub(super) fn fit(
        &self,
        path: &Path,
        size: u64,
        rate: u64,
        attempt: u32,
        source: &Video,
    ) -> Result<Option<u64>> {
        let cap = self.cap().min(self.size_limit(source.size));
        let exact = self.transform.exact;
        let delta = cap.saturating_sub(size);
        if size == cap || (!exact && size < cap) {
            return Ok(None);
        }
        let allowed = (cap / 20).min(16 * 1024 * 1024);
        if exact && (8..=allowed).contains(&delta) {
            let mut out = fs::OpenOptions::new().write(true).open(path).map_err(err)?;
            out.seek(std::io::SeekFrom::End(0)).map_err(err)?;
            out.write_all(&(delta as u32).to_be_bytes()).map_err(err)?;
            out.write_all(b"free").map_err(err)?;
            out.set_len(cap).map_err(err)?;
            return Ok(None);
        }
        if attempt < if exact { 3 } else { 1 } {
            let change =
                (cap as f64 * if exact { 0.98 } else { 0.90 } - size as f64) * 8. / source.seconds;
            let next = ((rate as f64 + change) as u64).min(300_000_000);
            if next >= 64_000 && next != rate {
                return Ok(Some(next));
            }
        }
        Err(if exact {
            "Taille exacte inaccessible. Utilisez le plafond."
        } else {
            "Plafond dépassé. Augmente la taille cible ou réduis la résolution."
        }
        .into())
    }
}
