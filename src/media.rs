pub(crate) mod analysis;
mod audit;
mod index;
pub use index::inspect;
mod formats;
mod optimize;
mod picture;
mod playback;
mod predict;
mod routing;
pub(crate) use routing::Pool;
pub mod replacement;
pub(crate) mod stages;
mod vmaf;
pub use playback::{clip, clip_at};
pub fn engines(codec: &str) -> Vec<&'static str> {
    if codec == "copy" {
        return vec!["copy"];
    }
    if codec == "vp9" {
        return vec!["cpu"];
    }
    let mut engines = if cfg!(target_os = "macos") {
        if codec == "av1" {
            vec![]
        } else {
            vec!["videotoolbox"]
        }
    } else if cfg!(target_os = "linux") {
        vec!["nvenc", "qsv", "vaapi", "amf"]
    } else {
        vec!["nvenc", "amf", "qsv"]
    };
    if cfg!(target_os = "linux") && codec == "h264" {
        engines.push("v4l2m2m");
    }
    engines.push("cpu");
    engines
}
#[cfg(test)]
#[test]
fn explicit_hardware_surfaces() {
    for (mode, decoder, surface) in [("nvenc", "CUDA", "+cuda"), ("amf", "D3D11VA", "+d3d11")] {
        if mode == "amf" && !cfg!(windows) {
            continue;
        }
        let mut c = Command::new("ffmpeg");
        assert_eq!(decode_input(&mut c, mode, false), "CPU");
        assert_eq!(c.get_args().count(), 0);
        assert_eq!(decode_input(&mut c, mode, true), decoder);
        require_surface(&mut c, decoder);
        assert!(c.get_args().any(|a| a == surface));
        assert!(c.get_args().all(|a| a != "auto"));
        if mode == "amf" {
            assert!(c.get_args().any(|a| a == "d3d11va=amd:,vendor_id=0x1002"));
        }
    }
}
fn compatible_decode(v: &Video, filters: &str) -> bool {
    !v.picture.ten_bit
        && v.picture.rotation == 0
        && filters.is_empty()
        && matches!(v.codec.as_str(), "hevc" | "h264" | "av1" | "vp9")
}
fn decode_input(c: &mut Command, mode: &str, hw: bool) -> &'static str {
    if mode == "copy" {
        return "—";
    }
    if !hw {
        return "CPU";
    }
    match mode {
        "amf" if cfg!(windows) => {
            c.args([
                "-init_hw_device",
                "d3d11va=amd:,vendor_id=0x1002",
                "-hwaccel",
                "d3d11va",
                "-hwaccel_device",
                "amd",
                "-hwaccel_output_format",
                "d3d11",
            ]);
            "D3D11VA"
        }
        "nvenc" => {
            c.args(["-hwaccel", "cuda", "-hwaccel_output_format", "cuda"]);
            "CUDA"
        }
        _ => {
            c.args(["-hwaccel", "auto"]);
            "Auto · FFmpeg"
        }
    }
}
// Reject silent software substitution before reporting a hardware path.
fn require_surface(c: &mut Command, decoder: &str) {
    match decoder {
        "D3D11VA" => {
            c.args(["-pix_fmt", "+d3d11"]);
        }
        "CUDA" => {
            c.args(["-pix_fmt", "+cuda"]);
        }
        _ => {}
    }
}
fn cuda_resize(mode: &str, filters: &str) -> bool {
    mode == "nvenc" && filters.starts_with("scale=") && !filters.contains(',')
}
// One retry for identical video timestamps only. Preserve reordered PTS.
const DTS_REPAIR: &str = r"setts=dts=if(eq(DTS\,PREV_OUTDTS)\,DTS+1\,DTS):pts=if(eq(DTS\,PREV_OUTDTS)*lte(PTS\,DTS)\,DTS+1\,PTS)";
fn duplicate_video_dts(e: &str) -> bool {
    e.lines().any(|line| {
        let Some((stream, pair)) = line.split_once("Non-monotonic DTS; previous: ") else {
            return false;
        };
        let Some((prev, current)) = pair.split_once(", current: ") else {
            return false;
        };
        stream.contains("[vost#0:0/")
            && prev.parse::<i64>().is_ok()
            && current.split(';').next() == Some(prev)
    })
}
#[test]
fn retry_only_duplicate_video() {
    let e = "[vost#0:0/hevc_nvenc @ abc] Non-monotonic DTS; previous: 12, current: 12; Error";
    assert!(duplicate_video_dts(e));
    assert!(!duplicate_video_dts(
        &e.replace("current: 12", "current: 11")
    ));
    assert!(!duplicate_video_dts(&e.replace("vost", "aost")));
    assert!(disk_full("No space left on device"));
    assert!(!disk_full("Invalid input"));
}
pub(crate) fn disk_full(error: &str) -> bool {
    let s = error.to_lowercase();
    [
        "no space left on device",
        "disk full",
        "disk is full",
        "os error 112)",
        "error number -28",
        "os error 28)",
        "espace disque insuffisant",
    ]
    .iter()
    .any(|e| s.contains(e))
}
fn can_accelerate(mode: &str, v: &Video, chain: &str) -> bool {
    !matches!(mode, "cpu" | "copy" | "v4l2m2m")
        && compatible_decode(v, "")
        && (chain.is_empty() || cuda_resize(mode, chain))
}
fn apply_chain(c: &mut Command, mode: &str, hw: bool, chain: &str, ten: bool) {
    if hw && cuda_resize(mode, chain) {
        c.arg("-vf").arg(chain.replacen("scale=", "scale_cuda=", 1));
    } else {
        filters(c, mode, chain, ten)
    }
}
mod benchmark;
pub use benchmark::{benchmark_decode, benchmark_parallel};
fn prepare(c: &mut Command, mode: &str) {
    if mode == "vaapi" {
        c.args(["-vaapi_device", "/dev/dri/renderD128"]);
    }
}
fn filters(c: &mut Command, mode: &str, filters: &str, ten_bit: bool) {
    let gpu = match mode {
        "vaapi" if ten_bit => "format=p010le,hwupload",
        "qsv" if ten_bit => "format=p010le",
        "vaapi" => "format=nv12,hwupload",
        "qsv" => "format=nv12",
        _ => "",
    };
    let chain = [filters, gpu]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(",");
    if !chain.is_empty() {
        c.arg("-vf").arg(chain);
    }
}
mod tracks;
mod transform;
pub use optimize::estimate;
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Seek},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime},
};
use tempfile::{Builder, tempfile};
pub use tracks::extract_track;
use transform::Transform;
use walkdir::WalkDir;

