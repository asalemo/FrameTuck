//! Compare video-only workloads, including FFmpeg startup.
//! Optional VMAF samples live only inside a private temporary directory.
use super::*;
fn sample_job(v: &Video, o: &Options, mode: &str, hw: bool, stop: &dyn Fn() -> bool) -> Result<()> {
    let g = o.geometry(v);
    let mut c = tool("ffmpeg");
    let decoder = decode_input(&mut c, mode, hw);
    c.args([
        "-nostdin",
        "-v",
        "error",
        "-xerror",
        "-abort_on",
        "empty_output",
        "-protocol_whitelist",
        "file,pipe",
        "-i",
    ])
    .arg(&v.path)
    .args([
        "-map",
        "0:v:0",
        "-frames:v",
        "150",
        "-fps_mode:v",
        "passthrough",
    ]);
    apply_chain(&mut c, mode, hw, &g.filters, v.picture.ten_bit);
    encoder(&mut c, mode, o, None, &v.picture);
    require_surface(&mut c, decoder);
    if o.transform.min_vmaf > 0 && o.transform.vmaf_mode != "fast" {
        let temp = tempfile::tempdir().map_err(err)?;
        let clip = temp.path().join("sample.mkv");
        run(c.arg(&clip), stop, true)?;
        vmaf::measure(v, o, &clip, None, stop)?;
        Ok(())
    } else {
        run(c.args(["-f", "null", "-"]), stop, true).map(|_| ())
    }
}
fn trial(
    v: &Video,
    o: &Options,
    engine: &str,
    jobs: usize,
    stop: &(dyn Fn() -> bool + Sync),
) -> Result<u128> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(jobs);
    let start = Instant::now();
    thread::scope(|scope| {
        let mut handles = vec![];
        for first in 0..jobs {
            let mode = if engine == "dual" {
                if first == 1 { "amf" } else { "nvenc" }
            } else {
                engine
            };
            let cursor = &next;
            handles.push(scope.spawn(move || -> Result<()> {
                let mut i = first;
                let hw = o.transform.hw_decode && can_accelerate(mode, v, &o.geometry(v).filters);
                while i < 4 {
                    sample_job(v, o, mode, hw, stop)?;
                    i = cursor.fetch_add(1, Ordering::Relaxed);
                }
                Ok(())
            }));
        }
        for handle in handles {
            handle.join().map_err(|_| "Test interrompu")??;
        }
        Ok(start.elapsed().as_millis())
    })
}
fn baseline(stop: &dyn Fn() -> bool) -> Option<Value> {
    let path = if cfg!(windows) {
        "C:/Windows/System32/nvidia-smi.exe"
    } else {
        "/usr/bin/nvidia-smi"
    };
    let mut readings = vec![];
    for _ in 0..3 {
        let raw=run(cmd(path).args(["-i","0","--query-gpu=utilization.gpu,utilization.encoder,clocks.sm,clocks.max.sm,power.draw","--format=csv,noheader,nounits"]),stop,true).ok()?;
        let x: Vec<f64> = raw
            .trim()
            .split(',')
            .map(|v| v.trim().parse())
            .collect::<std::result::Result<_, _>>()
            .ok()?;
        if x.len() != 5 || x[3] <= 0. {
            return None;
        }
        readings.push(json!({"gpu":x[0],"encoder":x[1],"mhz":x[2],"watts":x[4],"busy":x[1]>15. || (x[0]>35. && x[2]>x[3]*0.55)}));
        thread::sleep(Duration::from_millis(250));
    }
    Some(json!({"busy":readings.iter().filter(|x|x["busy"]==true).count()>=2,"nvidia":readings}))
}
fn decode_only(v: &Video, stop: &dyn Fn() -> bool) -> Result<u128> {
    let start = Instant::now();
    run(
        tool("ffmpeg")
            .args([
                "-nostdin",
                "-v",
                "error",
                "-xerror",
                "-threads",
                "2",
                "-protocol_whitelist",
                "file,pipe",
                "-i",
            ])
            .arg(&v.path)
            .args([
                "-map",
                "0:v:0",
                "-frames:v",
                "150",
                "-an",
                "-f",
                "null",
                "-",
            ]),
        stop,
        true,
    )?;
    Ok(start.elapsed().as_millis())
}
fn pick_parallel(rows: &mut [Value]) {
    let valid = |r: &Value| r["unstable"] != true && r["baseline"]["busy"] != true;
    let single = rows
        .iter()
        .filter(|r| valid(r) && r["mode"] != "dual")
        .filter_map(|r| {
            Some((
                r["ms"].as_u64()?,
                r["samples"][0].as_u64().unwrap_or(r["ms"].as_u64()?),
            ))
        })
        .min();
    for row in rows.iter_mut().filter(|r| r["mode"] == "dual") {
        if let (Some((_, fastest)), Some(slowest)) = (single, row["samples"][2].as_u64()) {
            row["overlap"] = json!(slowest >= fastest);
        }
    }
    let eligible = |r: &Value| {
        valid(r)
            && (r["mode"] != "dual"
                || (r["overlap"] != true
                    && single
                        .is_some_and(|(s, _)| r["ms"].as_u64().is_some_and(|t| t * 100 <= s * 95))))
    };
    let Some(best) = rows
        .iter()
        .filter(|r| eligible(r))
        .filter_map(|r| r["ms"].as_u64())
        .min()
    else {
        return;
    };
    // Keep at least 95% of peak throughput with as few workers as possible.
    if let Some(row) = rows
        .iter_mut()
        .filter(|r| eligible(r) && r["ms"].as_u64().is_some_and(|t| t * 95 <= best * 100))
        .min_by_key(|r| (r["jobs"].as_u64(), r["ms"].as_u64()))
    {
        row["recommended"] = json!(true);
    }
}
pub fn benchmark_parallel(
    source: &Video,
    o: &Options,
    stop: &(dyn Fn() -> bool + Sync),
    progress: impl Fn(&str, usize, usize),
) -> Result<Vec<Value>> {
    o.modes()?;
    let v = probe(&source.path, stop)?;
    if v.size != source.size || v.modified != source.modified {
        return Err("Source modifiée, réanalyse requise".into());
    }
    if !engines(&o.codec).contains(&"nvenc")
        || o.remux()
        || v.picture.ten_bit
        || v.picture.rotation != 0
        || o.codec == "vp9"
    {
        return Err("Décodage matériel incompatible".into());
    }
    let mut rows = vec![];
    let load = baseline(stop);
    let decode = decode_only(&v, stop).ok();
    let mut available = vec![];
    for engine in ["nvenc", "amf", "dual"] {
        if engine == "dual" && available.len() != 2 {
            continue;
        }
        if engine != "dual"
            && (!engines(&o.codec).contains(&engine) || (engine == "amf" && !cfg!(windows)))
        {
            continue;
        }
        let counts: &[usize] = if engine == "dual" {
            &[2, 3]
        } else {
            &[1, 2, 3, 4]
        };
        for &jobs in counts {
            let mut times = vec![];
            for rep in 1..=3 {
                if stop() {
                    return Err("Arrêté".into());
                }
                progress(engine, jobs, rep);
                let result = trial(&v, o, engine, jobs, stop);
                if stop() {
                    return Err("Arrêté".into());
                }
                match result {
                    Ok(ms) => times.push(ms),
                    Err(e) => {
                        rows.push(json!({"mode":engine,"jobs":jobs,"error":e}));
                        break;
                    }
                }
            }
            if times.len() != 3 {
                break;
            }
            if jobs == 1 {
                available.push(engine)
            }
            times.sort_unstable();
            rows.push(json!({"mode":engine,"jobs":jobs,"ms":times[1],"unstable":times[2]-times[0]>times[1]/4,"baseline":load,"verifyVmaf":o.transform.min_vmaf>0 && o.transform.vmaf_mode!="fast","decodeCpuMs":decode,"samples":times}));
        }
    }
    pick_parallel(&mut rows);
    Ok(rows)
}
#[cfg(test)]
#[test]
fn parallel_prefers_fewer_near_peak_and_ignores_failures() {
    let mut rows = [
        json!({"jobs":1,"error":"failed"}),
        json!({"jobs":2,"ms":106}),
        json!({"jobs":3,"ms":105}),
        json!({"jobs":4,"ms":100}),
    ];
    pick_parallel(&mut rows);
    assert_eq!(rows[2]["recommended"], true);
    assert!(rows[0]["recommended"].is_null());
    assert!(cuda_resize("nvenc", "scale=1920:1080"));
    assert!(!cuda_resize("nvenc", "scale=1920:1080,fps=24"));
    assert!(!cuda_resize("amf", "scale=1920:1080"));
}
pub fn benchmark_decode(
    source: &Video,
    o: &Options,
    stop: &dyn Fn() -> bool,
) -> Result<Vec<Value>> {
    o.modes()?;
    let v = probe(&source.path, stop)?;
    if v.size != source.size || v.modified != source.modified {
        return Err("Source modifiée, réanalyse requise".into());
    }
    let chain = o.geometry(&v).filters;
    if o.remux() || !can_accelerate("nvenc", &v, &chain) {
        return Err("Décodage matériel incompatible".into());
    }

    let mut results = vec![];
    for mode in engines(&o.codec)
        .into_iter()
        .filter(|m| *m == "nvenc" || (*m == "amf" && cfg!(windows)))
    {
        for hw in [false, true] {
            if hw && !can_accelerate(mode, &v, &chain) {
                continue;
            }
            let mut times = vec![];
            for _ in 0..3 {
                if stop() {
                    return Err("Arrêté".into());
                }
                let decoder = if !hw {
                    "CPU"
                } else if cuda_resize(mode, &chain) {
                    "CUDA + scale_cuda"
                } else if mode == "nvenc" {
                    "CUDA"
                } else {
                    "D3D11VA"
                };
                let start = Instant::now();
                let r = sample_job(&v, o, mode, hw, stop);
                if stop() {
                    return Err("Arrêté".into());
                }
                if let Err(e) = r {
                    results.push(json!({"mode":mode,"decoder":decoder,"error":e}));
                    break;
                }
                times.push(start.elapsed().as_millis());
                if times.len() == 3 {
                    times.sort_unstable();
                    results.push(json!({"mode":mode,"decoder":decoder,"hw":hw,"ms":times[1]}));
                }
            }
        }
    }
    if results.is_empty() {
        return Err("Décodage matériel incompatible".into());
    }
    Ok(results)
}

#[test]
fn rejects_busy_and_marginal_dual_results() {
    let mut rows = [
        json!({"mode":"nvenc","jobs":2,"ms":100}),
        json!({"mode":"dual","jobs":2,"ms":97}),
        json!({"mode":"dual","jobs":3,"ms":80,"unstable":true}),
        json!({"mode":"nvenc","jobs":1,"ms":50,"baseline":{"busy":true}}),
    ];
    pick_parallel(&mut rows);
    assert_eq!(rows[0]["recommended"], true);
    rows[0]["recommended"] = Value::Null;
    rows[2]["unstable"] = json!(false);
    pick_parallel(&mut rows);
    assert_eq!(rows[2]["recommended"], true);
}

#[test]
fn overlapping_dual_trials_do_not_displace_a_single_card() {
    let mut rows = [
        json!({"mode":"amf","jobs":2,"ms":2907,"samples":[2608,2907,2994]}),
        json!({"mode":"dual","jobs":3,"ms":2727,"samples":[2708,2727,2876]}),
    ];
    pick_parallel(&mut rows);
    assert_eq!(rows[1]["overlap"], true);
    assert_eq!(rows[0]["recommended"], true);
}
