use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};

// The measured encode stays in the temp directory. WebViews only decode a bounded,
// silent H.264 proxy for each side, even when comparing HEVC or AV1.
pub fn clip(
    v: &Video,
    options: Option<&Options>,
    position: u8,
    seconds: u8,
    stop: &dyn Fn() -> bool,
) -> Result<Value> {
    clip_at(v, options, position, seconds, None, stop)
}
pub fn clip_at(
    v: &Video,
    options: Option<&Options>,
    position: u8,
    seconds: u8,
    at: Option<f64>,
    stop: &dyn Fn() -> bool,
) -> Result<Value> {
    if at.is_some_and(|point| !point.is_finite() || point < 0. || point >= v.seconds) {
        return Err("Sélection invalide".into());
    }
    if position > 100 || !matches!(seconds, 5 | 10 | 20) {
        return Err("Sélection invalide".into());
    }
    let length = v.seconds.min(seconds as f64);
    let offset = at
        .unwrap_or((v.seconds - length) * f64::from(position) / 100.)
        .min(v.seconds - length)
        .to_string();
    let dir = tempfile::tempdir().map_err(err)?;
    let sample = dir.path().join("clip.mkv");
    let proxy = dir.path().join("proxy.mp4");
    let mut info = json!({"seconds":length,"offset":offset});
    let mut display = tool("ffmpeg");
    display.args([
        "-nostdin",
        "-v",
        "error",
        "-protocol_whitelist",
        "file,pipe",
    ]);
    if let Some(o) = options.filter(|o| !o.remux()) {
        let plan = optimize::plan(v, o, None, stop, |_| {})?;
        let mut tuned = o.clone();
        tuned.quality = plan.quality;
        let mut encode = tool("ffmpeg");
        prepare(&mut encode, plan.mode);
        encode
            .args([
                "-nostdin",
                "-v",
                "error",
                "-ss",
                &offset,
                "-protocol_whitelist",
                "file,pipe",
                "-i",
            ])
            .arg(&v.path)
            .args([
                "-map",
                "0:v:0",
                "-t",
                &length.to_string(),
                "-fps_mode",
                "passthrough",
            ]);
        let g = tuned.geometry(v);
        filters(&mut encode, plan.mode, &g.filters, v.picture.ten_bit);
        encoder(
            &mut encode,
            plan.mode,
            &tuned,
            tuned.video_rate(v)?,
            &v.picture,
        );
        let start = Instant::now();
        run(encode.arg(&sample), stop, false)?;
        info["ms"] = json!(start.elapsed().as_millis());
        info["bytes"] = json!(sample.metadata().map_err(err)?.len());
        info["mode"] = json!(plan.mode);
        if !v.picture.hdr() && has_vmaf(stop) {
            let reference = if g.filters.is_empty() {
                "null"
            } else {
                &g.filters
            };
            let mut metric = tool("ffmpeg");
            metric.current_dir(dir.path()).args(["-v","error","-nostdin","-ss",&offset,"-protocol_whitelist","file,pipe","-i"]).arg(&v.path)
              .arg("-i").arg(&sample).args(["-filter_complex",&format!("[0:v]settb=AVTB,setpts=PTS-STARTPTS,{reference}[ref];[1:v]settb=AVTB,setpts=PTS-STARTPTS[dist];[dist][ref]libvmaf=shortest=1:log_fmt=json:log_path=scores.json:n_threads=2"),"-an","-t",&length.to_string(),"-f","null","-"]);
            if run(&mut metric, stop, false).is_ok()
                && let Ok(raw) = fs::read(dir.path().join("scores.json"))
                && let Ok(data) = serde_json::from_slice::<Value>(&raw)
            {
                info["vmaf"] = data["pooled_metrics"]["vmaf"]["mean"].clone();
            }
        }
        display.arg("-i").arg(&sample);
    } else {
        display.args(["-ss", &offset, "-i"]).arg(&v.path);
    }
    display.args(["-map","0:v:0","-map_metadata","-1","-map_chapters","-1","-t",&length.to_string(),"-vf",
        &v.picture.preview("scale='min(iw,1280)':'min(ih,720)':force_original_aspect_ratio=decrease:force_divisible_by=2"),
        "-c:v","libx264","-threads:v","3","-pix_fmt","yuv420p","-preset","veryfast","-crf","15","-maxrate","3600k","-bufsize","3M","-movflags","+faststart"]);
    if v.picture.hdr() {
        display.args([
            "-color_primaries",
            "bt709",
            "-colorspace",
            "bt709",
            "-color_trc",
            "bt709",
            "-color_range",
            "tv",
        ]);
    }
    run(display.arg(&proxy), stop, false)?;
    if proxy.metadata().map_err(err)?.len() > 12 * 1024 * 1024 {
        return Err("Extrait trop volumineux".into());
    }
    info["src"] = json!(format!(
        "data:video/mp4;base64,{}",
        STANDARD.encode(fs::read(proxy).map_err(err)?)
    ));
    Ok(info)
}

fn has_vmaf(stop: &dyn Fn() -> bool) -> bool {
    run(tool("ffmpeg").args(["-v", "error", "-filters"]), stop, true).is_ok_and(|list| {
        list.lines()
            .any(|line| line.split_whitespace().nth(1) == Some("libvmaf"))
    })
}