pub type Result<T> = std::result::Result<T, String>;
pub const OUTPUT: &str = "_FrameTuck";
pub const LEGACY: &str = "_SqueezeVideo";
fn generated(name: &std::ffi::OsStr) -> bool {
    name.eq_ignore_ascii_case(OUTPUT) || name.eq_ignore_ascii_case(LEGACY)
}
pub fn err(e: impl ToString) -> String {
    e.to_string()
}
#[cfg(windows)]
thread_local! {pub(crate) static QUIET:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub fn cmd(exe: &str) -> Command {
    let mut c = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000 | if QUIET.get() { 0x4000 } else { 0 });
    }
    c.stdin(Stdio::null());
    c
}
fn tool(name: &str) -> Command {
    if let Ok(guard) = TOOL_DIR.lock()
        && let Some(base) = guard.as_ref()
    {
        return cmd(&base
            .join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
            .to_string_lossy());
    }
    // GUI launches on macOS do not always inherit the interactive shell PATH.
    #[cfg(target_os = "macos")]
    for base in [
        "/opt/homebrew/opt/ffmpeg-full/bin",
        "/usr/local/opt/ffmpeg-full/bin",
        "/opt/homebrew/bin",
        "/usr/local/bin",
        "/opt/local/bin",
    ] {
        let path = Path::new(base).join(name);
        if path.is_file() {
            return cmd(&path.to_string_lossy());
        }
    }
    // Bypass Chocolatey launchers so cancellation reaches the real process.
    #[cfg(windows)]
    if let Some(base) = std::env::var_os("ChocolateyInstall") {
        let path = PathBuf::from(base)
            .join("lib/ffmpeg/tools/ffmpeg/bin")
            .join(format!("{name}.exe"));
        if path.is_file() {
            return cmd(&path.to_string_lossy());
        }
    }
    cmd(name)
}

static TOOL_DIR: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);
pub fn tool_directory() -> Result<Option<PathBuf>> {
    Ok(TOOL_DIR.lock().map_err(err)?.clone())
}
pub fn clear_tool_directory() -> Result<()> {
    *TOOL_DIR.lock().map_err(err)? = None;
    Ok(())
}
fn resolve_tools(base: PathBuf) -> Result<PathBuf> {
    let bin = base.join("bin");
    if base.is_absolute() {
        for dir in [base, bin] {
            if ["ffmpeg", "ffprobe"].iter().all(|name| {
                dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
                    .is_file()
            }) {
                return Ok(dir);
            }
        }
    }
    Err("FFmpeg + FFprobe".into())
}
#[test]
fn tools_must_share_one_directory() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let bin = dir.join("bin");
    fs::create_dir(&bin).unwrap();
    let add = |p: &Path, n: &str| {
        fs::write(p.join(format!("{n}{}", std::env::consts::EXE_SUFFIX)), []).unwrap()
    };
    add(dir, "ffmpeg");
    add(&bin, "ffprobe");
    assert!(resolve_tools(dir.into()).is_err());
    add(&bin, "ffmpeg");
    assert_eq!(resolve_tools(dir.into()).unwrap(), bin);
    add(dir, "ffprobe");
    assert_eq!(resolve_tools(dir.into()).unwrap(), dir);
}
pub fn select_tools(base: Option<PathBuf>) -> Result<Value> {
    let base = base.map(resolve_tools).transpose()?;
    let old = std::mem::replace(&mut *TOOL_DIR.lock().map_err(err)?, base);
    let result = runtime_check();
    if result.is_err() {
        *TOOL_DIR.lock().map_err(err)? = old;
    }
    result
}
pub fn cuda_metric_installed() -> bool {
    vmaf::available()
}
pub fn filters_available() -> (bool, bool) {
    let raw = run(
        tool("ffmpeg").args(["-v", "error", "-filters"]),
        &|| false,
        true,
    )
    .unwrap_or_default();
    let has = |name: &str| {
        raw.lines()
            .any(|line| line.split_whitespace().nth(1) == Some(name))
    };
    (has("ssim"), has("libvmaf") || vmaf::available())
}
pub fn runtime_check() -> Result<Value> {
    let mut report = json!({});
    for name in ["ffmpeg", "ffprobe"] {
        let text = run(tool(name).arg("-version"), &|| false, true)
            .map_err(|e| format!("{name} : {e}"))?;
        let line = text.lines().next().ok_or("Version introuvable")?;
        if !line.starts_with(name) {
            return Err(format!("{name} : {line}"));
        }
        report[name] = json!(line.split_whitespace().nth(2).unwrap_or("?"));
    }
    report["directory"] = json!(*TOOL_DIR.lock().map_err(err)?);
    Ok(report)
}

