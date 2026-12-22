use super::*;

// Compare decoded frames by presentation order. The same geometry is applied to
// the reference. Each invocation has an isolated log, including dual-GPU jobs.
pub(super) fn helper() -> Option<PathBuf> {
    let root = std::env::current_exe().ok()?.parent()?.to_owned();
    let name = format!("frametuck-vmaf-cuda{}", std::env::consts::EXE_SUFFIX);
    [root.join(&name), root.join("bin").join(name)]
        .into_iter()
        .find(|p| p.is_file())
}
pub(super) fn available() -> bool {
    helper().is_some()
}
pub(super) fn measure(
    v: &Video,
    o: &Options,
    dist: &Path,
    offset: Option<&str>,
    stop: &dyn Fn() -> bool,
) -> Result<(f64, &'static str)> {
    let device = &o.transform.vmaf_device;
    if device != "cpu" && (device == "cuda" || available()) {
        match execute(v, o, dist, offset, stop, true) {
            Ok(s) => return Ok((s, "CUDA")),
            Err(e) if device == "cuda" || stop() => return Err(format!("VMAF CUDA · {e}")),
            _ => {}
        }
    }
    execute(v, o, dist, offset, stop, false).map(|s| (s, "CPU"))
}
fn execute(
    v: &Video,
    o: &Options,
    dist: &Path,
    offset: Option<&str>,
    stop: &dyn Fn() -> bool,
    cuda: bool,
) -> Result<f64> {
    let dir = tempfile::tempdir().map_err(err)?;
    let mut c = tool("ffmpeg");
    c.current_dir(dir.path())
        .args(["-hide_banner", "-nostdin", "-v", "error", "-xerror"]);
    if let Some(at) = offset {
        c.args(["-ss", at]);
    }
    for path in [&v.path, dist] {
        c.args(["-threads", "2", "-protocol_whitelist", "file,pipe", "-i"])
            .arg(std::path::absolute(path).map_err(err)?);
    }
    let chain = o.geometry(v).filters;
    let reference = if chain.is_empty() { "null" } else { &chain };
    // Avoid repeatedly sampling the same phase of common GOPs.
    let stride = sampling(
        offset.is_some(),
        &o.transform.vmaf_mode,
        o.transform.replace,
    );
    if cuda {
        let g = o.geometry(v);
        if v.picture.ten_bit || !g.w.is_multiple_of(2) || !g.h.is_multiple_of(2) {
            return Err("SDR 8 bits".into());
        }
        let exe = helper().ok_or("Module absent")?;
        // Keep the immediate neighbours of each sampled frame for VMAF motion.
        let graph = format!(
            "[0:v]{reference},settb=1/1000,setpts=N*40,extractplanes=y[r];[1:v]settb=1/1000,setpts=N*40,extractplanes=y[d];[r][d]vstack=shortest=1,select='lte(mod(n+1,{stride}),2)'"
        );
        let mut ff = c
            .args([
                "-filter_complex_threads",
                "2",
                "-filter_complex",
                &graph,
                "-an",
                "-fps_mode",
                "passthrough",
                "-enc_time_base",
                "1:1000",
                "-threads",
                "1",
                "-f",
                "rawvideo",
                "-",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(err)?;
        let res = run(
            cmd(&exe.to_string_lossy())
                .args([
                    g.w.to_string(),
                    g.h.to_string(),
                    if stride == 1 { "1" } else { "3" }.into(),
                ])
                .stdin(ff.stdout.take().unwrap()),
            stop,
            false,
        );
        if res.is_err() {
            let _ = ff.kill();
        }
        let status = ff.wait().map_err(err)?;
        let raw = res?;
        let parts: Vec<_> = raw.split_whitespace().collect();
        if !status.success()
            || parts.len() != 3
            || parts[0] != "CUDA"
            || parts[1].parse::<usize>().unwrap_or_default() == 0
        {
            return Err("Flux incomplet".into());
        }
        return parts[2]
            .parse::<f64>()
            .ok()
            .filter(|s| (0.0..=100.0).contains(s))
            .ok_or_else(|| "Score invalide".into());
    }
    let filter = format!(
        "[0:v]{reference},settb=1/1000,setpts=N*40[r];[1:v]settb=1/1000,setpts=N*40[d];[d][r]libvmaf=shortest=1:n_threads=2:n_subsample={stride}:log_fmt=json:log_path=score.json"
    );
    c.args([
        "-filter_complex_threads",
        "2",
        "-filter_complex",
        &filter,
        "-an",
        "-f",
        "null",
        "-",
    ]);
    run(&mut c, stop, false)?;
    read_score(dir.path())
}
pub(super) fn read_score(dir: &Path) -> Result<f64> {
    let data: Value =
        serde_json::from_slice(&fs::read(dir.join("score.json")).map_err(err)?).map_err(err)?;
    data["pooled_metrics"]["vmaf"]["mean"]
        .as_f64()
        .filter(|s| s.is_finite() && (0.0..=100.0).contains(s))
        .ok_or_else(|| "VMAF indisponible".into())
}

pub(super) fn adjust(q: u32, score: f64, target: u32) -> u32 {
    let diff = score - target as f64;
    let step = (diff.abs() / 1.25).round().clamp(1., 5.) as u32;
    if diff < 0. {
        q.saturating_sub(step).max(16)
    } else {
        (q + step).min(36)
    }
}

#[test]
fn target_adjustment_is_bounded() {
    assert_eq!(adjust(27, 91.9, 92), 26);
    assert_eq!(adjust(27, 92., 92), 28);
    assert_eq!(adjust(16, 60., 92), 16);
    assert_eq!(adjust(36, 99., 92), 36);
}

fn sampling(clip: bool, mode: &str, replace: bool) -> usize {
    if !clip && (mode == "full" || replace) {
        1
    } else {
        5
    }
}
#[test]
fn verification_policy() {
    assert_eq!(sampling(false, "full", false), 1);
    assert_eq!(sampling(false, "fast", true), 1);
    assert_eq!(sampling(true, "full", false), 5);
    assert_eq!(sampling(false, "balanced", false), 5);
}
