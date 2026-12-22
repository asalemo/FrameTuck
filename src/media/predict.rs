use super::*;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub(super) struct Features {
    // Normalized motion, cut frequency, gradients, flat-region noise and bits/pixel.
    x: [f64; 5],
    identity: u64,
}
fn describe(y: &[u8], prev: &[u8]) -> [f64; 4] {
    let mut detail = 0.;
    let mut noise = 0.;
    let mut flat = 0;
    for i in (161..y.len() - 161).step_by(2) {
        if i % 160 == 159 {
            continue;
        }
        let v = y[i] as f64;
        let (l, r, u, d) = (
            y[i - 1] as f64,
            y[i + 1] as f64,
            y[i - 160] as f64,
            y[i + 160] as f64,
        );
        detail += (l - v).abs() + (u - v).abs();
        if (l - r).abs() + (u - d).abs() < 10. {
            noise += (v - (l + r + u + d) / 4.).abs();
            flat += 1;
        }
    }
    let motion = y
        .iter()
        .zip(prev)
        .map(|(a, b)| a.abs_diff(*b) as f64)
        .sum::<f64>()
        / y.len() as f64;
    [
        motion,
        if motion > 35. { 1. } else { 0. },
        detail / y.len() as f64,
        noise / f64::from(flat.max(1)),
    ]
}
pub(super) fn scenes(v: &Video, stop: &dyn Fn() -> bool) -> (Vec<f64>, Features) {
    analyze(v, stop, false)
}
pub(super) fn amd_features(v: &Video, stop: &dyn Fn() -> bool) -> Option<[f64; 5]> {
    let f = analyze(v, stop, true).1;
    (f.identity != 0).then_some(f.x)
}
fn analyze(v: &Video, stop: &dyn Fn() -> bool, brief: bool) -> (Vec<f64>, Features) {
    let fallback = || (vec![0.15, 0.5, 0.85], Features::default());
    let Ok(dir) = tempfile::tempdir() else {
        return fallback();
    };
    let raw = dir.path().join("scene.gray");
    let windows: &[f64] = if brief {
        &[0.35]
    } else if v.seconds > 180. {
        &[0.1, 0.3, 0.5, 0.7, 0.9]
    } else {
        &[0.]
    };
    let mut points = vec![];
    let mut total = [0.; 4];
    let mut n = 0.;
    for &f in windows {
        if stop() {
            return fallback();
        }
        let start = f * v.seconds;
        let mut c = tool("ffmpeg");
        c.args([
            "-nostdin",
            "-y",
            "-v",
            "error",
            "-threads",
            "2",
            "-protocol_whitelist",
            "file,pipe",
            "-ss",
            &start.to_string(),
            "-i",
        ])
        .arg(&v.path)
        .args([
            "-filter_threads",
            "1",
            "-vf",
            "fps=2,scale=160:90,format=gray",
            "-an",
            "-t",
            if brief {
                "3"
            } else if start > 0. {
                "6"
            } else {
                "180"
            },
            "-frames:v",
            "360",
            "-threads",
            "1",
            "-f",
            "rawvideo",
        ])
        .arg(&raw);
        if run(&mut c, stop, true).is_err() {
            continue;
        }
        let bytes = fs::read(&raw).unwrap_or_default();
        let mut prev = &[][..];
        for (i, y) in bytes.as_chunks::<{ 160 * 90 }>().0.iter().enumerate() {
            let a = describe(y, prev);
            prev = y;
            if i == 0 {
                continue;
            }
            for j in 0..4 {
                total[j] += a[j];
            }
            n += 1.;
            let t = start + i as f64 / 2.;
            if t > 1. && t < v.seconds - 2. && a[1] == 0. && a[2] > 1. {
                points.push((a[0] + a[2] * 0.5, t / v.seconds));
            }
        }
    }
    if n < 3. {
        return fallback();
    }
    let mut x = [0.; 5];
    for j in 0..4 {
        x[j] = (total[j] / n / [30., 0.35, 18., 6.][j]).min(1.);
    }
    x[4] = ((1.
        + v.size as f64 * 8. / (v.w as f64 * v.h as f64 * v.seconds * v.fps.max(1.)).max(1.)
            * 10.)
        .ln()
        / 3.)
        .min(1.);
    let info = Features {
        x,
        identity: v.size ^ total[0].to_bits().rotate_left(17),
    };
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    if points.len() < 8 || points.iter().all(|p| p.1 < 0.7) {
        return (fallback().0, info);
    }
    let mut pick = vec![];
    for pct in [50, 20, 85] {
        let i = points.len() * pct / 100;
        if let Some((_, (_, f))) = points
            .iter()
            .enumerate()
            .filter(|(_, p)| pick.iter().all(|x: &f64| (p.1 - x).abs() * v.seconds > 2.))
            .min_by_key(|(j, _)| i.abs_diff(*j))
        {
            pick.push(*f)
        }
    }

    (pick, info)
}
#[derive(Serialize, Deserialize)]
struct Record {
    key: String,
    features: Features,
    error: f64,
}
static LOCK: Mutex<()> = Mutex::new(());
fn infer(rows: &[Record], key: &str, f: &Features) -> (f64, f64, usize) {
    let mut near = vec![];
    for r in rows
        .iter()
        .filter(|r| r.key == key && r.features.identity != f.identity)
    {
        let distance = (r
            .features
            .x
            .iter()
            .zip(f.x)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f64>()
            / 5.)
            .sqrt();
        if distance < 0.32 {
            near.push((distance, r.error.clamp(-3., 3.)))
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(12);
    let n = near.len();
    if n < 3 {
        return (0., 0., n);
    }
    let mut errors: Vec<_> = near.iter().map(|p| p.1).collect();
    errors.sort_by(f64::total_cmp);
    let median = errors[n / 2];
    let dispersion = errors.iter().map(|e| (e - median).abs()).sum::<f64>() / n as f64;
    let similarity = 1. - near.iter().map(|p| p.0).sum::<f64>() / n as f64 / 0.32;
    let confidence = similarity * (1. - dispersion / 1.5).max(0.) * (n as f64 / 5.).min(1.);
    (
        if confidence >= 0.3 {
            (median * confidence).clamp(-1., 1.)
        } else {
            0.
        },
        confidence,
        n,
    )
}
pub(super) fn calibration(
    key: &str,
    f: &Features,
    update: Option<f64>,
) -> Option<(f64, f64, usize)> {
    if key.is_empty() || f.identity == 0 || std::env::var_os("FRAMETUCK_NO_CACHE").is_some() {
        return None;
    }
    let _guard = LOCK.lock().ok()?;
    let root = crate::profiles::config().ok()?;
    let path = root.join("calibration-v2.json");
    let mut rows: Vec<Record> = fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    if let Some(error) = update
        && std::env::var_os("FRAMETUCK_FREEZE_LEARNING").is_none()
    {
        rows.retain(|r| r.key != key || r.features.identity != f.identity);
        rows.push(Record {
            key: key.into(),
            features: f.clone(),
            error,
        });
        rows.drain(..rows.len().saturating_sub(512));
        fs::create_dir_all(&root).ok()?;
        let file = tempfile::NamedTempFile::new_in(&root).ok()?;
        serde_json::to_writer(&file, &rows).ok()?;
        file.persist(path).ok()?;
    }
    Some(infer(&rows, key, f))
}
#[test]
fn confidence_requires_consensus() {
    let f = Features::default();
    let mut rows: Vec<_> = (0..6)
        .map(|identity| Record {
            key: "a".into(),
            features: Features {
                x: [0.; 5],
                identity,
            },
            error: 1.,
        })
        .collect();
    assert_eq!(infer(&rows[..3], "a", &f).0, 0.);
    assert_eq!(infer(&rows, "b", &f).0, 0.);
    assert_eq!(infer(&rows, "a", &f).0, 1.);
    for r in &mut rows[1..3] {
        r.error = -3.
    }
    assert_eq!(infer(&rows, "a", &f).0, 0.);
}
pub(super) fn estimate(q: u32, s: f64, q2: u32, s2: f64, target: f64) -> (u32, f64) {
    let slope = ((s - s2) / (q2 as f64 - q as f64)).clamp(0.45, 3.);
    let shift = ((s - target) / slope).floor().clamp(-5., 5.);
    let result = (q as f64 + shift).clamp(16., 36.) as u32;
    (result, s - slope * (result as f64 - q as f64))
}
#[test]
fn interpolation() {
    assert_eq!(estimate(27, 91.14, 24, 93.52, 92.).0, 25);
    assert_eq!(estimate(27, 95., 31, 91., 92.), (30, 92.));
    assert_eq!(estimate(16, 80., 20, 79., 92.).0, 16);
    assert_eq!(estimate(36, 96., 32, 98., 92.).0, 36);
}