#[cfg(feature = "desktop")]
pub fn ssh_report(c: &mut Command, stop: impl FnMut() -> bool) -> Result<Value> {
    let out = run(c, stop, false)?;
    serde_json::from_str(&out).map_err(|_| "Réponse SSH invalide ou trop longue".into())
}
fn run(c: &mut Command, mut stop: impl FnMut() -> bool, probe: bool) -> Result<String> {
    if stop() {
        return Err("Arrêté".into());
    }
    let mut stdout = tempfile().map_err(err)?;
    let mut stderr = tempfile().map_err(err)?;
    let mut p = c
        .stdout(stdout.try_clone().map_err(err)?)
        .stderr(stderr.try_clone().map_err(err)?)
        .spawn()
        .map_err(|e| format!("{} : {e}", c.get_program().to_string_lossy()))?;
    let start = Instant::now();
    loop {
        match p.try_wait() {
            Ok(Some(status)) => {
                let file = if status.success() {
                    &mut stdout
                } else {
                    &mut stderr
                };
                file.rewind().map_err(err)?;
                let mut bytes = vec![];
                file.take(4_000_000).read_to_end(&mut bytes).map_err(err)?;
                let msg = String::from_utf8_lossy(&bytes).trim().to_owned();
                return if status.success() {
                    Ok(msg)
                } else {
                    Err(if msg.is_empty() {
                        format!("FFmpeg : {status}")
                    } else {
                        msg.chars().take(500).collect()
                    })
                };
            }
            Ok(None) if !stop() && (!probe || start.elapsed() < Duration::from_secs(30)) => {
                thread::sleep(Duration::from_millis(if probe { 10 } else { 60 }))
            }
            status => {
                let _ = p.kill();
                let _ = p.wait();
                return Err(if stop() {
                    "Arrêté".into()
                } else {
                    status
                        .err()
                        .map(err)
                        .unwrap_or("Analyse trop longue".into())
                });
            }
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Video {
    #[serde(skip)]
    pub cached: bool,
    #[serde(skip)]
    pub path: PathBuf,
    #[serde(skip)]
    pub origin: Option<PathBuf>,
    #[serde(skip)]
    pub namespace: Option<String>,
    pub size: u64,
    modified: SystemTime,
    pub codec: String,
    pub w: u64,
    pub h: u64,
    pub seconds: f64,
    pub fps: f64,
    tracks: Vec<tracks::Track>,
    picture: picture::Picture,
    metadata: audit::Metadata,
    #[serde(skip)]
    cache: optimize::Cache,
}
pub fn probe(path: &Path, stop: &dyn Fn() -> bool) -> Result<Video> {
    let meta = path.metadata().map_err(err)?;
    let data = run(
        tool("ffprobe")
            .args([
                "-v",
                "error",
                "-protocol_whitelist",
                "file,pipe",
                "-show_streams",
                "-show_chapters",
                "-show_format",
                "-of",
                "json",
            ])
            .arg(path),
        stop,
        true,
    )?;
    let data: Value = serde_json::from_str(&data).map_err(err)?;
    let streams = data["streams"].as_array().ok_or("Flux absents")?;
    let mut videos = streams.iter().filter(|s| s["codec_type"] == "video");
    let v = videos.next().ok_or("Aucune vidéo")?;
    if videos.next().is_some() || v["disposition"]["attached_pic"] == 1 {
        return Err("Vidéo multiple ou pochette".into());
    }
    let picture = picture::Picture::read(v, path, stop)?;
    let seconds = data["format"]["duration"]
        .as_str()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or_default();
    let w = v["width"].as_u64().unwrap_or_default();
    let h = v["height"].as_u64().unwrap_or_default();
    if !seconds.is_finite() || seconds <= 0. || w * h == 0 {
        return Err("Dimensions ou durée invalides".into());
    }
    // The MOV muxer materializes chapters as a text data stream. Mapping it
    // again alongside -map_chapters would duplicate it on a round trip.
    let mut chapter_track = data["chapters"].as_array().is_some_and(|c| !c.is_empty())
        && data["format"]["format_name"]
            .as_str()
            .is_some_and(|f| f.split(',').any(|name| name == "mov"));
    let tracks = streams
        .iter()
        .filter(|s| {
            if chapter_track
                && s["codec_type"] == "data"
                && s["codec_name"] == "bin_data"
                && s["codec_tag_string"] == "text"
                && s["tags"]["handler_name"] == "SubtitleHandler"
            {
                chapter_track = false;
                return false;
            }
            s["codec_type"] != "video"
        })
        .map(tracks::Track::read)
        .collect::<Result<Vec<_>>>()?;
    let (w, h) = if matches!(picture.rotation, 90 | 270) {
        (h, w)
    } else {
        (w, h)
    };
    Ok(Video {
        cached: false,
        picture,
        path: path.to_owned(),
        origin: None,
        namespace: None,
        size: meta.len(),
        modified: meta.modified().map_err(err)?,
        codec: v["codec_name"].as_str().unwrap_or("?").to_owned(),
        w,
        h,
        seconds,
        fps: ["avg_frame_rate", "r_frame_rate"]
            .iter()
            .find_map(|key| {
                let (n, d) = v[*key].as_str()?.split_once('/')?;
                let fps = n.parse::<f64>().ok()? / d.parse::<f64>().ok()?;
                (fps.is_finite() && fps > 0.).then_some(fps)
            })
            .unwrap_or(0.),
        tracks,
        metadata: audit::Metadata::from_probe(&data),
        cache: Default::default(),
    })
}
pub fn validate_root(root: &Path) -> Result<()> {
    if !root.is_dir()
        || root
            .canonicalize()
            .map_err(err)?
            .components()
            .any(|c| generated(c.as_os_str()))
        || root.components().any(|c| generated(c.as_os_str()))
    {
        return Err("Choisissez un dossier source valide".into());
    }
    Ok(())
}
pub fn scan(
    root: &Path,
    recursive: bool,
    stop: &(dyn Fn() -> bool + Sync),
    send: impl FnMut(Value),
) -> Result<Vec<Video>> {
    scan_live(root, recursive, stop, &|_| {}, send)
}
pub fn scan_live(
    root: &Path,
    recursive: bool,
    stop: &(dyn Fn() -> bool + Sync),
    discovered: &(dyn Fn(&std::path::Path) + Sync),
    mut send: impl FnMut(Value),
) -> Result<Vec<Video>> {
    validate_root(root)?;
    let mut videos = vec![];
    let lanes = thread::available_parallelism().map_or(2, |n| n.get().min(4));
    let entries = WalkDir::new(root)
        .max_depth(if recursive { usize::MAX } else { 1 })
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| !generated(e.file_name()))
        .take_while(|_| !stop())
        .filter(|item| {
            item.as_ref()
                .ok()
                .is_none_or(|e| e.file_type().is_file() && is_video(e.path()))
        });
    let queue = std::sync::Mutex::new(entries);
    let (tx, rx) = std::sync::mpsc::sync_channel(lanes);
    thread::scope(|scope| {
        for _ in 0..lanes {
            let tx = tx.clone();
            let queue = &queue;
            scope.spawn(move || {
                while !stop() {
                    let item = queue.lock().unwrap().next();
                    let Some(item) = item else { break };
                    let (name, result) = match item {
                        Ok(e) => {
                            let path = e.path();
                            discovered(path);
                            let name = path
                                .strip_prefix(root)
                                .unwrap_or(path)
                                .to_string_lossy()
                                .into_owned();
                            let result = if path.to_str().is_none() {
                                Err("Nom invalide".into())
                            } else {
                                inspect(path, stop)
                            };
                            (name, result)
                        }
                        Err(e) => ("Accès impossible".into(), Err(e.to_string())),
                    };
                    if tx.send((name, result)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);
        for (name, result) in rx {
            if stop() {
                break;
            }
            match result {
                Ok(v) => {
                    send(describe(&v, videos.len(), &name));
                    videos.push(v);
                }
                Err(e) => send(json!({"name":name,"error":e})),
            }
        }
    });
    Ok(videos)
}
#[derive(Clone, Copy, Debug, PartialEq, Default, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Speed {
    Fast,
    #[default]
    Standard,
    Thorough,
}
fn default_gain() -> i32 {
    10
}
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Options {
    #[serde(default)]
    pub transform: Transform,
    #[serde(default)]
    pub speed: Speed,
    #[serde(default = "default_gain", rename = "minGain")]
    pub min_gain: i32,
    pub codec: String,
    pub target: u32,
    #[serde(default)]
    pub threshold: u32,
    #[serde(default)]
    pub tracks: tracks::Settings,
    pub engine: String,
    pub quality: u32,
    pub limit: u32,
    pub format: String,
}
impl Options {
    pub fn modes(&self) -> Result<Vec<&'static str>> {
        let floor = self.transform.min_vmaf;
        if floor != 0
            && (!(80..=99).contains(&floor)
                || self.threshold != 0
                || self.target != 0
                || self.remux())
        {
            return Err("VMAF 80–99 · incompatible avec SSIM, remux ou taille cible".into());
        }
        self.tracks.validate()?;
        self.validate_format()?;
        self.check_transform()?;
        if !(16..=36).contains(&self.quality)
            || (self.threshold != 0 && (!(90..=99).contains(&self.threshold) || self.target != 0))
            || self.target > 1_000_000
            || !(-1..=90).contains(&self.min_gain)
            || !matches!(self.limit, 0 | 480 | 720 | 1080 | 1440 | 2160)
        {
            return Err("Profil invalide".into());
        }
        let all = engines(&self.codec);
        match self.engine.as_str() {
            "auto" => Ok(all
                .into_iter()
                .filter(|mode| !self.transform.unavailable.contains(mode))
                .collect()),
            "dual" if all.contains(&"nvenc") && all.contains(&"amf") => Ok(vec!["nvenc", "amf"]),
            key => all
                .into_iter()
                .find(|m| *m == key)
                .map(|m| vec![m])
                .ok_or("Encodeur invalide".into()),
        }
    }
}
fn dimensions(width: u64, height: u64, limit: u32) -> (u64, u64) {
    if limit == 0 {
        return (width, height);
    }
    let ratio = (limit as f64 / width.min(height) as f64)
        .min((limit * 16 / 9) as f64 / width.max(height) as f64)
        .min(1.);
    let scale = |x: u64| ((x as f64 * ratio / 2.).round() as u64).max(1) * 2;
    (scale(width), scale(height))
}
fn v4l2_rate(q: u32) -> u64 {
    (2_000_000.0 * 2f64.powf((27. - q as f64) / 6.)).round() as u64
}
#[test]
fn v4l2_is_linux_avc_only() {
    assert_eq!(v4l2_rate(27), 2_000_000);
    assert_eq!(v4l2_rate(21), 4_000_000);
    assert!(!engines("hevc").contains(&"v4l2m2m"));
    assert_eq!(
        engines("h264").contains(&"v4l2m2m"),
        cfg!(target_os = "linux")
    );
}
fn encoder(
    c: &mut Command,
    mode: &str,
    o: &Options,
    rate: Option<u64>,
    picture: &picture::Picture,
) {
    picture.apply(c, mode);
    // Already validated by modes() for both built-in and custom presets.
    c.args(o.transform.extra.split_ascii_whitespace());
    let h264 = o.codec == "h264";
    let name = if mode == "cpu" {
        match o.codec.as_str() {
            "av1" => "libaom-av1",
            "vp9" => "libvpx-vp9",
            "h264" => "libx264",
            _ => "libx265",
        }
        .to_owned()
    } else {
        format!("{}_{mode}", o.codec)
    };
    c.args(["-c:v", &name]);
    if mode == "v4l2m2m" {
        // V4L2 exposes bitrate control, not x264 CRF. Anchor Q27 at 2 Mbit/s.
        let bps = rate.unwrap_or_else(|| v4l2_rate(o.quality));
        c.args(["-pix_fmt", "yuv420p", "-b:v", &bps.to_string()]);
        return;
    }
    let threads = o.transform.threads;
    if mode == "cpu" && threads > 0 && !matches!(name.as_str(), "libaom-av1" | "libvpx-vp9") {
        c.arg("-threads:v").arg(threads.to_string());
    }
    let tune = |fast, standard, thorough| match o.speed {
        Speed::Fast => fast,
        Speed::Standard => standard,
        Speed::Thorough => thorough,
    };
    match mode {
        "nvenc" => {
            c.args(["-preset", tune("p3", "p5", "p7"), "-rc", "vbr"]);
        }
        "amf" => {
            c.args([
                "-quality",
                tune("speed", "balanced", "quality"),
                "-rc",
                if rate.is_some() { "vbr_peak" } else { "cqp" },
            ]);
        }
        "qsv" => {
            c.args(["-preset", tune("veryfast", "medium", "slow")]);
        }
        "vaapi" => {
            c.args(["-rc_mode", if rate.is_some() { "VBR" } else { "CQP" }]);
        }
        "videotoolbox" => {
            c.args(["-allow_sw", "0", "-realtime", tune("1", "0", "0")]);
        }
        _ if matches!(name.as_str(), "libaom-av1" | "libvpx-vp9") => {
            if name == "libvpx-vp9" {
                c.args(["-deadline", "good"]);
            }
            c.args([
                "-cpu-used",
                if name == "libvpx-vp9" {
                    tune("5", "3", "1")
                } else {
                    tune("8", "6", "4")
                },
                "-row-mt",
                "1",
                "-threads:v",
                &if threads == 0 { 6 } else { threads }.to_string(),
            ]);
        }
        _ => {
            c.args(["-preset", tune("veryfast", "fast", "slow")]);
            if !h264 {
                let pools = if threads > 0 {
                    format!(":pools={threads}:frame-threads=1")
                } else {
                    String::new()
                };
                c.args([
                    "-x265-params",
                    &format!("log-level=error{pools}{}", picture.params()),
                ]);
            }
        }
    }
    if let Some(bps) = rate {
        c.arg("-b:v").arg(bps.to_string());
        if matches!(mode, "amf" | "vaapi") {
            c.arg("-maxrate").arg((bps * 3 / 2).to_string());
        }
        return;
    }
    let q = o.quality.to_string();
    match mode {
        "nvenc" => {
            c.args(["-cq", &q, "-b:v", "0"]);
        }
        "amf" => {
            let scale = if o.codec == "av1" { 4 } else { 1 };
            c.args([
                "-qp_i",
                &((o.quality - 2) * scale).to_string(),
                "-qp_p",
                &(o.quality * scale).to_string(),
            ]);
        }
        "qsv" => {
            c.args(["-global_quality", &q]);
        }
        "vaapi" => {
            c.args(["-qp", &q]);
        }
        "videotoolbox" => {
            c.args(["-q:v", &(100 - (o.quality - 16) * 4).to_string()]);
        }
        _ => {
            c.args(["-crf", &q]);
            if matches!(name.as_str(), "libaom-av1" | "libvpx-vp9") {
                c.args(["-b:v", "0"]);
            }
        }
    }
}
impl Options {
    fn size_limit(&self, size: u64) -> u64 {
        if self.min_gain < 0 {
            u64::MAX
        } else {
            ((size as u128 * (100 - self.min_gain) as u128) / 100) as u64
        }
    }
    fn cap(&self) -> u64 {
        u64::from(self.target)
            * if self.transform.decimal {
                1_000_000
            } else {
                1_048_576
            }
    }
    fn video_rate(&self, v: &Video) -> Result<Option<u64>> {
        if self.target == 0 {
            return Ok(None);
        }
        let budget = self.cap().min(self.size_limit(v.size));
        if self.transform.exact && budget != self.cap() {
            return Err("Taille exacte incompatible avec le gain minimal".into());
        }
        let bps = (budget as f64 * 8. * 0.93 / v.seconds) as u64;
        let rate = bps.saturating_sub(self.ancillary_bps(v));
        if rate < 64_000 {
            return Err("Plafond trop bas pour la durée et les pistes à conserver".into());
        }
        Ok(Some(rate.min(300_000_000)))
    }
    fn suffix(&self) -> String {
        if self.remux() {
            return format!("remux.{}", self.format);
        }
        let prefix = if self.codec == "hevc" {
            String::new()
        } else {
            format!("{}.", self.codec)
        };
        let quality = if self.transform.min_vmaf > 0 {
            format!("vmaf{}.q{}", self.transform.min_vmaf, self.quality)
        } else if self.threshold > 0 {
            format!("smart{}.q{}", self.threshold, self.quality)
        } else if self.target == 0 {
            format!("q{}", self.quality)
        } else {
            format!(
                "{}{}",
                self.target,
                if self.transform.decimal { "MB" } else { "MiB" }
            )
        };
        let speed = match self.speed {
            Speed::Fast => ".fast",
            Speed::Standard => "",
            Speed::Thorough => ".thorough",
        };
        let gain = match self.min_gain {
            10 => String::new(),
            -1 => ".convert".into(),
            n => format!(".gain{n}"),
        };
        format!(
            "{prefix}{}.{quality}.{}{speed}{gain}{}{}.{}",
            self.engine,
            self.limit,
            self.extra_suffix(),
            self.tracks.suffix(),
            self.format
        )
    }
}

fn verify_source(root: &Path, v: &Video) -> Result<()> {
    let root = v.origin.as_deref().unwrap_or(root);
    let meta = v.path.metadata().map_err(err)?;
    if v.path.is_symlink()
        || !v
            .path
            .canonicalize()
            .map_err(err)?
            .starts_with(root.canonicalize().map_err(err)?)
        || meta.len() != v.size
        || meta.modified().map_err(err)? != v.modified
    {
        return Err("Source modifiée, réanalyse requise".into());
    }
    Ok(())
}
pub fn output_dir(root: &Path, output: Option<&Path>) -> Result<PathBuf> {
    let base = output.unwrap_or(root);
    if !base.is_absolute() || !base.is_dir() || base.is_symlink() {
        return Err("Destination inaccessible".into());
    }
    let dir = if base
        .file_name()
        .is_some_and(|s| s.eq_ignore_ascii_case(OUTPUT))
    {
        base.to_owned()
    } else {
        base.join(OUTPUT)
    };
    if dir.is_symlink()
        || (dir.exists()
            && (!dir.is_dir()
                || dir.canonicalize().map_err(err)?
                    != dir
                        .parent()
                        .ok_or("Destination inaccessible")?
                        .canonicalize()
                        .map_err(err)?
                        .join(dir.file_name().ok_or("Destination inaccessible")?)))
    {
        return Err("Destination redirigée".into());
    }
    Ok(dir)
}
fn destination(root: &Path, v: &Video, output: Option<&Path>) -> Result<(PathBuf, String)> {
    let root = v.origin.as_deref().unwrap_or(root);
    verify_source(root, v)?;
    let prefix = output.and(v.namespace.as_deref()).map(std::ffi::OsStr::new);
    let relative = v.path.strip_prefix(root).map_err(err)?;
    let output = output_dir(root, output)?;
    let base = output.parent().ok_or("Destination inaccessible")?;
    let mut dir = base.to_path_buf();
    for part in std::iter::once(output.file_name().ok_or("Destination inaccessible")?)
        .chain(prefix)
        .chain(relative.parent().unwrap_or(Path::new("")).iter())
    {
        dir.push(part);
        if let Err(e) = fs::create_dir(&dir)
            && e.kind() != std::io::ErrorKind::AlreadyExists
        {
            return Err(err(e));
        }
        if dir.symlink_metadata().map_err(err)?.is_symlink()
            || dir.canonicalize().map_err(err)?
                != base
                    .canonicalize()
                    .map_err(err)?
                    .join(dir.strip_prefix(base).map_err(err)?)
        {
            return Err("Destination redirigée".into());
        }
    }
    let file = relative
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Nom invalide")?;
    Ok((dir, file.to_owned()))
}
pub fn convert(
    root: &Path,
    v: &Video,
    o: &Options,
    worker: Option<&str>,
    stop: &dyn Fn() -> bool,
    mut progress: impl FnMut(&str, f64),
) -> Result<Value> {
    convert_live(root, v, o, (worker, None), None, stop, |m, p, _| {
        progress(m, p)
    })
}
pub(crate) fn convert_live(
    root: &Path,
    v: &Video,
    o: &Options,
    assignment: (Option<&str>, Option<&Pool>),
    mut lane: Option<&mut stages::Lane<'_>>,
    stop: &dyn Fn() -> bool,
    mut progress: impl FnMut(&str, f64, Option<f64>),
) -> Result<Value> {
    let fresh;
    let v = if v.cached {
        verify_source(root, v)?;
        fresh = Video {
            origin: v.origin.clone(),
            namespace: v.namespace.clone(),
            ..probe(&v.path, stop)?
        };
        if fresh.modified != v.modified
            || fresh.size != v.size
            || fresh.codec != v.codec
            || fresh.picture != v.picture
            || (fresh.w, fresh.h) != (v.w, v.h)
            || fresh.tracks != v.tracks
        {
            return Err("Source modifiée, réanalyse requise".into());
        }
        &fresh
    } else {
        v
    };
    let mut modes = o.modes_for(v)?;

    let (dir, dest) = if o.transform.replace {
        let path = replacement::target(root, v, o)?;
        (
            path.parent().ok_or("Destination inaccessible")?.to_owned(),
            path,
        )
    } else {
        let (dir, file) = destination(root, v, o.transform.output.as_deref())?;
        let path = dir.join(format!("{file}.{}", o.suffix()));
        (dir, path)
    };
    if !o.transform.replace {
        match dest.symlink_metadata() {
            Ok(m) if m.is_file() && m.len() > 0 => {
                return Ok(json!({"state":"Déjà présent","output":dest,"reason":"exists"}));
            }
            Ok(_) => return Err(format!("Destination occupée ou vide · {}", dest.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(err(e)),
        }
    }
    if let Some(space) = crate::system::free(&dir)
        && space
            < if o.transform.exact {
                o.cap()
            } else {
                1024 * 1024
            }
    {
        return Err("Espace disque insuffisant".into());
    }
    let floor = o.transform.min_vmaf;
    let analysis_timer = stages::Timer::analysis();
    let route = if let Some(pool) = assignment.1
        && floor > 0
        && !v.picture.hdr()
    {
        progress("NVENC / AMF", 0., None);
        Some(pool.choose(v, o, stop)?)
    } else {
        None
    };
    let mut worker = route.as_ref().map(|r| r.mode).or(assignment.0);
    let mut calibration = None;
    let mut match_error = None;
    if matches!(o.transform.gpu_policy.as_str(), "matched" | "predict") && worker == Some("amf") {
        progress(
            if o.transform.gpu_policy == "predict" {
                "NVENC / AMF"
            } else {
                "NVENC / AMF · SSIM"
            },
            0.,
            None,
        );
        if v.seconds < 6. || v.picture.hdr() {
            worker = Some("nvenc");
        } else {
            match routing::matched(v, o, stop) {
                Ok(m) => {
                    if m.quality.is_none() {
                        worker = Some("nvenc");
                    }
                    calibration = Some(m);
                }
                Err(e) if stop() || disk_full(&e) => return Err(e),
                Err(e) => {
                    worker = Some("nvenc");
                    match_error = Some(e);
                }
            }
        }
    }
    if let Some(worker) = worker {
        modes.retain(|m| *m == worker);
    }
    let plan = if o.threshold != 0 || floor != 0 {
        let plan = optimize::plan(v, o, worker, stop, |pct| {
            progress("Analyse", pct * 0.25, None)
        })?;
        // VMAF samples predict size poorly around scene changes. Enforce both
        // thresholds on the actual candidate, before publishing or replacing.
        if floor == 0 && !plan.accepted() {
            return Ok(plan.report(false));
        }
        modes.retain(|m| *m == plan.mode);
        Some(plan)
    } else {
        None
    };
    let mut tuned = o.clone();
    if let Some(q) = calibration.as_ref().and_then(|m| m.quality) {
        tuned.quality = q;
    }
    // When no sample met the floor, calibrate on the full source from the
    // requested starting Q instead of spending disk space on an extreme guess.
    if let Some(p) = &plan
        && (p.good_quality() || (floor > 0 && o.transform.vmaf_mode != "archive"))
    {
        tuned.quality = p.quality;
    }
    let o = &tuned;
    let g = o.geometry(v);
    let (w, h) = (g.w, g.h);
    let mut last = String::new();
    drop(analysis_timer);
    let base_rate = o.video_rate(v)?;

    for (mode, hw) in modes.into_iter().flat_map(|m| {
        let attempt = o.transform.hw_decode && can_accelerate(m, v, &g.filters);
        attempt.then_some((m, true)).into_iter().chain([(m, false)])
    }) {
        let mut rate = base_rate;
        let mut current = o.clone();
        let mut checks = vec![];
        let mut candidate: Option<(tempfile::TempPath, Video, u32, f64)> = None;
        let (mut low, mut high) = (16, 36);
        for attempt in 0..=3 {
            if let Some(slot) = lane.as_deref_mut() {
                slot.resume(stop)?;
            }
            let o = &current;
            if stop() {
                return Err("Arrêté".into());
            }
            let tmp = Builder::new()
                .prefix(".encode-")
                .suffix(".part")
                .tempfile_in(&dir)
                .map_err(err)?
                .into_temp_path();
            let log = Builder::new()
                .tempfile_in(&dir)
                .map_err(err)?
                .into_temp_path();
            let mut c = tool("ffmpeg");
            prepare(&mut c, mode);
            let decoder = decode_input(&mut c, mode, hw);
            c.args([
                "-nostdin",
                "-hide_banner",
                "-v",
                "error",
                "-xerror",
                "-y",
                "-progress",
            ])
            .arg(&log)
            .args(["-protocol_whitelist", "file,pipe", "-i"])
            .arg(&v.path)
            .args([
                "-map",
                "0:v:0",
                "-map_metadata",
                "0",
                "-map_chapters",
                "0",
                "-c",
                "copy",
                "-fps_mode:v",
                "passthrough",
            ]);
            o.map_tracks(v, &mut c)?;
            if !o.remux() {
                apply_chain(&mut c, mode, hw, &g.filters, v.picture.ten_bit);
                encoder(&mut c, mode, o, rate, &v.picture);
            }
            require_surface(&mut c, decoder);
            o.mux(&mut c);
            let offset = if plan.is_some() { 25. } else { 0. };
            let stage = if floor > 0 {
                if o.transform.vmaf_mode == "fast" && !o.transform.replace {
                    format!("{mode} · Q{}", o.quality)
                } else {
                    format!("{mode} · Q{} · {}/4", o.quality, attempt + 1)
                }
            } else {
                mode.to_owned()
            };
            let stage = if mode == "copy" {
                stage
            } else {
                format!("{decoder} → {stage}")
            };
            progress(&stage, offset, None);
            let mut last_poll = Instant::now();
            let mut advanced = last_poll;
            let mut last_us = -1.;
            let mut stalled = false;
            let mut check = || {
                if last_poll.elapsed().as_millis() > 350 {
                    last_poll = Instant::now();
                    if let Ok(mut f) = fs::File::open(&log) {
                        let mut buf = String::new();
                        if let Ok(meta) = f.metadata() {
                            let _ =
                                f.seek(std::io::SeekFrom::Start(meta.len().saturating_sub(2048)));
                        }
                        let _ = f.read_to_string(&mut buf);
                        if let Some(us) = buf
                            .lines()
                            .rev()
                            .find_map(|s| s.strip_prefix("out_time_us=")?.parse::<f64>().ok())
                        {
                            if us > last_us {
                                advanced = Instant::now();
                                last_us = us;
                            }
                            let speed = buf
                                .lines()
                                .rev()
                                .find_map(|s| {
                                    s.strip_prefix("speed=")?
                                        .trim()
                                        .strip_suffix('x')?
                                        .parse::<f64>()
                                        .ok()
                                })
                                .filter(|n| n.is_finite() && *n > 0.);
                            progress(
                                &stage,
                                offset
                                    + (us / v.seconds / 10000.).clamp(0., 99.)
                                        * (1. - offset / 100.),
                                speed,
                            );
                        }
                    }
                }
                stalled = mode == "v4l2m2m" && advanced.elapsed().as_secs() >= 45;
                stop() || stalled
            };
            let mut encoded = stages::timed_encode(|| run(c.arg(&tmp), &mut check, false));
            let timestamps_fixed =
                !o.remux() && !stop() && encoded.as_ref().is_err_and(|e| duplicate_video_dts(e));
            if timestamps_fixed {
                let mut retry = tool("ffmpeg");
                retry.args(c.get_args().take(c.get_args().len() - 1));
                retry.args(["-bsf:v:0", DTS_REPAIR]).arg(&tmp);
                encoded = stages::timed_encode(|| run(&mut retry, &mut check, false));
            }
            if let Err(e) = encoded {
                if stalled && !stop() {
                    last = "V4L2 · aucune progression depuis 45 s".into();
                    break;
                }
                if disk_full(&e) || stop() || tmp.metadata().is_ok_and(|m| m.len() > 1_048_576) {
                    return Err(e);
                }
                last = format!("{mode} : {e}");
                break;
            }
            if stop() {
                return Err("Arrêté".into());
            }
            if let Some(bps) = rate
                && let Some(next) =
                    o.fit(&tmp, tmp.metadata().map_err(err)?.len(), bps, attempt, v)?
            {
                rate = Some(next);
                continue;
            }
            let out = probe(&tmp, stop)?;
            if o.target > 0 && (out.size > o.cap() || (o.transform.exact && out.size != o.cap())) {
                return Err("Contrôle de la copie échoué".into());
            }
            if o.transform.fps > 0
                && v.fps > o.transform.fps as f64
                && (out.fps <= 0. || out.fps > o.transform.fps as f64 + 0.5)
            {
                return Err("Contrôle de la copie échoué".into());
            }
            if out.codec != (if o.remux() { &v.codec } else { &o.codec }).as_str()
                || !v.picture.preserved(&out.picture, o.remux())
                || (out.w, out.h) != (w, h)
                || !o.tracks_match(v, &out)
                || (out.seconds - v.seconds).abs() > (v.seconds * 0.002).clamp(0.3, 2.)
            {
                return Err("Contrôle de la copie échoué".into());
            }
            if stop() {
                return Err("Arrêté".into());
            }
            let (tmp, out, quality, verified) = if floor > 0
                && (o.transform.vmaf_mode != "fast" || o.transform.replace)
            {
                progress(&format!("VMAF · Q{}", o.quality), 99., None);
                let verify = || vmaf::measure(v, o, &tmp, None, stop);
                let (score, device) = if let Some(slot) = lane.as_deref_mut() {
                    slot.verify(verify, stop)?
                } else {
                    stages::timed_verify(verify)?
                };
                if stop() {
                    return Err("Arrêté".into());
                }
                checks.push(
                    json!({"quality":o.quality,"vmaf":score,"device":device,"size":out.size}),
                );
                if score >= floor as f64 {
                    low = o.quality + 1;
                    if candidate
                        .as_ref()
                        .is_none_or(|(_, old, _, _)| out.size < old.size)
                    {
                        candidate = Some((tmp, out, o.quality, score));
                    }
                } else {
                    high = o.quality - 1;
                }
                if attempt < 3
                    && low <= high
                    && (score < floor as f64
                        || (o.transform.vmaf_mode == "archive" && score > floor as f64 + 0.75))
                {
                    current.quality = vmaf::adjust(o.quality, score, floor).clamp(low, high);
                    continue;
                }
                let Some((tmp, out, q, value)) = candidate.take() else {
                    return Ok(
                        json!({"state":"VMAF insuffisant","reason":"min_vmaf","metric":"VMAF","score":score,"checks":checks,"mode":mode,"targetVmaf":floor}),
                    );
                };
                (tmp, out, q, Some(value))
            } else {
                (tmp, out, o.quality, None)
            };
            if o.transform.replace && out.size >= v.size {
                return Ok(json!({"state":"Aucun gain","reason":"no_gain"}));
            }
            if out.size > o.size_limit(v.size) {
                return Ok(
                    json!({"state":"Gain insuffisant","reason":"min_gain","minGain":o.min_gain,"checks":checks,"vmaf":verified}),
                );
            }
            verify_source(root, v)?;
            let (receipt, verifier) = if o.transform.replace {
                let gpu = (mode == "nvenc" || (mode == "amf" && o.engine == "dual"))
                    && o.transform.hw_decode
                    && !o.transform.cpu_verify
                    && compatible_decode(&out, "");
                progress(
                    if gpu {
                        "Vérification · NVDEC"
                    } else {
                        "Vérification · CPU"
                    },
                    99.,
                    None,
                );
                replacement::commit(root, v, &dest, &tmp, &o.transform, gpu, stop)?
            } else {
                tmp.persist_noclobber(&dest).map_err(err)?;
                (None, "—")
            };
            if let (Some(p), Some(value)) = (&plan, verified) {
                p.learn(quality, value);
            }
            return Ok(
                json!({"state":"Terminé","routing":route.as_ref().map(|r|&r.report),"output":dest,"audit":o.audit(v,Some(&out)),"permanent":o.transform.permanent,"calibration":calibration,"calibrationError":match_error,"timestampsFixed":timestamps_fixed,"verifier":verifier,"replacement":receipt,"saved":v.size as i128-out.size as i128,"mode":mode,"decoder":decoder,"cudaResize":hw && cuda_resize(mode,&g.filters),"hwDecodeRequested":hw,"codec":out.codec,"bitDepth":if out.picture.ten_bit{10}else{8},"transfer":out.picture.transfer,"rotation":out.picture.rotation,"w":out.w,"h":out.h,"quality":(!o.remux()).then_some(quality),"vmaf":verified,"checks":checks,"analysis":plan.map(|p|p.report(true))}),
            );
        }
    }
    Err(last)
}

pub fn hardware(mode: &str, codec: &str, stop: &dyn Fn() -> bool) -> Result<u128> {
    let options = Options {
        transform: Default::default(),
        speed: Speed::Standard,
        min_gain: 10,
        engine: mode.into(),
        codec: codec.into(),
        target: 0,
        threshold: 0,
        tracks: Default::default(),
        quality: 24,
        limit: 0,
        format: "mkv".into(),
    };
    let mut c = tool("ffmpeg");
    prepare(&mut c, mode);
    c.args([
        "-v",
        "error",
        "-nostdin",
        "-f",
        "lavfi",
        "-i",
        "testsrc2=s=1280x720:r=30",
        "-frames:v",
        "30",
    ]);
    options.modes()?;
    filters(&mut c, mode, "", false);
    encoder(&mut c, mode, &options, None, &Default::default());
    let start = Instant::now();
    if mode == "v4l2m2m" {
        // A null sink can succeed even when a driver supplies no usable
        // H.264 parameter sets. Exercise a real muxer and decode every frame.
        let dir = tempfile::tempdir().map_err(err)?;
        let file = dir.path().join("probe.mp4");
        run(c.arg(&file), stop, true)?;
        let decoded = run(
            tool("ffmpeg")
                .args(["-v", "error", "-xerror", "-nostdin", "-i"])
                .arg(&file)
                .args([
                    "-map",
                    "0:v:0",
                    "-fps_mode",
                    "passthrough",
                    "-f",
                    "framecrc",
                    "-",
                ]),
            stop,
            true,
        )?;
        if decoded.lines().filter(|l| l.starts_with("0,")).count() != 30 {
            return Err("V4L2 · sortie incomplète".into());
        }
    } else {
        run(c.args(["-f", "null", "-"]), stop, true)?;
    }
    Ok(start.elapsed().as_millis())
}

fn ssim_filter(reference: &str) -> String {
    format!(
        "[0:v]setpts=PTS-STARTPTS,{reference},settb=1/25,setpts=N[a];[1:v]settb=1/25,setpts=N[b];[a][b]ssim=shortest=1,metadata=print:key=lavfi.ssim.All:file=-"
    )
}
#[cfg(all(test, feature = "desktop"))]
#[test]
fn ssim_matches_frames_despite_rounded_timestamps() {
    let graph = ssim_filter("null").replace("[1:v]", "[1:v]settb=1/1000,");
    let source = "testsrc2=size=128x72:rate=24:duration=2";
    let r = run(
        tool("ffmpeg").args([
            "-v",
            "error",
            "-nostdin",
            "-f",
            "lavfi",
            "-i",
            source,
            "-f",
            "lavfi",
            "-i",
            source,
            "-filter_complex",
            &graph,
            "-an",
            "-fps_mode",
            "passthrough",
            "-f",
            "null",
            "-",
        ]),
        || false,
        true,
    )
    .unwrap();
    let scores: Vec<_> = r
        .lines()
        .filter_map(|s| s.strip_prefix("lavfi.ssim.All="))
        .collect();
    assert_eq!(scores.len(), 48);
    assert!(scores.iter().all(|s| s.parse::<f64>().unwrap() > 0.99999));
}
fn sample_scores(
    v: &Video,
    o: &Options,
    mode: &str,
    offset: &str,
    sample: &Path,
    stop: &dyn Fn() -> bool,
) -> Result<(Vec<f64>, f64, &'static str)> {
    let g = o.geometry(v);
    let mut c = tool("ffmpeg");
    prepare(&mut c, mode);
    c.args([
        "-v",
        "error",
        "-nostdin",
        "-y",
        "-ss",
        offset,
        "-protocol_whitelist",
        "file,pipe",
        "-i",
    ])
    .arg(&v.path)
    .args([
        "-map",
        "0:v:0",
        "-frames:v",
        "48",
        "-fps_mode:v",
        "passthrough",
    ]);
    filters(&mut c, mode, &g.filters, v.picture.ten_bit);
    encoder(&mut c, mode, o, o.video_rate(v)?, &v.picture);
    let started = Instant::now();
    if let Some((score, device)) = analysis::sample(&c, v, o, sample, stop) {
        return Ok((vec![score], started.elapsed().as_secs_f64(), device));
    }
    if stop() {
        return Err("Arrêté".into());
    }
    run(c.arg(sample), stop, true)?;
    let seconds = started.elapsed().as_secs_f64();
    if o.transform.min_vmaf != 0 {
        let (score, device) = vmaf::measure(v, o, sample, Some(offset), stop)?;
        return Ok((vec![score], seconds, device));
    }
    let reference = if g.filters.is_empty() {
        "null"
    } else {
        &g.filters
    };
    // The sample uses a millisecond Matroska time base. Comparing PTS directly
    // can pick the preceding frame at 24/30 fps. Both sides use the same
    // geometry and fps filters, so compare decoded frames by ordinal.
    let metrics = run(
        tool("ffmpeg")
            .args([
                "-v",
                "error",
                "-nostdin",
                "-ss",
                offset,
                "-protocol_whitelist",
                "file,pipe",
                "-i",
            ])
            .arg(&v.path)
            .arg("-i")
            .arg(sample)
            .args([
                "-filter_complex",
                &ssim_filter(reference),
                "-an",
                "-frames:v",
                "48",
                "-fps_mode",
                "passthrough",
                "-f",
                "null",
                "-",
            ]),
        stop,
        true,
    )?;
    let scores: Vec<f64> = metrics
        .lines()
        .filter_map(|s| s.strip_prefix("lavfi.ssim.All=")?.parse().ok())
        .filter(|v: &f64| v.is_finite())
        .collect();
    if scores.is_empty() {
        return Err("Comparaison SSIM indisponible".into());
    }

    Ok((scores, seconds, "CPU"))
}
// Sample twelve downscaled frames, without retaining video, to tell
// dark/static content apart from bright or moving material.
pub fn scene_signal(v: &Video, stop: &dyn Fn() -> bool) -> Result<Value> {
    let output = run(
        tool("ffmpeg")
            .args([
                "-v",
                "error",
                "-nostdin",
                "-ss",
                &(v.seconds * 0.5).to_string(),
                "-protocol_whitelist",
                "file,pipe",
                "-i",
            ])
            .arg(&v.path)
            .args([
                "-map",
                "0:v:0",
                "-vf",
                "scale=160:90,format=yuv420p,signalstats,metadata=print:file=-",
                "-an",
                "-frames:v",
                "12",
                "-f",
                "null",
                "-",
            ]),
        stop,
        true,
    )?;
    let mean = |key: &str| {
        let values = output
            .lines()
            .filter_map(|line| line.strip_prefix(key)?.parse::<f64>().ok())
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
    };
    Ok(json!({"light":mean("lavfi.signalstats.YAVG="),"motion":mean("lavfi.signalstats.YDIF=")}))
}
pub fn compare(v: &Video, o: &Options, stop: &dyn Fn() -> bool) -> Result<Value> {
    compare_at(v, o, None, stop)
}
pub fn compare_at(
    v: &Video,
    o: &Options,
    at: Option<f64>,
    stop: &dyn Fn() -> bool,
) -> Result<Value> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let mut modes = o.modes_for(v)?;
    if o.remux() {
        return Err("Remux · image identique".into());
    }
    let mut tuned = o.clone();
    let plan = {
        let plan = optimize::plan(v, o, None, stop, |_| {})?;
        modes.retain(|mode| *mode == plan.mode);
        tuned.quality = plan.quality;
        tuned.transform.min_vmaf = 0;
        plan.report(true)
    };
    let o = &tuned;
    let dir = tempfile::tempdir().map_err(err)?;
    let sample = dir.path().join("sample.mkv");
    let point = at.unwrap_or(v.seconds / 2.);
    if !point.is_finite() || point < 0. || point >= v.seconds {
        return Err("Sélection invalide".into());
    }
    let offset = point.to_string();
    let g = o.geometry(v);
    let (w, h) = (g.w, g.h);
    let mut last = String::new();
    for mode in modes {
        if stop() {
            return Err("Arrêté".into());
        }
        let scores = match sample_scores(v, o, mode, &offset, &sample, stop) {
            Ok((values, _, _)) => values,
            Err(e) => {
                last = e;
                continue;
            }
        };
        let frame = 0;
        let picture = |original: bool| -> Result<String> {
            let path = dir
                .path()
                .join(if original { "before.png" } else { "after.png" });
            let mut c = tool("ffmpeg");
            c.args(["-v", "error", "-nostdin"]);
            if original {
                c.args(["-ss", &offset]);
            }
            c.args(["-protocol_whitelist","file,pipe","-i"]).arg(if original{&v.path}else{&sample})
            .args(["-map","0:v:0","-vf",&v.picture.preview(&format!(r"select=eq(n\,{frame}),scale='min(1280,iw)':'min(800,ih)':force_original_aspect_ratio=decrease")),"-frames:v","1","-update","1"]);
            run(c.arg(&path), stop, true)?;
            Ok(format!(
                "data:image/png;base64,{}",
                STANDARD.encode(fs::read(path).map_err(err)?)
            ))
        };
        return Ok(
            json!({"analysis":plan,"point":point,"fps":g.fps,"before":picture(true)?,"after":picture(false)?,"ssim":scores.iter().sum::<f64>()/scores.len() as f64,"frames":scores.len(),"mode":mode,"w":w,"h":h}),
        );
    }
    Err(last)
}
// The studio asks for one frame at a time by library ID. Original files
// stay on disk, including formats the WebView cannot decode directly.
pub fn poster(v: &Video, at: f64) -> Result<String> {
    if !at.is_finite() || at < 0. || at >= v.seconds {
        return Err("Sélection invalide".into());
    }
    still(
        v,
        at,
        "scale='min(iw,1920)':'min(ih,1080)':force_original_aspect_ratio=decrease",
        "2",
    )
}

pub fn thumbnail(v: &Video) -> Result<String> {
    index::thumbnail(v, || generate_thumbnail(v))
}
fn generate_thumbnail(v: &Video) -> Result<String> {
    still(
        v,
        v.seconds * 0.25,
        "scale=320:180:force_original_aspect_ratio=decrease",
        "4",
    )
}

fn still(v: &Video, at: f64, filter: &str, quality: &str) -> Result<String> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let dir = tempfile::tempdir().map_err(err)?;
    let dest = dir.path().join("frame.jpg");
    run(
        tool("ffmpeg")
            .args([
                "-nostdin",
                "-v",
                "error",
                "-ss",
                &at.to_string(),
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
                "-vf",
                &v.picture.preview(filter),
                "-frames:v",
                "1",
                "-update",
                "1",
                "-q:v",
                quality,
            ])
            .arg(&dest),
        &|| false,
        true,
    )?;
    Ok(format!(
        "data:image/jpeg;base64,{}",
        STANDARD.encode(fs::read(dest).map_err(err)?)
    ))
}
pub fn is_video(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "mp4"
            | "mkv"
            | "avi"
            | "mov"
            | "wmv"
            | "m4v"
            | "ts"
            | "mts"
            | "m2ts"
            | "webm"
            | "flv"
            | "mpg"
            | "mpeg"
            | "3gp"
            | "3g2"
            | "asf"
            | "vob"
            | "ogv"
    )
}
pub fn describe(v: &Video, id: usize, name: &str) -> Value {
    let recommended = !matches!(v.codec.as_str(), "hevc" | "vp9" | "av1")
        && v.size as f64 * 8. / v.seconds >= 2_500_000.;
    json!({"id":id,"cached":v.cached,"source":v.path,"name":name,"size":v.size,"codec":v.codec,"bitDepth":if v.picture.ten_bit{10}else{8},"transfer":v.picture.transfer,"hdr":v.picture.hdr(),"rotation":v.picture.rotation,"w":v.w,"h":v.h,"recommended":recommended,"seconds":v.seconds,"fps":v.fps,"tracks":v.tracks,"modified":v.modified.duration_since(SystemTime::UNIX_EPOCH).map(|d|d.as_nanos().to_string()).unwrap_or_default()})
}

// Source bits per pixel is a bounded complexity proxy, not a quality score.
pub(crate) fn work(v: &Video) -> f64 {
    let pixels = v.w as f64 * v.h as f64 * v.seconds * v.fps.max(1.);
    let density = (8. * v.size as f64 / pixels.max(1.)).clamp(0.01, 2.);
    pixels * (1. + 0.2 * density.sqrt()) * if v.picture.ten_bit { 1.25 } else { 1. }
}
