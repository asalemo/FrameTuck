mod args;
use args::Args;
use frametuck_core::{
    batch,
    media::{self, Result, err},
    source::{self, Library},
    watch::Watch,
};
use serde_json::{Value, json};
use std::{
    io::{self, Write},
    process::ExitCode,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

static STOP: AtomicBool = AtomicBool::new(false);
fn stopped() -> bool {
    STOP.load(Relaxed)
}

fn write_line(line: &str) -> Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "{line}")
        .and_then(|_| out.flush())
        .map_err(err)
}
fn emit(report: &Value, machine: bool) -> Result<()> {
    if machine {
        return write_line(&report.to_string());
    }
    if let Some(message) = report["error"].as_str() {
        eprintln!("FrameTuck · {message}");
        return Ok(());
    }
    if report["status"] == "ready" {
        return write_line("Surveillance active. Ctrl+C pour arrêter.");
    }
    if report["command"] == "check" {
        if report["hardware"].is_object() {
            write_line(&report["hardware"].to_string())?;
        }
        return write_line(&format!(
            "FrameTuck {} · FFmpeg {} · FFprobe {} · SSIM {} · VMAF {}",
            env!("CARGO_PKG_VERSION"),
            report["runtime"]["ffmpeg"].as_str().unwrap_or("?"),
            report["runtime"]["ffprobe"].as_str().unwrap_or("?"),
            report["ssim"],
            report["vmaf"]
        ));
    }
    if let Some(path) = report["restored"].as_str() {
        return write_line(&format!("Original restauré · {path}"));
    }
    if let Some(files) = report["files"].as_array() {
        for file in files {
            let result = &file["result"];
            let state = result["error"]
                .as_str()
                .or(result["state"].as_str())
                .unwrap_or("—");
            let mut line = format!("{} · {state}", file["name"].as_str().unwrap_or("?"));
            if let Some(bytes) = result["saved"].as_i64() {
                line.push_str(&format!(" · gain {:.2} Mo", bytes as f64 / 1e6))
            }
            if let Some(score) = result["vmaf"].as_f64() {
                let device = result["checks"]
                    .as_array()
                    .and_then(|a| a.iter().find(|c| c["quality"] == result["quality"]))
                    .and_then(|c| c["device"].as_str())
                    .unwrap_or("");
                line.push_str(&format!(" · VMAF {score:.2} {device}"))
            } else if result["analysis"]["metric"] == "VMAF"
                && let Some(s) = result["analysis"]["score"].as_f64()
            {
                line.push_str(&format!(" · VMAF ≈ {s:.2}"))
            }
            if let Some(path) = result["output"].as_str() {
                line.push_str(&format!(" · {path}"))
            }
            if let Some(bytes) = result["estimated"].as_u64() {
                line.push_str(&format!(" · {:.2} Mo", bytes as f64 / 1e6));
                if let Some(score) = result["score"].as_f64() {
                    line.push_str(&format!(
                        " · {} {score:.4}",
                        result["metric"].as_str().unwrap_or("SSIM")
                    ))
                }
            }
            if let Some(backup) = result["replacement"]["backup"].as_str() {
                line.push_str(&format!(" · Sauvegarde {backup}"))
            }
            write_line(&line)?;
        }
        let estimated = report["command"] == "estimate";
        let label = if estimated {
            "Gain estimé"
        } else {
            "Gain sur les vidéos"
        };
        write_line(&format!(
            "{} conversions · {} estimations · {} ignorés · {} erreurs · {label} {:.2} Mo",
            report["converted"],
            report["estimated"],
            report["skipped"],
            report["failed"],
            report["savingBytes"].as_f64().unwrap_or_default() / 1e6
        ))?;
    }
    Ok(())
}

