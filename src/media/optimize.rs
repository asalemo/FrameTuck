use super::*;
use std::sync::{Arc, Mutex};

// The interpolation slope is bounded below by 0.45. Below this
// margin the integer quality cannot move, so a second sample adds no value.
fn stable_quality(margin: f64, confidence: f64, n: usize) -> bool {
    confidence >= 0.6 && n >= 5 && (0.0..0.449).contains(&margin)
}
#[test]
fn skips_only_confident_unchanged_quality() {
    assert!(stable_quality(0.3, 0.7, 6));
    for (delta, c, n) in [(-0.1, 0.8, 8), (0.45, 0.8, 8), (0.1, 0.5, 8), (0.2, 0.9, 3)] {
        assert!(!stable_quality(delta, c, n));
    }
}
#[derive(Debug, Clone)]
pub(super) struct Plan {
    pub mode: &'static str,
    pub quality: u32,
    calibration: String,
    features: predict::Features,
    confidence: f64,
    neighbors: usize,
    raw: f64,
    bias: f64,
    score: f64,
    estimated: u64,
    size: u64,
    limit: u64,
    min_gain: i32,
    segments: usize,
    threshold: u32,
    floor: u32,
    trials: Vec<Value>,
    capped: bool,
    over_cap: bool,
    samples: Vec<Value>,
    worst: f64,
    elapsed: f64,
}
impl Plan {
    pub(super) fn learn(&self, q: u32, score: f64) {
        // A retry proved the original prediction too aggressive. Move the
        // next estimate towards the Q that actually cleared the floor.
        let correction = if q < self.quality {
            self.bias - f64::from(self.quality - q) * 0.85
        } else {
            score - self.raw
        };
        predict::calibration(&self.calibration, &self.features, Some(correction));
    }
    pub(super) fn good_quality(&self) -> bool {
        if self.floor > 0 {
            self.score >= self.floor as f64
        } else {
            self.score >= f64::from(self.threshold) / 100.
        }
    }
    pub fn accepted(&self) -> bool {
        self.good_quality() && !self.over_cap && self.estimated <= self.limit
    }
    pub fn report(&self, estimate: bool) -> Value {
        let (state, reason) = if !self.good_quality() {
            if self.floor > 0 {
                ("VMAF insuffisant", "min_vmaf")
            } else {
                ("SSIM insuffisant", "min_ssim")
            }
        } else if self.over_cap {
            ("Dépassement possible", "target_size")
        } else if !self.accepted() {
            ("Gain estimé insuffisant", "estimated_gain")
        } else {
            ("Conseillé", "accepted")
        };
        json!({"state":state,"reason":reason,"estimate":estimate,"capped":self.capped,"mode":self.mode,"quality":self.quality,
            "confidence":self.confidence,"neighbors":self.neighbors,"bias":self.bias,"metric":if self.floor>0{"VMAF"}else{"SSIM"},"targetVmaf":self.floor,"trials":self.trials,"samples":self.samples,"worst":self.worst,"elapsed":self.elapsed,"score":self.score,"estimated":self.estimated,"segments":self.segments,
            "accepted":self.accepted(),"minGain":self.min_gain,"expectedSaving":if self.accepted(){self.size as i128-self.estimated as i128}else{0}})
    }
}
#[derive(Debug)]
pub(super) struct Entry {
    options: Options,
    plan: Plan,
}
pub(super) type Cache = Arc<Mutex<Option<Entry>>>;

fn unchanged(v: &Video) -> Result<()> {
    let meta = v.path.metadata().map_err(err)?;
    if meta.len() != v.size || meta.modified().map_err(err)? != v.modified {
        return Err("Source modifiée, réanalyse requise".into());
    }
    Ok(())
}

