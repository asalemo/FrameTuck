use frametuck_core::media::{Options, Result, err};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub const HELP: &str = r#"FrameTuck — Local video compression with FFmpeg and FFprobe

  frametuck check [--json] [--ffmpeg-dir DIR]
  frametuck benchmark FILE [--codec hevc] [--hw-decode] [--min-vmaf 92] [--json]
  frametuck scan FILE_OR_DIR... [--recursive] [--json]
  frametuck estimate FILE_OR_DIR... [OPTIONS]
  frametuck compress FILE_OR_DIR... [OPTIONS]
  frametuck watch DIR [--once] [OPTIONS]
  frametuck restore BACKUP_DIR [--json]

  --recursive             Include subdirectories. Output folders are excluded
  --profile NAME_OR_FILE  balanced (default), archive, compact, share, mobile,
                          discord, av1, webm, vp9, mov, remux, convert or a preset file
  --profiles-dir DIR      Find a named .ftprofile in this folder (overrides
                          FRAMETUCK_PROFILES and the desktop folder)
  --smart                 Recommended folder entries only, adaptive SSIM ≥ 0.95
                          by default. Explicit files bypass the selection filter
  --min-vmaf 92           Adaptive SDR VMAF target (80–99), balanced by default
  --gpu-policy POLICY     dual: predict or matched (constant Q), smart, pipeline, balanced, performance, storage or fixed
  --vmaf-mode MODE        balanced, fast (estimate only unless replacing), archive, full (every frame)
  --vmaf-device DEVICE    auto, cuda or cpu
  --no-learning           Disable local VMAF calibration
  --min-ssim 0.96         Lowest sampled mean SSIM, 0.90–0.99 in steps of 0.01
  --min-gain N            Require N percent smaller (0–90, -1 permits growth)
  --target-size 20MB      Size ceiling, MB or MiB. Defaults to convert (H.264 MP4)
                          Incompatible with adaptive SSIM
  --gpu NAME              auto, cpu, nvenc, amf, dual, qsv, vaapi, v4l2m2m or videotoolbox
  --eco                   One job, two threads, fast preset, thermal guard
  --auto-metric           VMAF 92 when available, otherwise SSIM 0.96
  --probe                 With check, try a short real H.264 encode per GPU
  --codec NAME            hevc, h264, av1, vp9 or copy (remux)
  --format NAME           mkv, mp4, webm or mov
  --remux                 Copy all streams without re-encoding (default MKV)
  --audio NAME            copy, aac128, aac192, opus128 or opus192
  --hw-decode             Enable compatible hardware decoding (default with built-in conversion presets)
  --cpu-decode            Decode and verify on CPU
  --cpu-verify            Verify replacements on CPU
  --ffmpeg-options TEXT   Numeric -g, -bf, -refs only, e.g. "-g 120 -bf 2"
  --quality N             16–36, lower favors quality
  --speed NAME            fast, standard or thorough
  --limit N               0, 480, 720, 1080, 1440 or 2160
  --jobs N                1–4 simultaneous videos (dual: 2 or 3 (2 NVENC + 1 AMF))
  --threads N             0–64 CPU threads per encoder, 0 for automatic
  --output DIR            Create destination base for _FrameTuck copies
  --replace-originals     Compress only. Verify and keep backups, no --output
  --backup-dir DIR        Existing backup folder with --replace-originals
  --no-backup             Irreversible. Requires --replace-originals
  --once                  Watch until the first stable batch, then exit
  --ffmpeg-dir DIR        Directory containing both FFmpeg and FFprobe
  --json                  One report on stdout, JSON lines in watch mode
  --help, --version

By default, keep originals and skip existing copies. Watch processes new files
after 25 seconds of stability. Ctrl+C requests a clean stop. Exit codes
0 success or skipped, 1 processing error, 2 usage, 3 missing tools, 130 stopped."#;

pub struct Args {
    pub command: String,
    pub paths: Vec<PathBuf>,
    pub tools: Option<PathBuf>,
    pub recursive: bool,
    pub smart: bool,
    pub probe: bool,
    pub auto_metric: bool,
    pub eco: bool,
    pub once: bool,
    pub options: Options,
}
fn absolute(path: &str) -> Result<PathBuf> {
    if path.is_empty() {
        return Err("Chemin vide".into());
    }
    std::path::absolute(path).map_err(err)
}