fn process(a: &Args, library: &Library, events: Vec<Value>, machine: bool) -> Result<u8> {
    let estimate = a.command == "estimate";
    let mut ids = Vec::new();
    let mut rows = Vec::with_capacity(events.len());
    let mut positions = vec![0; library.videos.len()];
    for event in events {
        let mut row = json!({"name":event["name"],"source":event["source"],"size":event["size"],"bitDepth":event["bitDepth"],"hdr":event["hdr"],"transfer":event["transfer"],"rotation":event["rotation"],"w":event["w"],"h":event["h"]});
        if !event["error"].is_null() {
            row["status"] = json!("error");
            row["result"] = json!({"error":event["error"]});
        } else if a.smart && event["recommended"] != true && event["explicit"] != true {
            row["status"] = json!("skipped");
            row["result"] =
                json!({"state":"Hors sélection automatique","reason":"not_recommended"});
        } else {
            let id = event["id"].as_u64().ok_or("Index manquant")? as usize;
            *positions.get_mut(id).ok_or("Index invalide")? = rows.len();
            ids.push(id);
            row["status"] = json!("stopped");
            row["result"] = json!({"state":"Arrêté"});
        }
        rows.push(row);
    }
    if a.options.transform.replace && rows.iter().any(|r| r["status"] == "error") {
        return Err("Analyse incomplète. Aucun original remplacé.".into());
    }
    let rows = Mutex::new(rows);
    if !ids.is_empty() && !stopped() {
        let cooling = AtomicBool::new(false);
        batch::run(
            library,
            &ids,
            a.options.clone(),
            estimate,
            &stopped,
            &|| {
                if !a.eco {
                    return false;
                }
                let hold = frametuck_core::system::soc_temperature()
                    .is_some_and(|c| thermal_hold(c, cooling.load(Relaxed)));
                if cooling.swap(hold, Relaxed) != hold && !machine {
                    eprintln!("Pause thermique · {hold}");
                }
                hold
            },
            |event| {
                let id = event["id"].as_u64().unwrap() as usize;
                let result = &event["result"];
                if result.is_null() {
                    if !machine && event["pct"].as_f64() == Some(0.0) {
                        eprintln!(
                            "{} · {}",
                            event["mode"].as_str().unwrap_or("…"),
                            library.videos[id].path.display()
                        )
                    }
                    return;
                }
                let status = match result["state"].as_str() {
                    Some("Terminé") => "converted",
                    Some("Arrêté") => "stopped",
                    Some("Erreur") => "error",
                    _ if estimate => "estimated",
                    _ => "skipped",
                };
                let mut rows = rows.lock().unwrap();
                let row = &mut rows[positions[id]];
                row["status"] = json!(status);
                row["result"] = result.clone();
            },
        )?;
    }
    let rows = rows.into_inner().map_err(err)?;
    let count = |status: &str| rows.iter().filter(|r| r["status"] == status).count();
    let failed = count("error");
    let (code, status) = if stopped() || count("stopped") > 0 {
        (130, "stopped")
    } else if failed > 0 {
        (1, "error")
    } else {
        (0, "ok")
    };
    let saving: i128 = rows
        .iter()
        .filter_map(|row| row["result"][if estimate { "expectedSaving" } else { "saved" }].as_i64())
        .map(i128::from)
        .sum();
    emit(
        &json!({"command":a.command,"status":status,"exitCode":code,"converted":count("converted"),
        "estimated":count("estimated"),"skipped":count("skipped"),"failed":failed,"stopped":count("stopped"),
        "savingBytes":saving,"files":rows,"eco":a.eco,"socC":frametuck_core::system::soc_temperature(),"metric":if a.options.transform.min_vmaf>0{"vmaf"}else if a.options.threshold>0{"ssim"}else{"manual"}}),
        machine,
    )?;
    Ok(code)
}

fn watch(a: &Args, machine: bool) -> Result<u8> {
    let root = &a.paths[0];
    media::validate_root(root)?;
    let mut watcher = Watch::begin(root, a.recursive, stopped)?;
    emit(
        &json!({"command":"watch","status":"ready","directory":root}),
        machine,
    )?;
    while !stopped() {
        // Only retain probe data and encoded samples for the current batch.
        let mut library = Library {
            root: root.clone(),
            videos: Vec::new(),
            watchable: true,
            recursive: a.recursive,
        };
        let files = watcher.poll(root, &mut library.videos, Instant::now(), &stopped)?;
        if !files.is_empty() {
            let code = process(a, &library, files, machine)?;
            if a.once || code == 130 {
                return Ok(code);
            }
        }
        for _ in 0..10 {
            if stopped() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100))
        }
    }
    Err("Arrêté".into())
}

