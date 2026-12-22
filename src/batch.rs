use crate::{media::*, source::Library};
use serde_json::{Value, json};
use std::sync::atomic::Ordering::SeqCst;

// The studio can hold secondary workers between files. The first worker
// always drains the queue, even when a sensor stays above its threshold.
static PRESSURE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn set_pressure(high: bool) {
    PRESSURE.store(high, SeqCst);
}
// Start the heaviest sources together. Keep equal costs in selection order.
fn throttle(lane: usize, busy: bool, load: f64) -> bool {
    let high = if lane >= 2 { 80. } else { 93. };
    lane > 0 && load >= high - if busy { 12. } else { 0. }
}
#[test]
fn pressure_releases_in_stages() {
    assert!(!throttle(0, false, 100.));
    assert!(throttle(2, false, 81.));
    assert!(!throttle(1, false, 81.));
    assert!(throttle(1, true, 87.));
    assert!(!throttle(2, true, 67.));
}
fn heavy_first(ids: &mut [usize], cost: impl Fn(usize) -> f64) {
    ids.sort_by(|&a, &b| cost(b).total_cmp(&cost(a)));
}
#[test]
fn dual_queue_preserves_ids_and_ties() {
    let mut ids = [3, 1, 2, 0];
    heavy_first(&mut ids, |i| [4., 4., 2., 1.][i]);
    assert_eq!(ids, [1, 0, 2, 3]);
}
/// Returns true only for a successful, uninterrupted batch with at least one new copy.
// Two workers share a queue. Learn work per wall second, including analysis
// and retries. Do not compare raw file times across different resolutions.
#[derive(Default)]
struct Throughput {
    samples: [usize; 2],
    pixels: [f64; 2],
    seconds: [f64; 2],
    active: [usize; 2],
}
impl Throughput {
    fn choose(&mut self, preferred: usize) -> usize {
        let mut i = preferred;
        if self.samples.iter().all(|n| *n >= 2) {
            let rate = |k: usize| {
                self.pixels[k] / self.seconds[k].max(0.001) / (1. + self.active[k] as f64 * 0.65)
            };
            if rate(1 - i) > rate(i) * 1.15 {
                i = 1 - i;
            }
        }
        self.active[i] += 1;
        i
    }
    fn finish(&mut self, i: usize, pixels: f64, seconds: f64, ok: bool) {
        self.active[i] -= 1;
        if ok && pixels > 0. && seconds > 0. {
            self.samples[i] += 1;
            self.pixels[i] += pixels;
            self.seconds[i] += seconds;
        }
    }
}
#[test]
fn routes_only_after_valid_measurements() {
    let mut p = Throughput::default();
    let i = p.choose(1);
    p.finish(i, 100., 0., false);
    assert_eq!(p.samples, [0, 0]);
    for _ in 0..2 {
        for j in 0..2 {
            let i = p.choose(j);
            assert_eq!(i, j);
            p.finish(i, 100., if j == 0 { 1. } else { 1.5 }, true);
        }
    }
    assert_eq!(p.choose(1), 0);
    assert_eq!(p.choose(1), 1);
}
/// Power management and UI lifetimes remain the responsibility of the caller.
pub fn run(
    library: &Library,
    ids: &[usize],
    mut o: Options,
    estimate_only: bool,
    stopped: &(dyn Fn() -> bool + Sync),
    paused: &(dyn Fn() -> bool + Sync),
    on_event: impl Fn(Value) + Sync,
) -> Result<bool> {
    o.modes()?;
    let Library { root, videos, .. } = library;
    if ids.is_empty()
        || ids.iter().collect::<std::collections::HashSet<_>>().len() != ids.len()
        || ids.iter().any(|i| *i >= videos.len())
    {
        return Err("Sélection invalide".into());
    }
    if o.transform.replace {
        if estimate_only {
            return Err("Destination incompatible".into());
        }
        replacement::preflight(root, videos, ids, &o)?;
    }
    // Probe failing GPU backends once per multi-file job. A working
    // encoder can still fall back if an individual source is unsupported.
    if o.engine == "auto" && !o.remux() && ids.len() > 1 {
        for mode in o.modes()? {
            if stopped() {
                return Ok(false);
            }
            if mode == "cpu" || hardware(mode, &o.codec, stopped).is_ok() {
                break;
            }
            o.transform.unavailable.push(mode)
        }
    }
    // The Pi video device uses a shared hardware queue. Keep one stream
    // when it is requested explicitly or is the first usable auto backend.
    if o.engine == "v4l2m2m" && ids.len() > 1 {
        hardware("v4l2m2m", "h264", stopped)
            .map_err(|e| format!("V4L2 · test H.264 impossible : {e}"))?;
    }
    if o.modes()?.first() == Some(&"v4l2m2m") {
        o.transform.workers = 1;
    }
    let workers = if o.engine == "dual" {
        for mode in ["nvenc", "amf"] {
            hardware(mode, &o.codec, stopped).map_err(|e| {
                format!(
                    "{} indisponible. Choisissez Automatique. {e}",
                    mode.to_uppercase()
                )
            })?;
        }
        if o.transform.workers == 3 {
            vec![Some("nvenc"), Some("amf"), Some("nvenc")]
        } else {
            vec![Some("nvenc"), Some("amf")]
        }
    } else {
        vec![None; usize::from(o.transform.workers.max(1)).min(ids.len())]
    };
    let mut ordered;
    let ids = if o.engine == "dual" && !estimate_only && ids.len() > 2 {
        ordered = ids.to_vec();
        heavy_first(&mut ordered, |id| {
            let v = &videos[id];
            work(v)
        });
        ordered.as_slice()
    } else {
        ids
    };
    let stats = std::sync::Mutex::new(Throughput::default());
    let pipeline = o.engine == "dual"
        && o.transform.gpu_policy == "pipeline"
        && o.transform.min_vmaf > 0
        && !estimate_only
        && !o.transform.replace
        && o.transform.vmaf_mode != "fast"
        && ids.len() > workers.len();
    let lanes: Vec<_> = (0..workers.len())
        .map(|_| std::sync::Mutex::new(()))
        .collect();
    let verifier = std::sync::Mutex::new(());
    let smart = workers.len() == 2
        && o.engine == "dual"
        && o.transform.gpu_policy == "smart"
        && !estimate_only;
    let pool = Pool::default();
    let dynamic = (workers.len() == 2
        && o.engine == "dual"
        && !matches!(
            o.transform.gpu_policy.as_str(),
            "" | "fixed" | "smart" | "pipeline"
        )
        && o.transform.min_vmaf > 0)
        .then_some(&pool);
    let disk_halt = std::sync::atomic::AtomicBool::new(false);
    let successful = std::sync::atomic::AtomicBool::new(true);
    let copies = std::sync::atomic::AtomicBool::new(false);
    let count = workers.len();
    let consumers = if pipeline { count * 2 } else { count };
    let next = std::sync::atomic::AtomicUsize::new(if pipeline { 0 } else { consumers });
    std::thread::scope(|scope| {
        for first in 0..consumers.min(ids.len()) {
            let worker = workers[first % count];
            let encoder = &lanes[first % count];
            let verifier = &verifier;
            let (options, queue, cursor, channel) = (&o, ids, &next, &on_event);
            let disk_halt = &disk_halt;
            let stats = &stats;
            let (successful, copies) = (&successful, &copies);
            scope.spawn(move || {
                #[cfg(windows)]
                QUIET.set(options.transform.quiet);
                analysis::begin();
                let mut index = first;
                let adaptive=first>0 && options.engine=="dual" && !estimate_only && !pipeline;
                let mut ticks=if adaptive {crate::system::cpu_ticks()}else{None};
                let mut held=false;
                while index < queue.len() && !disk_halt.load(SeqCst) {
                    while paused() && !stopped() {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                    if stopped() {
                        break;
                    }
                    let mut lane=if pipeline{
                      match stages::Lane::new(encoder,verifier,stopped){
                       Ok(slot)=>Some(slot),
                       Err(_)=>{successful.store(false,SeqCst);break;}
                      }
                    }else{None};
                    if paused() {continue;}
                    // Claim the next source only when an encoder is free.
                    if pipeline {index=cursor.fetch_add(1,SeqCst);}
                    let Some(&id)=queue.get(index) else{break;};
                    let start=std::time::Instant::now();
                    let chosen=smart.then(||stats.lock().unwrap().choose(first));
                    let worker=chosen.map(|i| ["nvenc","amf"][i]).or(worker);
                    let notify = |mode: &str, pct: f64| {
                        channel(json!({"id":id,"mode":mode,"pct":pct}));
                    };
                    let mut result = loop {
                        let attempt = if estimate_only {
                            estimate(&videos[id], options, worker, stopped, notify)
                        } else {
                            convert_live(
                                root,
                                &videos[id],
                                options,
                                (worker, dynamic),
                                lane.as_mut(),
                                stopped,
                                |mode, pct, speed| {
                                    channel(json!({"id":id,"mode":mode,"pct":pct,"speed":speed}))
                                },
                            )
                        };
                        if !estimate_only && !stopped() && attempt.as_ref().is_err_and(|e|disk_full(e)){
                          channel(json!({"id":id,"diskFull":true}));
                          if paused(){
                            while paused() && !stopped(){std::thread::sleep(std::time::Duration::from_millis(150));}
                            if !stopped(){continue;}
                          }else{disk_halt.store(true,SeqCst);}
                        }
                        break attempt.unwrap_or_else(
                            |e| json!({"state":if stopped(){"Arrêté"}else{"Erreur"},"error":e}),
                        );
                    };
                    drop(lane);
                    result["stageSeconds"]=stages::take();
                    result["pipeline"]=json!(pipeline);
                    if result["state"] == "Erreur" || result["state"] == "Arrêté" {
                        successful.store(false, SeqCst);
                    }
                    if result["state"] == "Terminé" {
                        copies.store(true, SeqCst);
                    }
                    if options.transform.min_vmaf > 0 {
                        result["analysisRuntime"] = analysis::counts();
                    }
                    let elapsed=start.elapsed().as_secs_f64();
                    result["wallSeconds"]=json!(elapsed);
                    if let Some(i)=chosen{
                      let v=&videos[id];
                      let mut s=stats.lock().unwrap();
                      s.finish(i,work(v),elapsed,result["state"]=="Terminé");
                      result["routing"]=json!({"policy":"smart","selected":worker,"trials":[],"samples":s.samples,"active":s.active,"seconds":s.seconds,"pixels":s.pixels});
                    }
                    channel(json!({"id":id,"result":result}));
                    while first>0 && cursor.load(SeqCst)<queue.len() && !stopped() && !disk_halt.load(SeqCst){
                        if let Some((i,t))=ticks {
                            ticks=crate::system::cpu_ticks();
                            held=ticks.is_some_and(|(idle,total)|total>t && throttle(first,held,100.*(1.-idle.saturating_sub(i) as f64/(total-t) as f64)));
                        }
                        if !held && !PRESSURE.load(SeqCst){break;}
                        std::thread::sleep(std::time::Duration::from_millis(350));
                    }
                    index = if pipeline{cursor.load(SeqCst)}else{cursor.fetch_add(1, SeqCst)};
                }
            });
        }
    });

    if disk_halt.load(SeqCst) {
        return Err("Espace disque insuffisant".into());
    }
    Ok(!estimate_only && !stopped() && successful.load(SeqCst) && copies.load(SeqCst))
}