fn profile(name: &str, directory: Option<&Path>) -> Result<Options> {
    let catalog = frametuck_core::profiles::presets()?;
    if let Some(preset) = catalog["builtIns"].get(name) {
        let mut settings = catalog["defaults"].clone();
        for (key, value) in preset.as_object().ok_or("Profil invalide")? {
            if let Some(object) = value.as_object() {
                for (field, v) in object {
                    settings[key][field] = v.clone()
                }
            } else {
                settings[key] = value.clone()
            }
        }
        serde_json::from_value::<Options>(settings).map_err(err)
    } else {
        frametuck_core::profiles::resolve(name, directory)
    }
}

fn percent(raw: &str) -> Result<u32> {
    let fraction = raw.strip_prefix("0.").unwrap_or("");
    if !(1..=2).contains(&fraction.len()) || !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return Err("--min-ssim 0.90 … 0.99".into());
    }
    let n = fraction.parse::<u32>().map_err(err)? * if fraction.len() == 1 { 10 } else { 1 };
    if !(90..=99).contains(&n) {
        return Err("--min-ssim 0.90 … 0.99".into());
    }
    Ok(n)
}

fn size(raw: &str) -> Result<(u32, bool)> {
    let raw = raw.to_ascii_lowercase();
    let (n, decimal) = if let Some(n) = raw.strip_suffix("mib") {
        (n, false)
    } else if let Some(n) = raw.strip_suffix("mb") {
        (n, true)
    } else {
        return Err("--target-size 20MB / 20MiB".into());
    };
    let n = n.parse::<u32>().map_err(err)?;
    if !(1..=1_000_000).contains(&n) {
        return Err("Taille invalide".into());
    }
    Ok((n, decimal))
}

