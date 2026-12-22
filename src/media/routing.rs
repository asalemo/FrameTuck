use super::*;
use std::sync::Mutex;
#[derive(Default)]
pub(crate) struct Pool(Mutex<[usize; 2]>);
pub(super) struct Assignment<'a> {
    pool: &'a Pool,
    index: usize,
    pub mode: &'static str,
    pub report: Value,
}
impl Drop for Assignment<'_> {
    fn drop(&mut self) {
        if let Ok(mut active) = self.pool.0.lock() {
            active[self.index] -= 1;
        }
    }
}
#[derive(serde::Serialize, Clone, Copy)]
struct Trial {
    mode: &'static str,
    score: f64,
    seconds: f64,
    bytes: f64,
    quality: u32,
}
fn cost(t: Trial, busy: usize, policy: &str) -> f64 {
    let seconds = t.seconds.max(0.01) * (1. + busy as f64 * 0.65);
    let bytes = t.bytes.max(1.);
    match policy {
        "performance" => seconds,
        "storage" => bytes,
        _ => seconds.powf(0.35) * bytes.powf(0.65),
    }
}
fn trial(v: &Video, o: &Options, mode: &'static str, stop: &dyn Fn() -> bool) -> Result<Trial> {
    let dir = tempfile::tempdir().map_err(err)?;
    let sample = dir.path().join("probe.mkv");
    let offset = (v.seconds * 0.45 - 0.8).max(0.).to_string();
    let (scores, elapsed, _) = sample_scores(v, o, mode, &offset, &sample, stop)?;
    let clip = probe(&sample, stop)?;
    let score = scores.iter().sum::<f64>() / scores.len() as f64;
    // Project bytes at the quality target. The regular optimizer subsequently
    // measures a slope on representative scenes for the selected encoder.
    let change = ((score - o.transform.min_vmaf as f64) / 1.25).clamp(-5., 5.);
    let quality = (o.quality as f64 + change).floor().clamp(16., 36.) as u32;
    let bytes = (clip.size as f64 / clip.seconds
        * 2f64.powf((o.quality as f64 - quality as f64) / 6.)
        + o.ancillary_bps(v) as f64 / 8.)
        * v.seconds;
    Ok(Trial {
        mode,
        score,
        seconds: elapsed * v.seconds / clip.seconds,
        bytes,
        quality,
    })
}
impl Pool {
    pub(super) fn choose(
        &self,
        v: &Video,
        o: &Options,
        stop: &dyn Fn() -> bool,
    ) -> Result<Assignment<'_>> {
        let policy = o.transform.gpu_policy.as_str();
        let mut candidates = vec![];
        let mut failures = vec![];
        for (i, m) in ["nvenc", "amf"].into_iter().enumerate() {
            if stop() {
                return Err("Arrêté".into());
            }
            match trial(v, o, m, stop) {
                Ok(t) => candidates.push((i, t)),
                Err(e) => failures.push(format!("{m} · {e}")),
            }
        }
        let mut active = self.0.lock().map_err(err)?;
        let &(index, t) = candidates
            .iter()
            .min_by(|(i, a), (j, b)| {
                cost(*a, active[*i], policy).total_cmp(&cost(*b, active[*j], policy))
            })
            .ok_or_else(|| failures.join(" / "))?;
        let report = json!({"policy":policy,"selected":t.mode,"active":*active,"trials":candidates.iter().map(|(_,t)|t).collect::<Vec<_>>(),"errors":failures});
        active[index] += 1;
        Ok(Assignment {
            pool: self,
            index,
            mode: t.mode,
            report,
        })
    }
}
#[test]
fn respects_tradeoffs() {
    let a = Trial {
        mode: "nvenc",
        bytes: 100.,
        seconds: 8.,
        score: 92.,
        quality: 27,
    };
    let b = Trial {
        mode: "amf",
        bytes: 180.,
        seconds: 6.,
        ..a
    };
    assert!(cost(a, 0, "performance") > cost(b, 0, "performance"));
    assert!(cost(a, 1, "storage") < cost(b, 0, "storage"));
    assert!(cost(a, 0, "balanced") < cost(b, 0, "balanced"));
    assert!(cost(a, 0, "performance") < cost(b, 1, "performance"));
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub(super) struct Forecast {
    pub quality: u32,
    pub estimated: u64,
    pub ssim: f64,
    bytes_per_frame: f64,
}
impl Forecast {
    fn new(quality: u32, bytes_per_frame: f64, ssim: f64) -> Self {
        Self {
            quality,
            bytes_per_frame,
            ssim,
            estimated: 0,
        }
    }
    fn valid(&self) -> bool {
        self.bytes_per_frame.is_finite()
            && self.bytes_per_frame > 0.
            && (-1.0..=1.).contains(&self.ssim)
    }
    fn project(&mut self, seconds: f64, fps: f64, extra: u64) {
        self.estimated =
            ((self.bytes_per_frame * fps + extra as f64 / 8.) * seconds).round() as u64;
    }
}
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub(super) struct Forecasts {
    pub nvenc: Forecast,
    pub amf: Forecast,
}
// Compare three windows of up to 48 frames at constant quality. AMD's QP and NVIDIA's CQ
// are different scales. Never apply this estimate to a hard metric or cap.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Match {
    #[serde(default)]
    pub forecasts: Option<Forecasts>,
    pub quality: Option<u32>,
    ratio: f64,
    ssim_delta: f64,
    cached: bool,
    #[serde(default)]
    pub(super) predicted: bool,
    #[serde(default)]
    neighbors: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    descriptor: Option<Descriptor>,
}
fn acceptable(ratio: f64, delta: f64) -> bool {
    (0.9..=1.10).contains(&ratio) && delta >= -0.003
}
fn adjust(q: u32, ratio: f64) -> u32 {
    (q as f64 + (6. * ratio.log2()).round().clamp(-5., 5.)).clamp(16., 36.) as u32
}
fn key(v: &Video, o: &Options) -> Option<String> {
    use sha2::{Digest, Sha256};
    use std::io::{Read, Seek, SeekFrom};
    let mut hash = Sha256::new();
    hash.update(format!(
        "{}:{}:{:?}:{}:{}:{}",
        env!("CARGO_PKG_VERSION"),
        v.size,
        o.speed,
        o.codec,
        o.quality,
        o.geometry(v).filters
    ));
    hash.update(o.transform.extra.as_bytes());
    let mut file = fs::File::open(&v.path).ok()?;
    let mut block = vec![0; v.size.min(65536) as usize];
    let last = v.size - block.len() as u64;
    for offset in [0, last / 2, last] {
        file.seek(SeekFrom::Start(offset)).ok()?;
        file.read_exact(&mut block).ok()?;
        hash.update(&block);
    }
    Some(format!("{:02x?}", hash.finalize().as_slice()))
}
pub(super) fn matched(v: &Video, o: &Options, stop: &dyn Fn() -> bool) -> Result<Match> {
    let mut m = compare(v, o, stop)?;
    if let Some(pair) = &mut m.forecasts {
        for f in [&mut pair.nvenc, &mut pair.amf] {
            f.project(v.seconds, o.geometry(v).fps, o.ancillary_bps(v));
        }
    }
    Ok(m)
}
fn compare(v: &Video, o: &Options, stop: &dyn Fn() -> bool) -> Result<Match> {
    let cache = (!o.transform.no_learning && std::env::var_os("FRAMETUCK_NO_CACHE").is_none())
        .then(|| crate::profiles::config().ok())
        .flatten()
        .map(|p| p.join("dual-samples.json"));
    let id = cache.as_ref().and_then(|_| key(v, o));
    let rows: Vec<(String, Match)> = cache
        .as_ref()
        .and_then(|p| fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    if let Some((_, m)) = rows.iter().find(|(k, _)| Some(k) == id.as_ref())
        && m.forecasts
            .is_some_and(|p| p.nvenc.valid() && p.amf.valid())
        && !m.predicted
        && m.quality
            .is_none_or(|q| (16..=36).contains(&q) && acceptable(m.ratio, m.ssim_delta))
    {
        return Ok(Match {
            cached: true,
            ..m.clone()
        });
    }
    let descriptor = id.as_ref().and_then(|_| descriptor(v, o, stop));
    if o.transform.gpu_policy == "predict"
        && let (Some(key), Some(desc)) = (&id, &descriptor)
        && let Some(m) = infer(&rows, key, desc, o.quality)
    {
        return Ok(m);
    }
    let dir = tempfile::tempdir().map_err(err)?;
    let path = dir.path().join("compare.mkv");
    let sample = |mode: &str, q: u32| -> Result<(f64, f64)> {
        let mut opts = o.clone();
        opts.quality = q;
        let mut size = 0.;
        let mut sum = 0.;
        let mut count = 0;
        for fraction in [0.12, 0.48, 0.83] {
            let offset = (v.seconds * fraction - 0.8).max(0.).to_string();
            let (scores, _, _) = sample_scores(v, &opts, mode, &offset, &path, stop)?;
            size += fs::metadata(&path).map_err(err)?.len() as f64;
            sum += scores.iter().sum::<f64>();
            count += scores.len();
        }
        if count == 0 {
            return Err("SSIM indisponible".into());
        }
        Ok((size / count as f64, sum / count as f64))
    };
    let (bytes, score) = sample("nvenc", o.quality)?;
    let mut q = o.quality;
    let mut result = Match {
        forecasts: None,
        quality: None,
        ratio: 0.,
        ssim_delta: 0.,
        cached: false,
        predicted: false,
        neighbors: 0,
        descriptor,
    };
    for _ in 0..3 {
        let (size, value) = sample("amf", q)?;
        let ratio = size / bytes;
        let delta = value - score;
        result.forecasts = Some(Forecasts {
            nvenc: Forecast::new(o.quality, bytes, score),
            amf: Forecast::new(q, size, value),
        });
        result.ratio = ratio;
        result.ssim_delta = delta;
        if acceptable(ratio, delta) {
            result.quality = Some(q);
            break;
        }
        if ratio > 1.10 && delta < -0.003 {
            break;
        }
        let next = adjust(q, ratio).clamp(o.quality.saturating_sub(2), o.quality + 1);
        if next == q {
            break;
        }
        q = next;
    }
    if let (Some(p), Some(id)) = (cache, id)
        && std::env::var_os("FRAMETUCK_FREEZE_LEARNING").is_none()
        && !stop()
        && let Some(base) = p.parent()
        && fs::create_dir_all(base).is_ok()
    {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut rows: Vec<(String, Match)> = fs::read(&p)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        rows.retain(|(k, _)| k != &id);
        rows.insert(0, (id, result.clone()));
        rows.truncate(512);
        if let Ok(mut tmp) = tempfile::NamedTempFile::new_in(base)
            && serde_json::to_writer(&mut tmp, &rows).is_ok()
        {
            let _ = tmp.persist(p);
        }
    }
    Ok(result)
}
#[test]
fn matches_by_size_and_quality() {
    assert!(acceptable(1.05, -0.002));
    assert!(!acceptable(1.11, 0.01));
    assert!(!acceptable(0.8, -0.01));
    assert_eq!(adjust(27, 2.), 32);
    assert_eq!(adjust(17, 0.2), 16);
    assert_eq!(adjust(36, 2.), 36);
}

// Only measured comparisons are stored. Never feed an inferred choice back
// into the neighbours, even if the corresponding encode succeeds.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Descriptor {
    profile: String,
    values: [f64; 5],
}
fn descriptor(v: &Video, o: &Options, stop: &dyn Fn() -> bool) -> Option<Descriptor> {
    let g = o.geometry(v);
    Some(Descriptor {
        profile: format!(
            "{}:{}:{}:{:?}:{}:{}x{}:{}:{}:{}:{}",
            v.codec,
            o.codec,
            o.quality,
            o.speed,
            v.picture.ten_bit,
            g.w,
            g.h,
            g.filters,
            o.transform.extra,
            (v.fps / 10.).round(),
            v.picture.rotation
        ),
        values: predict::amd_features(v, stop)?,
    })
}
fn infer(rows: &[(String, Match)], id: &str, desc: &Descriptor, reference: u32) -> Option<Match> {
    let mut near = Vec::new();
    for (other, m) in rows {
        let Some(d) = &m.descriptor else { continue };
        let Some(pair) = m.forecasts else { continue };
        if !pair.nvenc.valid()
            || !pair.amf.valid()
            || pair.nvenc.quality != reference
            || pair.amf.quality.abs_diff(reference) > 2
            || m.quality.is_some_and(|q| q != pair.amf.quality)
        {
            continue;
        }
        if other == id || d.profile != desc.profile || m.predicted || m.cached {
            continue;
        }
        let distance = (d
            .values
            .iter()
            .zip(desc.values)
            .map(|(x, y)| (x - y).powi(2))
            .sum::<f64>()
            / 5.)
            .sqrt();
        if distance <= 0.32
            && m.quality.is_none_or(|q| {
                (16..=36).contains(&q)
                    && q.abs_diff(reference) <= 2
                    && acceptable(m.ratio, m.ssim_delta)
            })
        {
            near.push((distance, m));
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(5);
    let n = near.len();
    // Keep a distant unanimous rejection conservative: NVENC is the
    // reference, so there is no reason to spend six probes confirming it.
    let reject = n >= 4 && near.iter().all(|(_, m)| m.quality.is_none());
    if n < 3 || (near[0].0 > 0.20 && !reject) {
        return None;
    }
    let mut votes: Vec<_> = near.iter().filter_map(|(_, m)| m.quality).collect();
    let use_amd = votes.len() * 3 >= 2 * n;
    if !use_amd && votes.len() * 3 > n {
        return None;
    }
    votes.sort_unstable();
    let quality = if use_amd {
        if votes.last()? - votes.first()? > 2 {
            return None;
        }
        Some(votes[votes.len() / 2].min(reference + 1))
    } else {
        None
    };

    // Only interpolate measurements at the same encoder settings.
    let q = quality.unwrap_or_else(|| {
        let mut qs: Vec<_> = near
            .iter()
            .filter_map(|(_, m)| m.forecasts.map(|p| p.amf.quality))
            .collect();
        qs.sort_unstable();
        qs[n / 2]
    });
    let mut weight = 0.;
    let mut nv = Forecast::new(reference, 0., 0.);
    let mut amd = Forecast::new(q, 0., 0.);
    let mut used = 0;
    for (distance, m) in near {
        let pair = m.forecasts?;
        if pair.amf.quality != q {
            continue;
        }
        let w = 1. / (0.05 + distance);
        weight += w;
        used += 1;
        for (out, sample) in [(&mut nv, pair.nvenc), (&mut amd, pair.amf)] {
            out.bytes_per_frame += w * sample.bytes_per_frame;
            out.ssim += w * sample.ssim;
        }
    }
    if used < 3 {
        return None;
    }
    for f in [&mut nv, &mut amd] {
        f.bytes_per_frame /= weight;
        f.ssim /= weight;
        if !f.valid() {
            return None;
        }
    }
    let ratio = amd.bytes_per_frame / nv.bytes_per_frame;
    let ssim_delta = amd.ssim - nv.ssim;
    if use_amd && !acceptable(ratio, ssim_delta) {
        return None;
    }
    Some(Match {
        quality,
        ratio,
        ssim_delta,
        forecasts: Some(Forecasts {
            nvenc: nv,
            amf: amd,
        }),
        cached: false,
        predicted: true,
        neighbors: used,
        descriptor: None,
    })
}
#[test]
fn amd_requires_measured_neighbors() {
    let d = Descriptor {
        profile: "p".into(),
        values: [0.2; 5],
    };
    let mut rows: Vec<_> = (0..4)
        .map(|i| {
            (
                i.to_string(),
                Match {
                    forecasts: Some(Forecasts {
                        nvenc: Forecast::new(27, 100., 0.97),
                        amf: Forecast::new(26, 102., 0.969),
                    }),
                    quality: Some(26),
                    ratio: 1.,
                    ssim_delta: 0.,
                    cached: false,
                    predicted: false,
                    neighbors: 0,
                    descriptor: Some(d.clone()),
                },
            )
        })
        .collect();
    assert!(infer(&rows[..3], "0", &d, 27).is_none());
    let m = infer(&rows, "0", &d, 27).unwrap();
    assert!(m.predicted && m.quality == Some(26) && m.neighbors == 3);
    assert!(
        infer(
            &rows,
            "new",
            &Descriptor {
                values: [0.9; 5],
                ..d.clone()
            },
            27
        )
        .is_none()
    );
    assert!(
        infer(
            &rows,
            "new",
            &Descriptor {
                profile: "other".into(),
                ..d.clone()
            },
            27
        )
        .is_none()
    );
    let mut f = m.forecasts.unwrap().amf;
    f.project(10., 25., 8000);
    assert_eq!(f.estimated, 35500);
    assert!((f.ssim - 0.969).abs() < 1e-6);
    let mut bad = rows.clone();
    bad[1].1.forecasts = None;
    assert!(infer(&bad, "0", &d, 27).is_none());
    for (_, row) in &mut bad {
        if let Some(p) = &mut row.forecasts {
            p.amf.ssim = 0.90;
        }
    }
    assert!(infer(&bad, "new", &d, 27).is_none());
    rows[0].1.quality = None;
    rows[1].1.quality = None;
    assert!(infer(&rows, "new", &d, 27).is_none());
    rows[2].1.quality = None;
    assert!(infer(&rows, "new", &d, 27).unwrap().quality.is_none());
    let mid = Descriptor {
        values: [0.45; 5],
        ..d.clone()
    };
    assert!(infer(&rows, "new", &mid, 27).is_none());
    rows[3].1.quality = None;
    assert!(infer(&rows, "new", &mid, 27).unwrap().quality.is_none());
    rows[2].1.predicted = true;
    assert!(infer(&rows, "1", &d, 27).is_none());
}