pub(super) fn plan(
    v: &Video,
    o: &Options,
    worker: Option<&str>,
    stop: &dyn Fn() -> bool,
    mut progress: impl FnMut(f64),
) -> Result<Plan> {
    let modes = o.modes_for(v)?;
    let floor = o.transform.min_vmaf;
    if floor > 0 && v.picture.hdr() {
        return Err("VMAF · SDR uniquement".into());
    }
    let mut key = o.clone();
    key.transform.output = None;
    key.transform.replace = false;
    key.transform.workers = 0;
    key.transform.unavailable.clear();
    unchanged(v)?;
    if stop() {
        return Err("Arrêté".into());
    }
    if let Some(entry) = v.cache.lock().map_err(err)?.as_ref()
        && entry.options == key
        && modes.contains(&entry.plan.mode)
        && worker.is_none_or(|m| m == entry.plan.mode)
    {
        return Ok(entry.plan.clone());
    }
    if floor > 0 && o.transform.vmaf_device == "cuda" && !vmaf::available() {
        return Err("VMAF CUDA · Module absent".into());
    }
    if floor > 0 && !vmaf::available() && !filters_available().1 {
        return Err("VMAF indisponible".into());
    }
    let dir = tempfile::tempdir().map_err(err)?;
    let sample = dir.path().join("clip.mkv");
    let predictive = floor > 0 && o.transform.vmaf_mode != "archive";
    let (scene, features) = if predictive {
        predict::scenes(v, stop)
    } else {
        (vec![], predict::Features::default())
    };
    let fractions: &[f64] = if v.seconds >= 15. && !scene.is_empty() {
        &scene
    } else if v.seconds < 6. {
        &[0.5]
    } else if v.seconds < 15. {
        &[0.25, 0.75]
    } else if floor > 0 && v.seconds >= 60. {
        &[0.1, 0.3, 0.5, 0.7, 0.9]
    } else {
        &[0.15, 0.5, 0.85]
    };
    let mut last = String::from("Aucun encodeur disponible");
    for mode in modes.into_iter().filter(|m| worker.is_none_or(|w| w == *m)) {
        let mut measure = |settings: &Options, pass: usize, focus: Option<f64>| -> Result<Plan> {
            let mut samples = vec![];
            let mut worst = 0.;
            let mut wall = 0.;
            let mut duration = 0.;
            let mut size = 0u64;
            let mut score = f64::INFINITY;
            let mut total = 0.;
            for (i, f) in fractions.iter().enumerate() {
                if focus.is_some_and(|at| at != (v.seconds * f - 0.8).max(0.)) {
                    continue;
                }
                if stop() {
                    return Err("Arrêté".into());
                }
                let fraction = (pass as f64 + i as f64 / fractions.len() as f64)
                    / if predictive {
                        2.
                    } else if floor > 0 {
                        4.
                    } else if o.threshold == 0 {
                        1.
                    } else {
                        2.
                    };
                progress(fraction * 100.);
                let at = (v.seconds * f - 0.8).max(0.);
                let (scores, elapsed, device) =
                    sample_scores(v, settings, mode, &at.to_string(), &sample, stop)?;
                let mean = scores.iter().sum::<f64>() / scores.len() as f64;
                if samples.is_empty() || mean < score {
                    worst = at;
                }
                total += mean;
                score = score.min(mean);
                let clip = probe(&sample, stop)?;
                if clip.codec != o.codec || !v.picture.preserved(&clip.picture, false) {
                    return Err("Codec d’essai inattendu".into());
                }
                wall += elapsed;
                let projected = if settings.transform.exact {
                    settings.cap()
                } else {
                    ((clip.size as f64 / clip.seconds + settings.ancillary_bps(v) as f64 / 8.)
                        * v.seconds
                        * 1.01)
                        .ceil() as u64
                };
                samples.push(json!({"at":at,"device":device,"score":mean,"bytes":projected,"seconds":elapsed*v.seconds/clip.seconds}));
                duration += clip.seconds;
                size += clip.size;
            }
            // Estimate copied streams separately. Samples contain video only.
            let projected =
                (size as f64 / duration + settings.ancillary_bps(v) as f64 / 8.) * v.seconds;
            let segments = samples.len();
            if segments == 0 {
                return Err("Aucun extrait".into());
            }
            Ok(Plan {
                calibration: String::new(),
                features: features.clone(),
                neighbors: 0,
                confidence: 0.,
                raw: 0.,
                bias: 0.,
                samples,
                worst,
                elapsed: wall * v.seconds / duration,
                mode,
                quality: settings.quality,
                score: if floor > 0 {
                    total / segments as f64
                } else {
                    score
                },
                floor,
                trials: vec![],
                estimated: if settings.transform.exact {
                    settings.cap()
                } else {
                    (projected * 1.01).ceil() as u64
                },
                size: v.size,
                limit: o.size_limit(v.size),
                min_gain: o.min_gain,
                segments,
                threshold: o.threshold,
                capped: o.target != 0,
                over_cap: o.target != 0
                    && !o.transform.exact
                    && (projected * 1.01).ceil() as u64 > o.cap(),
            })
        };
        let mut best = match measure(o, 0, None) {
            Ok(p) => p,
            Err(e) => {
                last = e;
                continue;
            }
        };
        if predictive {
            let mut alt = o.clone();
            alt.quality = if (best.score < floor as f64 && o.quality > 16) || o.quality == 36 {
                o.quality.saturating_sub(3).max(16)
            } else {
                (o.quality + 4).min(36)
            };
            let g = o.geometry(v);
            if !o.transform.no_learning {
                best.calibration = format!(
                    "{}:{}:{}x{}:{}:{:?}:{}",
                    best.mode, o.codec, g.w, g.h, v.codec, o.speed, floor
                );
            }
            (best.bias, best.confidence, best.neighbors) =
                predict::calibration(&best.calibration, &features, None).unwrap_or_default();
            if stable_quality(
                best.score + best.bias - floor as f64,
                best.confidence,
                best.neighbors,
            ) {
                best.raw = best.score;
                best.trials = vec![
                    json!({"quality":best.quality,"score":best.score,"estimated":best.estimated}),
                ];
                best.score = (best.raw + best.bias).clamp(0., 100.);
            } else {
                // Compare the same limiting scene at both settings. Scale the lot
                // estimate by that scene's size ratio, not its absolute bitrate.
                let focus = (o.transform.vmaf_mode != "fast").then_some(best.worst);
                let mut second = measure(&alt, 1, focus)?;
                if let Some(at) = focus
                    && let Some(scene) = best.samples.iter().find(|s| s["at"].as_f64() == Some(at))
                {
                    let base = scene["bytes"].as_u64().unwrap_or(1);
                    second.score = projected_score(
                        best.score,
                        scene["score"].as_f64().unwrap_or(best.score),
                        second.score,
                    );
                    second.estimated = (best.estimated as f64
                        * second.samples[0]["bytes"].as_u64().unwrap_or(base) as f64
                        / base.max(1) as f64) as u64;
                }
                best.trials = vec![
                    json!({"quality":best.quality,"score":best.score,"estimated":best.estimated}),
                    json!({"quality":second.quality,"score":second.score,"estimated":second.estimated}),
                ];
                let (q, raw) = predict::estimate(
                    best.quality,
                    best.score,
                    second.quality,
                    second.score,
                    floor as f64 - best.bias,
                );
                let ratio = (q as f64 - best.quality as f64)
                    / (second.quality as f64 - best.quality as f64);
                best.estimated = (best.estimated as f64
                    * (second.estimated as f64 / best.estimated.max(1) as f64)
                        .powf(ratio.clamp(-1., 2.))) as u64;
                best.raw = raw;
                best.score = (raw + best.bias).clamp(0., 100.);
                best.quality = q;
            }
        } else if floor != 0 {
            let mut tried = vec![best.quality];
            let mut trials =
                vec![json!({"quality":best.quality,"score":best.score,"estimated":best.estimated})];
            let mut q = best.quality;
            let mut score = best.score;
            let (mut low, mut high) = (16, 36);
            for pass in 1..4 {
                if score >= floor as f64 {
                    low = q + 1
                } else {
                    high = q - 1
                }
                if low > high {
                    break;
                }
                q = vmaf::adjust(q, score, floor).clamp(low, high);
                if tried.contains(&q) {
                    break;
                }
                tried.push(q);
                let mut alt = o.clone();
                alt.quality = q;
                let next = measure(&alt, pass, None)?;
                score = next.score;
                trials.push(json!({"quality":q,"score":score,"estimated":next.estimated}));
                if (next.good_quality()
                    && (!best.good_quality() || next.estimated < best.estimated))
                    || (!best.good_quality() && next.score > best.score)
                {
                    best = next
                }
            }
            best.trials = trials;
        } else if o.threshold != 0 {
            // Try one adjacent setting and retain the smallest acceptable result.
            let mut alt = o.clone();
            alt.quality = if best.good_quality() {
                (o.quality + 3).min(36)
            } else {
                o.quality.saturating_sub(4).max(16)
            };
            if alt.quality != o.quality {
                let next = measure(&alt, 1, None)?;
                if (next.good_quality()
                    && (!best.good_quality() || next.estimated < best.estimated))
                    || (!best.good_quality() && next.score > best.score)
                {
                    best = next
                }
            }
        }
        unchanged(v)?;
        if stop() {
            return Err("Arrêté".into());
        }
        *v.cache.lock().map_err(err)? = Some(Entry {
            options: key,
            plan: best.clone(),
        });
        return Ok(best);
    }
    Err(last)
}