pub fn parse(input: &[String]) -> Result<Args> {
    let mut args = input.iter().map(String::as_str);
    let command = match args.next() {
        Some("--check") => "check",
        Some(
            s @ ("benchmark" | "scan" | "estimate" | "compress" | "watch" | "check" | "restore"),
        ) => s,
        _ => return Err("Commande inconnue. Voir frametuck --help".into()),
    };
    let mut paths = Vec::new();
    let mut flags = BTreeMap::new();
    while let Some(arg) = args.next() {
        if arg == "--" {
            for path in args {
                paths.push(absolute(path)?)
            }
            break;
        }
        if !arg.starts_with('-') {
            paths.push(absolute(arg)?);
            continue;
        }
        let value = match arg {
            "--json"
            | "--eco"
            | "--auto-metric"
            | "--probe"
            | "--hw-decode"
            | "--cpu-decode"
            | "--cpu-verify"
            | "--remux"
            | "--smart"
            | "--no-learning"
            | "--recursive"
            | "--no-backup"
            | "--replace-originals"
            | "--once" => "",
            "--ffmpeg-options" | "--audio" | "--profiles-dir" | "--profile" | "--gpu"
            | "--gpu-policy" | "--vmaf-mode" | "--vmaf-device" | "--min-vmaf" | "--min-ssim"
            | "--min-gain" | "--target-size" | "--codec" | "--format" | "--quality" | "--speed"
            | "--limit" | "--jobs" | "--threads" | "--output" | "--backup-dir" | "--ffmpeg-dir" => {
                args.next()
                    .filter(|v| !v.is_empty() && !v.starts_with("--"))
                    .ok_or_else(|| format!("Valeur manquante · {arg}"))?
            }
            _ => return Err(format!("Option inconnue · {arg}")),
        };
        if flags.insert(arg, value).is_some() {
            return Err(format!("Option en double · {arg}"));
        }
    }
    flags.remove("--json");
    let probe = flags.remove("--probe").is_some();
    if probe && command != "check" {
        return Err("--probe nécessite check".into());
    }
    let tools = flags.remove("--ffmpeg-dir").map(absolute).transpose()?;
    match command {
        "benchmark"
            if paths.len() != 1
                || !paths[0].is_file()
                || flags.keys().any(|k| {
                    !matches!(
                        *k,
                        "--codec"
                            | "--hw-decode"
                            | "--cpu-decode"
                            | "--cpu-verify"
                            | "--quality"
                            | "--limit"
                            | "--speed"
                            | "--min-vmaf"
                            | "--vmaf-device"
                            | "--vmaf-mode"
                            | "--threads"
                    )
                }) =>
        {
            return Err("frametuck benchmark FILE [--codec NAME] [--hw-decode] [--quality N] [--limit N] [--speed NAME] [--threads N] [--min-vmaf N] [--vmaf-mode MODE] [--vmaf-device DEVICE] [--json]".into());
        }
        "scan" if paths.is_empty() || flags.keys().any(|k| *k != "--recursive") => {
            return Err("frametuck scan FILE_OR_DIR... [--recursive] [--json]".into());
        }
        "check" if !paths.is_empty() || !flags.is_empty() => {
            return Err("frametuck check [--json] [--ffmpeg-dir DIR]".into());
        }
        "restore" if paths.len() != 1 || !flags.is_empty() || tools.is_some() => {
            return Err("frametuck restore BACKUP_DIR [--json]".into());
        }
        "watch" if paths.len() != 1 || !paths[0].is_dir() => {
            return Err("Un seul dossier à surveiller".into());
        }
        "compress" | "estimate" if paths.is_empty() => {
            return Err("Fichier ou dossier requis".into());
        }
        _ => {}
    }
    let has = |key| flags.contains_key(key);
    let smart = has("--smart");
    let once = has("--once");
    let replace = has("--replace-originals");
    if (replace && (command != "compress" || has("--output")))
        || (once && command != "watch")
        || (command == "estimate" && has("--output"))
    {
        return Err("Options incompatibles avec la commande".into());
    }
    if has("--remux") && (has("--profile") || has("--codec")) {
        return Err("--remux / --profile / --codec".into());
    }
    let default = if has("--remux") || flags.get("--codec") == Some(&"copy") {
        "remux"
    } else if flags.get("--format") == Some(&"webm") {
        "webm"
    } else if flags.get("--format") == Some(&"mov") {
        "mov"
    } else if has("--target-size") {
        "convert"
    } else {
        "balanced"
    };
    let dir = flags
        .get("--profiles-dir")
        .map(|s| absolute(s))
        .transpose()?;
    if dir.is_some() && (!has("--profile") || dir.as_ref().is_some_and(|p| !p.is_dir())) {
        return Err("--profiles-dir / --profile".into());
    }
    let mut o = profile(
        flags.get("--profile").copied().unwrap_or(default),
        dir.as_deref(),
    )?;
    if has("--hw-decode") {
        o.transform.hw_decode = true;
    }
    if has("--no-learning") {
        o.transform.no_learning = true;
    }
    if smart && o.threshold == 0 && !has("--min-vmaf") && o.transform.min_vmaf == 0 {
        o.threshold = 95
    }
    for (&flag, &value) in &flags {
        let bad = || format!("Valeur invalide · {flag} {value}");
        match flag {
            "--ffmpeg-options" => o.transform.extra = value.into(),
            "--audio" => o.tracks.set_sound(value),
            "--gpu" => o.engine = value.into(),
            "--gpu-policy" => o.transform.gpu_policy = value.into(),
            "--vmaf-mode" => o.transform.vmaf_mode = value.into(),
            "--vmaf-device" => o.transform.vmaf_device = value.into(),
            "--codec" => o.codec = value.into(),
            "--format" => o.format = value.into(),
            "--speed" => o.speed = serde_json::from_value(Value::from(value)).map_err(|_| bad())?,
            "--quality" => o.quality = value.parse().map_err(|_| bad())?,
            "--limit" => o.limit = value.parse().map_err(|_| bad())?,
            "--threads" => o.transform.threads = value.parse().map_err(|_| bad())?,
            "--jobs" => {
                o.transform.workers = value
                    .parse()
                    .ok()
                    .filter(|n| (1..=4).contains(n))
                    .ok_or_else(bad)?
            }
            "--min-gain" => o.min_gain = value.parse().map_err(|_| bad())?,
            "--min-vmaf" => {
                o.transform.min_vmaf = value
                    .parse::<u32>()
                    .ok()
                    .filter(|v| (80..=99).contains(v))
                    .ok_or_else(bad)?
            }
            "--min-ssim" => o.threshold = percent(value)?,
            "--target-size" => (o.target, o.transform.decimal) = size(value)?,
            "--output" => o.transform.output = Some(absolute(value)?),
            _ => {}
        }
    }
    if o.remux()
        && [
            "--quality",
            "--speed",
            "--gpu",
            "--threads",
            "--ffmpeg-options",
            "--smart",
            "--target-size",
            "--min-ssim",
        ]
        .iter()
        .any(|k| has(k))
    {
        return Err("Remux incompatible avec ces réglages".into());
    }
    if o.target > 0 && (o.threshold > 0 || has("--quality")) {
        return Err("Le plafond de taille exclut SSIM et --quality".into());
    }
    if o.engine == "dual" && has("--jobs") && !matches!(o.transform.workers, 2 | 3) {
        return Err("--gpu dual nécessite deux ou trois tâches".into());
    }
    let eco = has("--eco");
    if eco {
        if o.engine == "dual" || has("--threads") || has("--jobs") || has("--speed") || o.remux() {
            return Err("--eco utilise une tâche, deux threads et le mode rapide".into());
        }
        o.transform.workers = 1;
        o.transform.threads = 2;
        o.transform.quiet = true;
        o.speed = frametuck_core::media::Speed::Fast;
    }
    let auto_metric = has("--auto-metric");
    if auto_metric
        && (o.remux()
            || o.target > 0
            || has("--min-vmaf")
            || has("--min-ssim")
            || has("--smart")
            || o.threshold != 0
            || o.transform.min_vmaf != 0)
    {
        return Err("Choisir une seule métrique sans taille cible".into());
    }
    o.transform.replace = replace;
    o.transform.permanent = has("--no-backup");
    o.transform.backup_dir = flags.get("--backup-dir").map(|v| absolute(v)).transpose()?;
    if has("--cpu-decode") && has("--hw-decode") {
        return Err("--cpu-decode / --hw-decode".into());
    }
    if (!has("--profile")
        || frametuck_core::profiles::presets()?["builtIns"]
            .get(flags["--profile"])
            .is_some())
        && !has("--remux")
        && !matches!(o.codec.as_str(), "copy" | "vp9")
        && !eco
        && matches!(o.engine.as_str(), "auto" | "nvenc" | "dual" | "amf")
        && matches!(command, "compress" | "watch" | "estimate")
    {
        o.transform.hw_decode = true;
    }
    if has("--cpu-decode") {
        o.transform.hw_decode = false;
    }
    o.transform.cpu_verify = has("--cpu-verify");
    o.modes()?;
    Ok(Args {
        command: command.into(),
        probe,
        auto_metric,
        eco,
        paths,
        tools,
        recursive: has("--recursive"),
        smart,
        once,
        options: o,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn eco_and_metric_are_explicit() {
        let parse_job = |extra: &str| {
            parse(
                &format!("compress . --eco --auto-metric {extra}")
                    .split_whitespace()
                    .map(str::to_string)
                    .collect::<Vec<_>>(),
            )
        };
        let job = parse_job("").unwrap();
        assert_eq!(
            (job.options.transform.workers, job.options.transform.threads),
            (1, 2)
        );
        assert!(job.auto_metric && job.eco);
        for bad in [
            "--jobs 2",
            "--min-ssim 0.96",
            "--min-vmaf 92",
            "--probe",
            "--gpu dual",
        ] {
            assert!(parse_job(bad).is_err());
        }
    }
    #[test]
    fn hardware_defaults_are_overridable() {
        let job = |opts: &str| {
            parse(
                &format!("compress . {opts}")
                    .split_whitespace()
                    .map(String::from)
                    .collect::<Vec<_>>(),
            )
        };
        assert!(
            job("--gpu auto --profile balanced")
                .unwrap()
                .options
                .transform
                .hw_decode
        );
        assert!(!job("--cpu-decode").unwrap().options.transform.hw_decode);
        assert!(!job("--codec copy").unwrap().options.transform.hw_decode);
        assert!(job("--cpu-verify").unwrap().options.transform.cpu_verify);
        assert!(job("--cpu-decode --hw-decode").is_err());
        if cfg!(target_os = "macos") {
            assert!(job("--gpu videotoolbox --profile balanced").is_ok());
            assert!(job("--gpu nvenc --profile balanced").is_err());
            assert!(job("--gpu dual --gpu-policy predict --jobs 2").is_err());
            return;
        }
        let nv = job("--gpu nvenc --profile balanced").unwrap();
        assert!(nv.options.transform.hw_decode);
        assert!(job("--gpu dual --gpu-policy predict --jobs 2").is_ok());
        assert!(job("--gpu dual --gpu-policy predict --jobs 3").is_err());
        assert!(job("--gpu dual --gpu-policy matched --jobs 2").is_ok());
        for extra in [
            "--jobs 3",
            "--min-vmaf 92",
            "--min-ssim 0.96",
            "--target-size 15",
        ] {
            assert!(job(&format!("--gpu dual --gpu-policy matched {extra}")).is_err());
        }
    }
    #[test]
    fn benchmark_is_file_only_and_never_replaces() {
        let path = std::env::current_exe()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let args = vec!["benchmark".to_string(), path, "--hw-decode".to_string()];
        assert!(parse(&args).unwrap().options.transform.hw_decode);
        for bad in ["--recursive", "--replace-originals", "--smart"] {
            let mut other = args.clone();
            other.push(bad.into());
            assert!(parse(&other).is_err());
        }
    }
    #[test]
    fn dual_sessions_use_supported_policies() {
        for (jobs, policy, ok) in [
            ("3", "fixed", true),
            ("3", "pipeline", true),
            ("3", "smart", false),
            ("2", "smart", true),
            ("4", "fixed", false),
        ] {
            let args = [
                "compress",
                "clip.mp4",
                "--gpu",
                "dual",
                "--jobs",
                jobs,
                "--gpu-policy",
                policy,
                "--min-vmaf",
                "92",
            ]
            .map(String::from);
            assert_eq!(parse(&args).is_ok(), ok && !cfg!(target_os = "macos"));
        }
    }
    #[test]
    fn vmaf_options_are_exclusive() {
        let parse_v = |tail: &[&str]| {
            let mut args = vec!["compress".to_string(), "clip.mp4".to_string()];
            args.extend(tail.iter().map(|s| s.to_string()));
            parse(&args)
        };
        let opts = parse_v(&[
            "--min-vmaf",
            "92",
            "--vmaf-mode",
            "fast",
            "--vmaf-device",
            "cuda",
            "--no-learning",
        ])
        .unwrap()
        .options;
        assert_eq!(opts.transform.vmaf_mode, "fast");
        assert_eq!(opts.transform.vmaf_device, "cuda");
        assert!(opts.transform.no_learning);
        for arg in ["--vmaf-mode", "--vmaf-device", "--gpu-policy"] {
            assert!(parse_v(&["--min-vmaf", "92", arg, "bogus"]).is_err());
        }
        let a = parse_v(&["--min-vmaf", "92", "--smart"]).unwrap();
        assert_eq!(a.options.threshold, 0);
        assert_eq!(a.options.transform.min_vmaf, 92);
        for bad in ["0", "79", "100", "0.92"] {
            assert!(parse_v(&["--min-vmaf", bad]).is_err());
        }
        assert!(parse_v(&["--min-vmaf", "92", "--min-ssim", "0.95"]).is_err());
        assert!(parse_v(&["--min-vmaf", "92", "--target-size", "20MB"]).is_err());
        assert!(parse_v(&["--min-vmaf", "92", "--remux"]).is_err());
    }
    #[test]
    fn catalog_and_limits() {
        for name in [
            "archive", "balanced", "compact", "share", "mobile", "discord", "av1", "convert",
            "webm", "vp9", "mov", "remux",
        ] {
            profile(name, None).unwrap().modes().unwrap();
        }
        assert_eq!(profile("archive", None).unwrap().threshold, 96);
        assert!(profile("discord", None).unwrap().transform.decimal);
        assert_eq!(size("20MiB").unwrap(), (20, false));
        assert_eq!(size("20MB").unwrap(), (20, true));
        assert!(size("0MB").is_err());
        assert_eq!(percent("0.9").unwrap(), 90);
        for bad in ["0.899", "1.0", "95", "NaN", "0.956"] {
            assert!(percent(bad).is_err())
        }
    }
}