fn thermal_hold(c: f64, held: bool) -> bool {
    c >= if held { 70. } else { 78. }
}
#[test]
fn cooling_hysteresis() {
    assert!(thermal_hold(78., false));
    assert!(thermal_hold(74., true));
    assert!(!thermal_hold(74., false));
    assert!(!thermal_hold(69., true));
}
fn execute(a: &mut Args, machine: bool) -> Result<u8> {
    if a.command == "restore" {
        let receipt = media::replacement::recover(&a.paths[0], &stopped)?;
        let retained = receipt.restore(&stopped)?;
        emit(
            &json!({"command":"restore","status":"ok","exitCode":0,"restored":receipt.source,"retained":retained}),
            machine,
        )?;
        return Ok(0);
    }
    let runtime = match media::select_tools(a.tools.clone()) {
        Ok(value) => value,
        Err(message) => return failure(machine, 3, &message),
    };
    if a.command == "check" {
        let (ssim, vmaf) = media::filters_available();
        let mut hw = Value::Null;
        if a.probe {
            for mode in media::engines("h264").into_iter().filter(|m| *m != "cpu") {
                if stopped() {
                    return Err("Arrêté".into());
                }
                hw[mode] = match media::hardware(mode, "h264", &stopped) {
                    Ok(ms) => json!({"available":true,"ms":ms}),
                    Err(_) => json!({"available":false}),
                }
            }
        }
        emit(
            &json!({"command":"check","status":"ok","exitCode":0,"version":env!("CARGO_PKG_VERSION"),
            "hardware":hw,"socC":frametuck_core::system::soc_temperature(),"portable":frametuck_core::profiles::portable_dir().is_some(),"runtime":runtime,"ssim":ssim,"vmaf":vmaf,"cudaMetricInstalled":media::cuda_metric_installed()}),
            machine,
        )?;
        return Ok(0);
    }
    if a.auto_metric {
        let (ssim, vmaf) = media::filters_available();
        if vmaf {
            a.options.transform.min_vmaf = 92;
        } else if ssim {
            a.options.threshold = 96;
        } else {
            return Err("SSIM / VMAF indisponibles".into());
        }
        a.options.modes()?;
    }
    if a.paths
        .iter()
        .any(|path| path.is_symlink() || !(path.is_file() || path.is_dir()))
    {
        return Err("Source introuvable ou lien symbolique".into());
    }
    if let Some(path) = a.options.transform.output.as_deref() {
        if matches!(a.command.as_str(), "compress" | "watch") && !path.exists() {
            for dir in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
                if dir.is_symlink() {
                    return Err("Destination redirigée".into());
                }
                if !dir.exists() {
                    std::fs::create_dir(dir).map_err(|e| e.to_string())?;
                }
            }
        }
        media::output_dir(path, Some(path))?;
    }
    if a.command == "watch" {
        return watch(a, machine);
    }
    let started = Instant::now();
    let mut events = vec![];
    let (library, _) = source::load(a.paths.clone(), false, a.recursive, &stopped, |event| {
        events.push(event)
    })?;
    if a.command == "benchmark" {
        let video = library.videos.first().ok_or("Aucune vidéo")?;
        let results = media::benchmark_parallel(video, &a.options, &stopped, |mode, jobs, rep| {
            if !machine {
                eprintln!("{mode} × {jobs} · {rep}/3")
            }
        })?;
        let best = results.iter().find(|r| r["recommended"] == true);
        let code = if best.is_some() { 0 } else { 1 };
        if machine {
            write_line(&json!({"command":"benchmark","exitCode":code,"recommended":best,"results":results,"hwDecode":a.options.transform.hw_decode}).to_string())?;
        } else {
            for row in &results {
                write_line(&row.to_string())?;
            }
            if let Some(r) = best {
                write_line(&format!(
                    "--gpu {} --jobs {}{}",
                    r["mode"].as_str().unwrap_or_default(),
                    r["jobs"],
                    if a.options.transform.hw_decode {
                        " --hw-decode"
                    } else {
                        ""
                    }
                ))?;
            }
        }
        return Ok(code);
    }
    if a.command == "scan" {
        let failed = events.len() - library.videos.len();
        let hits = library.videos.iter().filter(|v| v.cached).count();
        let code = if stopped() { 130 } else { u8::from(failed > 0) };
        let elapsed = started.elapsed().as_millis();
        if machine {
            write_line(&json!({"command":"scan","exitCode":code,"status":match code{0=>"ok",130=>"stopped",_=>"error"},"files":events,"failed":failed,"cached":hits,"elapsedMs":elapsed}).to_string())?
        } else {
            for e in &events {
                write_line(&format!(
                    "{} · {}",
                    e["name"],
                    e["error"].as_str().or(e["codec"].as_str()).unwrap_or("?")
                ))?
            }
            write_line(&format!(
                "{} vidéos · {hits} en cache · {failed} erreurs · {elapsed} ms",
                library.videos.len()
            ))?
        }
        return Ok(code);
    }
    process(a, &library, events, machine)
}

fn failure(machine: bool, code: u8, message: &str) -> Result<u8> {
    let status = if code == 130 { "stopped" } else { "error" };
    emit(
        &json!({"status":status,"exitCode":code,"error":message}),
        machine,
    )?;
    Ok(code)
}
fn run() -> Result<u8> {
    let args: Vec<_> = std::env::args_os()
        .skip(1)
        .map(|s| s.into_string())
        .collect();
    let machine = args
        .iter()
        .take_while(|s| s.as_deref() != Ok("--"))
        .any(|s| s.as_deref() == Ok("--json"));
    let Ok(input) = args.into_iter().collect::<std::result::Result<Vec<_>, _>>() else {
        return failure(machine, 2, "Arguments Unicode requis");
    };
    let has = |key: &str| input.iter().take_while(|s| *s != "--").any(|s| s == key);
    if input.is_empty() || has("--help") || has("-h") {
        write_line(args::HELP)?;
        return Ok(0);
    }
    if has("--version") || has("-V") {
        write_line(concat!("frametuck ", env!("CARGO_PKG_VERSION")))?;
        return Ok(0);
    }
    let mut a = match args::parse(&input) {
        Ok(a) => a,
        Err(message) => return failure(machine, 2, &message),
    };
    if let Err(e) = ctrlc::set_handler(|| STOP.store(true, Relaxed)) {
        return failure(machine, 1, &err(e));
    }
    match execute(&mut a, machine) {
        Ok(code) => Ok(code),
        Err(message) => failure(machine, if stopped() { 130 } else { 1 }, &message),
    }
}
fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