pub fn estimate(
    v: &Video,
    o: &Options,
    worker: Option<&str>,
    stop: &dyn Fn() -> bool,
    mut progress: impl FnMut(&str, f64),
) -> Result<Value> {
    if o.remux() {
        o.modes_for(v)?;
        unchanged(v)?;
        if stop() {
            return Err("Arrêté".into());
        }
        return Ok(
            json!({"state":"Remux · taille indicative","mode":"copy","estimate":true,"estimated":v.size,"expectedSaving":0,"accepted":true,"remux":true}),
        );
    }
    if o.engine == "dual"
        && matches!(o.transform.gpu_policy.as_str(), "matched" | "predict")
        && v.seconds >= 6.
        && !v.picture.hdr()
        && o.geometry(v).fps > 0.
    {
        o.modes_for(v)?;
        unchanged(v)?;
        progress("NVENC / AMF", 0.);
        let m = routing::matched(v, o, stop)?;
        if let Some(pair) = m.forecasts {
            let (mode, f) = if m.quality.is_some() {
                ("amf", pair.amf)
            } else {
                ("nvenc", pair.nvenc)
            };
            let accepted = f.estimated <= o.size_limit(v.size);
            return Ok(
                json!({"state":if accepted{"Conseillé"}else{"Gain estimé insuffisant"},"reason":if accepted{"accepted"}else{"estimated_gain"},"mode":mode,"quality":f.quality,"metric":"SSIM","score":f.ssim,"segments":if m.predicted{0}else{3},"estimated":f.estimated,"calibration":m,"accepted":accepted,"estimate":true,"minGain":o.min_gain,"expectedSaving":if accepted{v.size as i128-f.estimated as i128}else{0}}),
            );
        }
    }
    let pool = Pool::default();
    let route = if o.engine == "dual"
        && !matches!(o.transform.gpu_policy.as_str(), "" | "fixed" | "smart")
        && o.transform.min_vmaf > 0
        && !v.picture.hdr()
    {
        o.modes_for(v)?;
        unchanged(v)?;
        progress("NVENC / AMF", 0.);
        Some(pool.choose(v, o, stop)?)
    } else {
        None
    };
    let p = plan(
        v,
        o,
        route.as_ref().map(|r| r.mode).or(worker),
        stop,
        |pct| progress("Analyse", pct),
    )?;
    let mut report = p.report(true);
    if let Some(r) = route {
        report["routing"] = r.report.clone();
    }
    Ok(report)
}

fn projected_score(mean: f64, original: f64, trial: f64) -> f64 {
    (mean + (trial - original)).clamp(0., 100.)
}
#[test]
fn focused_trial_applies_only_the_paired_delta() {
    assert_eq!(projected_score(96., 94., 91.), 93.);
    assert_eq!(projected_score(96., 94., 94.), 96.);
    assert_eq!(projected_score(99., 95., 98.), 100.);
}
