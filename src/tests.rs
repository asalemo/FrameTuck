use super::*;
use std::fs;

// Keep exercising the automatic fallback without starting hardware encoders.
fn background_fallback(options: &mut Options) {
    if options.engine == "auto" && std::env::var_os("FRAMETUCK_BACKGROUND").is_some() {
        options.transform.unavailable = engines(&options.codec)
            .into_iter()
            .filter(|m| *m != "cpu")
            .collect();
        assert_eq!(options.modes().unwrap(), ["cpu"]);
    }
}

#[test]
fn job_lifecycle() {
    let guard = Job::begin().unwrap();
    assert!(Job::begin().is_err());
    pause(true).unwrap();
    assert_eq!(STATUS.load(SeqCst), 3);
    pause(false).unwrap();
    assert_eq!(STATUS.load(SeqCst), 1);
    cancel();
    assert!(pause(false).is_err());
    assert!(stopped());
    drop(guard);
    let _next = Job::begin().unwrap();
    assert!(!stopped());
}
#[cfg(windows)]
#[test]
#[ignore = "Requires both NVIDIA and AMD video hardware and the local sample pack"]
fn dual_decoder_benchmark() {
    let v = probe(std::path::Path::new("Essai/01 - Mouvement.mp4"), &|| false).unwrap();
    let mut o = Options {
        transform: Default::default(),
        speed: Speed::Standard,
        min_gain: 0,
        tracks: Default::default(),
        threshold: 0,
        codec: "hevc".into(),
        target: 0,
        engine: "auto".into(),
        quality: 27,
        limit: 0,
        format: "mp4".into(),
    };
    let rows = benchmark_decode(&v, &o, &|| false).unwrap();
    println!("{rows:?}");
    assert_eq!(rows.len(), 4);
    for (mode, decoder) in [("amf", "D3D11VA"), ("nvenc", "CUDA")] {
        for d in ["CPU", decoder] {
            assert!(rows.iter().any(|r| r["mode"] == mode
                && r["decoder"] == d
                && r["ms"].as_u64().unwrap_or_default() > 0));
        }
    }
    o.limit = 720;
    let resized = benchmark_decode(&v, &o, &|| false).unwrap();
    assert!(
        resized
            .iter()
            .any(|r| r["decoder"] == "CUDA + scale_cuda" && r["ms"].is_number())
    );
    o.transform.fps = 24;
    assert!(benchmark_decode(&v, &o, &|| false).is_err());
}
#[test]
fn invalid_options() {
    let mut o = Options {
        transform: Default::default(),
        speed: Speed::Standard,
        min_gain: 10,
        tracks: Default::default(),
        threshold: 0,
        codec: "hevc".into(),
        target: 0,
        engine: "auto".into(),
        quality: 24,
        limit: 720,
        format: "avi".into(),
    };
    assert!(o.modes().is_err());
    o.format = "mp4".into();
    o.engine = "bad".into();
    assert!(o.modes().is_err());
    o.engine = "cpu".into();
    o.min_gain = 91;
    assert!(o.modes().is_err());
    o.min_gain = 0;
    o.limit = 42;
    assert!(o.modes().is_err());
}
#[test]
fn batch() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let dir = root.join("Série 1");
    fs::create_dir(&dir).unwrap();
    let p = dir.join("été [1].mkv");
    assert!(
        cmd("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=1280x720:r=30:d=3",
                "-f",
                "lavfi",
                "-i",
                "sine=d=3",
                "-map",
                "0:v",
                "-map",
                "1:a",
                "-map",
                "1:a",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-crf",
                "8",
                "-c:a",
                "aac"
            ])
            .arg(&p)
            .status()
            .unwrap()
            .success()
    );
    let before = fs::read(&p).unwrap();
    fs::write(root.join("bad.mp4"), "invalid").unwrap();
    let mut events = vec![];
    let videos = scan(root, true, &|| false, |e| events.push(e)).unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(videos.len(), 1);
    let v = &videos[0];
    let mut o = Options {
        transform: Default::default(),
        speed: Speed::Standard,
        min_gain: 10,
        tracks: Default::default(),
        threshold: 0,
        codec: "hevc".into(),
        target: 0,
        engine: "cpu".into(),
        quality: 24,
        limit: 720,
        format: "mp4".into(),
    };
    assert!(
        media::thumbnail(v)
            .unwrap()
            .starts_with("data:image/jpeg;base64,/9j")
    );
    let preview = compare(v, &o, &|| false).unwrap();
    assert!(preview["ssim"].as_f64().unwrap() > 0.5);
    assert!(
        preview["before"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,")
    );
    assert_ne!(preview["before"], preview["after"]);
    assert!(!root.join(OUTPUT).exists());
    let ticks = std::cell::Cell::new(0);
    let cancelled = convert(
        root,
        v,
        &o,
        None,
        &|| {
            ticks.set(ticks.get() + 1);
            ticks.get() > 3
        },
        |_, _| {},
    );
    assert_eq!(cancelled.unwrap_err(), "Arrêté");
    let output = root.join(OUTPUT).join("Série 1");
    assert_eq!(fs::read_dir(&output).unwrap().count(), 0);
    let mut cases = vec![("cpu", "mp4"), ("auto", "mkv")];
    if std::env::var_os("TEST_GPU").is_some() {
        cases.extend([("nvenc", "mkv"), ("amf", "mp4")])
    }
    for (engine, format) in cases {
        o.engine = engine.into();
        o.format = format.into();
        background_fallback(&mut o);
        let result = convert(root, v, &o, None, &|| false, |_, _| {}).unwrap();
        println!("{engine} {format}: {result}");
        assert_eq!(result["state"], "Terminé");
        assert_eq!(
            convert(root, v, &o, None, &|| false, |_, _| {}).unwrap()["state"],
            "Déjà présent"
        );
    }
    assert_eq!(scan(root, true, &|| false, |_| {}).unwrap().len(), 1);
    if std::env::var_os("TEST_GPU").is_some() {
        o.engine = "dual".into();
        o.format = "mkv".into();
        let other = root.join("nouveau.mkv");
        fs::copy(&p, &other).unwrap();
        let other = probe(&other, &|| false).unwrap();
        std::thread::scope(|scope| {
            let nv = scope.spawn(|| convert(root, v, &o, Some("nvenc"), &|| false, |_, _| {}));
            let amd = scope.spawn(|| convert(root, &other, &o, Some("amf"), &|| false, |_, _| {}));
            assert_eq!(nv.join().unwrap().unwrap()["mode"], "nvenc");
            assert_eq!(amd.join().unwrap().unwrap()["mode"], "amf");
        });
    }
    assert_eq!(before, fs::read(&p).unwrap());
    fs::write(p, "changed").unwrap();
    assert!(convert(root, v, &o, None, &|| false, |_, _| {}).is_err());
}
#[test]
fn formats_and_limits() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    let p = root.join("sample.mp4");
    assert!(
        cmd("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=640x360:r=24:d=4",
                "-f",
                "lavfi",
                "-i",
                "sine=d=4",
                "-c:a",
                "aac",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-crf",
                "4"
            ])
            .arg(&p)
            .status()
            .unwrap()
            .success()
    );
    let v = probe(&p, &|| false).unwrap();
    let mut cases = vec![
        ("h264", "cpu", 0),
        ("av1", "cpu", 0),
        ("h264", "cpu", 1),
        ("hevc", "cpu", 1),
        ("av1", "auto", 1),
    ];
    if std::env::var_os("TEST_GPU").is_some() {
        for engine in ["amf", "nvenc"] {
            cases.extend([
                ("h264", engine, 0),
                ("h264", engine, 1),
                ("hevc", engine, 1),
            ])
        }
    }
    for (codec, engine, target) in cases {
        let mut opt = Options {
            transform: Default::default(),
            speed: Speed::Standard,
            min_gain: 10,
            tracks: Default::default(),
            threshold: 0,
            codec: codec.into(),
            engine: engine.into(),
            target,
            format: "mp4".into(),
            quality: 26,
            limit: 0,
        };
        background_fallback(&mut opt);
        let result = convert(root, &v, &opt, None, &|| false, |_, _| {});
        println!("{codec}/{engine}/{target}: {result:?}");
        assert_eq!(result.unwrap()["state"], "Terminé");
        let saved = fs::read_dir(root.join(OUTPUT))
            .unwrap()
            .filter_map(|item| item.ok())
            .find(|e| {
                let f = e.file_name().to_string_lossy().to_string();
                f.contains(&format!(".{engine}."))
                    && f.contains(if target == 0 { ".q26." } else { ".1MiB." })
                    && if codec == "hevc" {
                        !f.contains(".av1.") && !f.contains(".h264.")
                    } else {
                        f.contains(&format!(".{codec}."))
                    }
            })
            .unwrap();
        let out = probe(&saved.path(), &|| false).unwrap();
        assert_eq!(out.codec, codec);
        if target > 0 {
            assert!(out.size <= 1_048_576)
        }
    }
    let mut long = v.clone();
    long.seconds = 7200.;
    let opt = Options {
        transform: Default::default(),
        speed: Speed::Standard,
        min_gain: 10,
        tracks: Default::default(),
        threshold: 0,
        codec: "av1".into(),
        engine: "auto".into(),
        target: 1,
        format: "mkv".into(),
        quality: 22,
        limit: 0,
    };
    assert!(
        convert(root, &long, &opt, None, &|| false, |_, _| {})
            .unwrap_err()
            .contains("Plafond")
    );
}
#[test]
fn optimization_and_preview_are_bounded() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let src = root.join("long.mkv");
    assert!(
        cmd("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=480x270:r=24:d=16",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-crf",
                "4"
            ])
            .arg(&src)
            .status()
            .unwrap()
            .success()
    );
    let v = probe(&src, &|| false).unwrap();
    let mut opt = Options {
        transform: Default::default(),
        speed: Speed::Standard,
        min_gain: 10,
        tracks: Default::default(),
        codec: "h264".into(),
        engine: "cpu".into(),
        target: 0,
        quality: 22,
        threshold: 90,
        limit: 0,
        format: "mkv".into(),
    };
    assert!(estimate(&v, &opt, None, &|| true, |_, _| {}).is_err());
    let p = estimate(&v, &opt, None, &|| false, |_, _| {}).unwrap();
    println!("Plan: {p}");
    assert_eq!(p["segments"], 3);
    assert_eq!(p["state"], "Conseillé");
    assert!(p["expectedSaving"].as_u64().unwrap() > 0);
    assert_eq!(
        estimate(&v, &opt, None, &|| false, |_, _| panic!("cache miss")).unwrap(),
        p
    );
    assert!(!root.join(OUTPUT).exists());
    let preview = compare(&v, &opt, &|| false).unwrap();
    assert_eq!(preview["analysis"], p);
    let result = convert(root, &v, &opt, None, &|| false, |_, _| {}).unwrap();
    assert_eq!(result["state"], "Terminé");
    assert_eq!(result["quality"], p["quality"]);
    opt.quality = 36;
    opt.threshold = 99;
    let skip = convert(root, &v, &opt, None, &|| false, |_, _| {}).unwrap();
    println!("Skip: {skip}");
    assert_eq!(skip["state"], "SSIM insuffisant");
    assert_eq!(fs::read_dir(root.join(OUTPUT)).unwrap().count(), 1);
    opt.target = 1;
    assert!(opt.modes().is_err());
    fs::write(src, b"changed").unwrap();
    opt.target = 0;
    assert!(estimate(&v, &opt, None, &|| false, |_, _| {}).is_err())
}
#[test]
fn track_selection_remux_and_export() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let subs = root.join("text.srt");
    fs::write(&subs, "1\n00:00:00,100 --> 00:00:01,000\nBonjour\n").unwrap();
    let src = root.join("bilingual.mkv");
    assert!(
        cmd("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=640x360:d=3",
                "-f",
                "lavfi",
                "-i",
                "sine=d=3",
                "-i"
            ])
            .arg(subs)
            .args([
                "-map",
                "0:v",
                "-map",
                "1:a",
                "-map",
                "1:a",
                "-map",
                "2:s",
                "-map",
                "2:s",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-crf",
                "3",
                "-c:a",
                "aac",
                "-c:s",
                "srt",
                "-metadata:s:a:0",
                "language=fra",
                "-metadata:s:a:1",
                "language=eng",
                "-disposition:s:0",
                "0",
                "-disposition:s:1",
                "forced"
            ])
            .arg(&src)
            .status()
            .unwrap()
            .success()
    );
    let v = probe(&src, &|| false).unwrap();
    assert!(
        fs::read_to_string(extract_track(root, &v, 3, None, &|| false).unwrap())
            .unwrap()
            .contains("Bonjour")
    );
    assert!(extract_track(root, &v, 3, None, &|| false).is_err());
    assert!(
        extract_track(root, &v, 1, None, &|| false)
            .unwrap()
            .ends_with(".mka")
    );
    assert!(extract_track(root, &v, 0, None, &|| false).is_err());
    for (audio, sound, subtitles, format) in [
        ("first", "aac128", "forced", "mp4"),
        ("none", "copy", "none", "mkv"),
        ("all", "copy", "all", "mkv"),
    ] {
        let opts:Options=serde_json::from_value(json!({"engine":"cpu","codec":"h264","quality":23,"limit":0,"target":0,"format":format, "tracks":{"audio":audio,"sound":sound,"subtitles":subtitles}})).unwrap();
        let audit = &opts.impact(&v, 0)["audit"];
        if format == "mp4" {
            assert_eq!(audit["tracks"][0]["action"], "changed");
            assert_eq!(audit["tracks"][1]["before"]["language"], "eng");
            assert_eq!(audit["tracks"][1]["action"], "removed");
            assert_eq!(audit["tracks"][2]["action"], "removed");
            assert_eq!(audit["tracks"][3]["after"]["codec"], "mov_text");
            assert_eq!(audit["risk"], true);
        }
        let result = convert(root, &v, &opts, None, &|| false, |_, _| {}).unwrap();
        assert_eq!(result["state"], "Terminé");
    }
    let file = fs::read_dir(root.join(OUTPUT))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|s| s == "mp4"))
        .unwrap();
    let out = cmd("ffprobe")
        .args(["-v", "error", "-show_streams", "-of", "json"])
        .arg(file)
        .output()
        .unwrap();
    let streams: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(streams["streams"].as_array().unwrap().len(), 3);
    assert_eq!(streams["streams"][1]["tags"]["language"], "fra");
    assert_eq!(streams["streams"][1]["channels"], 2);
    assert_eq!(streams["streams"][2]["codec_name"], "mov_text");
}

#[test]
fn nested_library_and_bursts_keep_stable_ids() {
    use std::collections::HashSet;
    use std::time::{Duration, Instant};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let sample = root.join("first.mp4");
    assert!(
        cmd("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=160x90:r=10:d=0.5",
                "-c:v",
                "libx264"
            ])
            .arg(&sample)
            .status()
            .unwrap()
            .success()
    );
    let original = fs::read(&sample).unwrap();
    let mut watch = watch::Watch::begin(root, true, || false).unwrap();
    for series in 0..4 {
        let sub = root.join(format!("Série {series}"));
        fs::create_dir_all(sub.join(OUTPUT)).unwrap();
        fs::copy(&sample, sub.join(OUTPUT).join("ignore.mp4")).unwrap();
        for n in 0..13 {
            fs::copy(&sample, sub.join(format!("clip {n}.MP4"))).unwrap();
        }
    }
    fs::write(root.join("invalid.avi"), b"broken").unwrap();
    fs::write(root.join("unrelated.txt"), b"other").unwrap();
    let mut events = vec![];
    let full = scan(root, true, &|| false, |e| events.push(e)).unwrap();
    assert_eq!((full.len(), events.len()), (53, 54));
    let mut names = HashSet::new();
    for e in events.iter().filter(|e| e["error"].is_null()) {
        let file = root.join(e["name"].as_str().unwrap());
        assert!(names.insert(file.clone()));
        assert_eq!(full[e["id"].as_u64().unwrap() as usize].path, file);
    }
    let mut videos = vec![probe(&sample, &|| false).unwrap()];
    let t = Instant::now();
    for (i, len) in [0, 25, 25, 3, 0].into_iter().enumerate() {
        let events = watch
            .poll(
                root,
                &mut videos,
                t + Duration::from_secs(i as u64 * 30),
                &|| false,
            )
            .unwrap();
        assert_eq!(events.len(), len);
        for e in events.iter().filter(|e| e["error"].is_null()) {
            assert_eq!(
                videos[e["id"].as_u64().unwrap() as usize].path,
                root.join(e["name"].as_str().unwrap())
            );
        }
    }
    assert_eq!(videos.len(), full.len());
    for v in videos {
        assert!(names.remove(&v.path));
        assert_eq!(fs::read(v.path).unwrap(), original);
    }
    assert!(names.is_empty());
    assert!(
        scan(root, true, &|| true, |_| panic!(
            "cancelled scan emitted results"
        ))
        .unwrap()
        .is_empty()
    );
}
#[test]
fn explicit_selection_and_conversion_policies() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let a = root.join("été [A].mp4");
    let b = root.join("b.mp4");
    assert!(
        cmd("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=s=160x90:r=15:d=1",
                "-c:v",
                "libx264"
            ])
            .arg(&a)
            .status()
            .unwrap()
            .success()
    );
    fs::copy(&a, &b).unwrap();
    fs::write(root.join("other.mp4"), b"broken").unwrap();
    let bytes = fs::read(&a).unwrap();
    let mut events = vec![];
    let (library, files) =
        source::load(vec![a.clone()], false, true, &|| false, |e| events.push(e)).unwrap();
    assert!(files && !library.watchable);
    assert_eq!(library.root, root);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["name"], "été [A].mp4");
    assert_eq!(library.videos.len(), 1);
    let (two, _) =
        source::load(vec![a.clone(), b, a.clone()], true, true, &|| false, |_| {}).unwrap();
    assert_eq!(two.videos.len(), 2);
    assert!(source::load(vec![root.to_owned()], true, true, &|| false, |_| {}).is_err());
    assert!(
        source::load(
            vec![a.clone(), root.join("sub/b.mp4")],
            true,
            true,
            &|| false,
            |_| {}
        )
        .is_err()
    );
    let mut opts:Options=serde_json::from_value(json!({"engine":"cpu","codec":"hevc","quality":21,"limit":1440,"target":0,"format":"mkv","speed":"fast","minGain":75})).unwrap();
    let v = &library.videos[0];
    let full = |opts: &Options| convert(root, v, opts, None, &|| false, |_, _| {}).unwrap();
    assert_eq!(full(&opts)["state"], "Gain insuffisant");
    opts.min_gain = -1;
    let prediction = estimate(v, &opts, None, &|| false, |_, _| {}).unwrap();
    assert_eq!(prediction["accepted"], true);
    let result = full(&opts);
    assert_eq!(result["state"], "Terminé");
    assert!(result["saved"].as_i64().unwrap() < 0);
    assert_eq!(full(&opts)["state"], "Déjà présent");
    opts.speed = Speed::Thorough;
    assert_eq!(full(&opts)["state"], "Terminé");
    assert_eq!(fs::read(a).unwrap(), bytes);
    assert_eq!(fs::read_dir(root.join(OUTPUT)).unwrap().count(), 2);
    let generated = fs::read_dir(root.join(OUTPUT))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert!(source::load(vec![generated], true, true, &|| false, |_| {}).is_err());
}
#[test]
fn profile_defaults_and_speed_presets() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.join("sample.mp4");
    assert!(
        cmd("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=640x360:r=25:d=1",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-crf",
                "3"
            ])
            .arg(&path)
            .status()
            .unwrap()
            .success()
    );
    let v = probe(&path, &|| false).unwrap();
    let legacy =
        json!({"engine":"cpu","codec":"h264","quality":23,"limit":0,"target":0,"format":"mp4"});
    let mut opts: Options = serde_json::from_value(legacy.clone()).unwrap();
    assert_eq!((opts.speed, opts.min_gain), (Speed::Standard, 10));
    let mut invalid = legacy;
    invalid["speed"] = json!("turbo");
    assert!(serde_json::from_value::<Options>(invalid).is_err());
    let mut modes = vec![("cpu", "h264"), ("cpu", "av1")];
    if std::env::var_os("TEST_GPU").is_some() {
        modes.extend([
            ("nvenc", "h264"),
            ("amf", "h264"),
            ("amf", "hevc"),
            ("nvenc", "hevc"),
        ]);
    }
    opts.min_gain = -1;
    for (mode, codec) in modes {
        opts.engine = mode.into();
        opts.codec = codec.into();
        for speed in [Speed::Fast, Speed::Thorough] {
            opts.speed = speed;
            let file = convert(root, &v, &opts, None, &|| false, |_, _| {}).unwrap();
            assert_eq!(file["state"], "Terminé", "{mode} {codec} {speed:?}");
        }
    }
}
#[test]
fn depth_and_custom_output() {
    use std::time::{Duration, Instant};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let sub = root.join("Série");
    fs::create_dir(&sub).unwrap();
    let a = root.join("input.mp4");
    assert!(
        cmd("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=640x360:r=30:d=3",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-crf",
                "3"
            ])
            .arg(&a)
            .status()
            .unwrap()
            .success()
    );
    let original = fs::read(&a).unwrap();
    let mut watch = watch::Watch::begin(root, false, || false).unwrap();
    let b = sub.join("other.mp4");
    fs::copy(&a, &b).unwrap();
    let now = Instant::now();
    for dt in [0, 31] {
        assert!(
            watch
                .poll(root, &mut vec![], now + Duration::from_secs(dt), &|| false)
                .unwrap()
                .is_empty()
        )
    }
    assert_eq!(scan(root, false, &|| false, |_| {}).unwrap().len(), 1);
    assert_eq!(scan(root, true, &|| false, |_| {}).unwrap().len(), 2);
    let output = tempfile::tempdir().unwrap();
    let v = probe(&b, &|| false).unwrap();
    let mut opts:Options=serde_json::from_value(json!({"engine":"cpu","codec":"h264","quality":23,"limit":0,"target":0,"format":"mp4","transform":{"output":output.path(),"fps":15,"crop":"1:1"}})).unwrap();
    let impact = opts.impact(&v, 0);
    assert_eq!(impact["w"], 360);
    let sample = compare(&v, &opts, &|| false).unwrap();
    assert!(sample["ssim"].as_f64().unwrap() > 0.7);
    assert_eq!(sample["fps"], 15.0);
    assert_eq!(sample["w"], sample["h"]);
    assert!(!output.path().join(OUTPUT).exists());
    let result = convert(root, &v, &opts, None, &|| false, |_, _| {}).unwrap();
    assert_eq!(result["state"], "Terminé");
    let file = fs::read_dir(output.path().join(OUTPUT).join("Série"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let result = probe(&file, &|| false).unwrap();
    assert_eq!((result.w, result.h, result.fps), (360, 360, 15.));
    assert!(!root.join(OUTPUT).exists());
    assert_eq!(fs::read(b).unwrap(), original);
    opts.transform.fps = 60;
    assert_eq!(opts.impact(&v, 0)["fps"], 30.);
    opts.transform.crop = "bad".into();
    assert!(opts.modes().is_err());
    assert!(output_dir(root, Some(&a)).is_err());
}
#[test]
fn exact_mp4_and_decimal_cap() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let a = root.join("input.mp4");
    assert!(
        cmd("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=960x540:r=30:d=5",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-crf",
                "4"
            ])
            .arg(&a)
            .status()
            .unwrap()
            .success()
    );
    let v = probe(&a, &|| false).unwrap();
    let mut opts:Options=serde_json::from_value(json!({"engine":"cpu","codec":"h264","quality":23,"limit":0,"target":1,"format":"mp4","transform":{"exact":true,"decimal":true}})).unwrap();
    let result = convert(root, &v, &opts, None, &|| false, |_, _| {}).unwrap();
    assert_eq!(result["state"], "Terminé");
    let file = fs::read_dir(root.join(OUTPUT))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(file.metadata().unwrap().len(), 1_000_000);
    assert!(
        cmd("ffmpeg")
            .args(["-v", "error", "-xerror", "-i"])
            .arg(file)
            .args(["-f", "null", "-"])
            .status()
            .unwrap()
            .success()
    );
    opts.format = "mkv".into();
    assert!(opts.modes().is_err());
    opts.format = "mp4".into();
    opts.target = 100;
    assert!(opts.impact(&v, 0)["error"].is_string());
    opts.transform.exact = false;
    opts.target = 1;
    let result = convert(root, &v, &opts, None, &|| false, |_, _| {}).unwrap();
    assert_eq!(result["state"], "Terminé");
    assert!(v.size - result["saved"].as_u64().unwrap() <= 1_000_000);
}

fn fixture_clip(dir: &std::path::Path) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let path = dir.join("été dupliqué.mp4");
    assert!(
        cmd("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=320x180:r=15:d=6",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-crf",
                "8"
            ])
            .arg(&path)
            .status()
            .unwrap()
            .success()
    );
    path
}
#[test]
fn mixed_roots_share_output_without_collisions() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let a = root.join("one/Photos");
    let b = root.join("two/Photos");
    let source = fixture_clip(&a);
    let sibling = fixture_clip(&b);
    let before = fs::read(&source).unwrap();
    let custom = root.join("copies");
    fs::create_dir(&custom).unwrap();
    let mut events = vec![];
    let (library, files) = source::load(
        vec![a.clone(), source.clone(), b.clone(), a.clone()],
        false,
        true,
        &|| false,
        |e| events.push(e),
    )
    .unwrap();
    assert!(!files && !library.watchable);
    assert_eq!(library.videos.len(), 2);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["id"], 0);
    assert_eq!(events[1]["id"], 1);
    assert_eq!(events[0]["explicit"], true);
    assert_ne!(events[0]["name"], events[1]["name"]);
    assert!(system::free(&custom).unwrap() > 0);
    let opts:Options=serde_json::from_value(json!({"engine":"cpu","codec":"h264","quality":24,"limit":0,"target":0,"format":"mp4","minGain":-1,"transform":{"threads":2,"workers":2,"output":custom}})).unwrap();
    std::thread::scope(|scope| {
        for v in &library.videos {
            let (o, base) = (&opts, &library.root);
            scope.spawn(move || {
                assert_eq!(
                    convert(base, v, o, None, &|| false, |_, _| {}).unwrap()["state"],
                    "Terminé"
                )
            });
        }
    });
    let count = walkdir::WalkDir::new(custom.join(OUTPUT))
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .count();
    assert_eq!(count, 2);
    for v in &library.videos {
        assert_eq!(
            convert(&library.root, v, &opts, None, &|| false, |_, _| {}).unwrap()["state"],
            "Déjà présent"
        );
    }
    assert_eq!(fs::read(&source).unwrap(), before);
    let (files_only, mode) =
        source::load(vec![source, sibling], true, true, &|| false, |_| {}).unwrap();
    assert!(mode && !files_only.watchable);
    assert_eq!(files_only.videos.len(), 2);
}
#[test]
fn real_previews_decode_and_leave_no_outputs() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let source = fixture_clip(root);
    let v = probe(&source, &|| false).unwrap();
    let mut opts:Options=serde_json::from_value(json!({"engine":"cpu","codec":"h264","quality":25,"limit":0,"target":0,"format":"mkv","transform":{"threads":1,"crop":"1:1","fps":12}})).unwrap();
    assert!(
        poster(&v, 3.125)
            .unwrap()
            .starts_with("data:image/jpeg;base64,")
    );
    assert!(poster(&v, f64::NAN).is_err());
    assert!(poster(&v, v.seconds + 1.).is_err());
    let offset_clip = media::clip_at(&v, None, 0, 5, Some(0.625), &|| false).unwrap();
    assert_eq!(offset_clip["offset"], "0.625");
    assert!(media::clip(&v, None, 101, 5, &|| false).is_err());
    assert!(media::clip(&v, None, 20, 255, &|| false).is_err());
    assert!(media::clip(&v, None, 20, 5, &|| true).is_err());
    for (i, preset) in [None, Some(&opts)].into_iter().enumerate() {
        let result = media::clip(&v, preset, 100, 5, &|| false).unwrap();
        assert_eq!(result["offset"], "1");
        if i == 1 {
            assert!(result["bytes"].as_u64().unwrap() > 0);
            if std::env::var_os("TEST_VMAF").is_some() {
                assert!(result["vmaf"].as_f64().unwrap().is_finite());
                println!("VMAF {}", result["vmaf"]);
            }
        }
        let raw = result["src"]
            .as_str()
            .unwrap()
            .strip_prefix("data:video/mp4;base64,")
            .unwrap();
        let file = root.join(format!("proxy-{i}.mp4"));
        fs::write(&file, STANDARD.decode(raw).unwrap()).unwrap();
        let out = probe(&file, &|| false).unwrap();
        assert_eq!(out.codec, "h264");
        assert!((out.seconds - 5.).abs() < 0.2);
        assert_eq!(out.w, if i == 0 { 320 } else { 180 });
        assert!(
            cmd("ffmpeg")
                .args(["-v", "error", "-xerror", "-i"])
                .arg(&file)
                .args(["-f", "null", "-"])
                .status()
                .unwrap()
                .success()
        );
    }
    assert!(!root.join(OUTPUT).exists());
    opts.transform.workers = 5;
    assert!(opts.modes().is_err());
    opts.transform.workers = 4;
    opts.transform.threads = 65;
    assert!(opts.modes().is_err());
}
#[test]
fn hardware_paths_and_fallback() {
    for codec in ["h264", "hevc", "av1"] {
        let opt: Options = serde_json::from_value(
            json!({"engine":"auto","codec":codec,"quality":24,"limit":0,"target":0,"format":"mp4"}),
        )
        .unwrap();
        assert_eq!(opt.modes().unwrap().last(), Some(&"cpu"));
        let mut fallback = opt.clone();
        fallback.transform.unavailable =
            engines(codec).into_iter().filter(|m| *m != "cpu").collect();
        assert_eq!(fallback.modes().unwrap(), vec!["cpu"]);
        if cfg!(windows) {
            assert!(opt.modes().unwrap().contains(&"qsv"));
        }
    }
    assert!(system::finish(false).is_err());
}
#[test]
fn replacing_a_conversion_requires_a_recoverable_original() {
    let dir = tempfile::tempdir().unwrap();
    let source = fixture_clip(dir.path());
    let original = fs::read(&source).unwrap();
    let v = probe(&source, &|| false).unwrap();
    let mut opts:Options=serde_json::from_value(json!({"engine":"cpu","codec":"h264","format":"mp4","target":0,"limit":0,"quality":28,"minGain":5,"transform":{"replace":true}})).unwrap();
    assert!(
        !opts.transform.replace,
        "a profile must never enable replacement"
    );
    opts.transform.replace = true;
    let result = convert(dir.path(), &v, &opts, None, &|| false, |_, _| {}).unwrap();
    assert_eq!(result["state"], "Terminé");
    assert!(
        source.metadata().unwrap().len() < v.size,
        "the checked conversion must take the source path"
    );
    let backup = result["replacement"]["backup"]
        .as_str()
        .expect("backup receipt");
    assert_eq!(fs::read(backup).unwrap(), original);
    let receipt: replacement::Receipt =
        serde_json::from_value(result["replacement"].clone()).unwrap();
    let recovered = replacement::recover(receipt.location().unwrap(), &|| false).unwrap();
    assert_eq!(recovered.source, source);
    let encoded = fs::read(&source).unwrap();
    let restored = recovered.restore(&|| false).unwrap();
    assert_eq!(fs::read(&source).unwrap(), original);
    assert_eq!(fs::read(restored).unwrap(), encoded);
    assert!(receipt.restore(&|| false).is_err());
}
#[test]
fn replacing_changes_container_but_never_overwrites_a_neighbor() {
    let dir = tempfile::tempdir().unwrap();
    let src = fixture_clip(dir.path());
    let original = fs::read(&src).unwrap();
    let v = probe(&src, &|| false).unwrap();
    let mut opts: Options = serde_json::from_value(
        json!({"engine":"cpu","codec":"h264","format":"mkv","target":0,"limit":0,"quality":28}),
    )
    .unwrap();
    opts.transform.replace = true;
    let dest = src.with_extension("mkv");
    let run = |opts: &Options| convert(dir.path(), &v, opts, None, &|| false, |_, _| {});
    fs::write(&dest, b"neighbor").unwrap();
    assert!(run(&opts).is_err());
    assert_eq!(fs::read(&src).unwrap(), original);
    assert_eq!(fs::read(&dest).unwrap(), b"neighbor");
    fs::remove_file(&dest).unwrap();
    opts.transform.output = Some(dir.path().into());
    assert!(run(&opts).is_err());
    opts.transform.output = None;
    assert!(replacement::preflight(dir.path(), std::slice::from_ref(&v), &[0, 0], &opts).is_err());
    let out = run(&opts).unwrap();
    let receipt: replacement::Receipt = serde_json::from_value(out["replacement"].clone()).unwrap();
    assert!(!src.exists());
    assert_eq!(fs::read(&receipt.backup).unwrap(), original);
    let encoded = fs::read(&dest).unwrap();
    assert_eq!(scan(dir.path(), true, &|| false, |_| {}).unwrap().len(), 1);
    fs::write(&src, b"new unrelated file").unwrap();
    assert!(receipt.restore(&|| false).is_err());
    assert_eq!(fs::read(&src).unwrap(), b"new unrelated file");
    fs::remove_file(&src).unwrap();
    assert!(receipt.restore(&|| true).is_err());
    fs::write(&dest, b"modified").unwrap();
    assert!(receipt.restore(&|| false).is_err());
    assert_eq!(fs::read(&dest).unwrap(), b"modified");
    fs::write(&dest, &encoded).unwrap();
    fs::write(&receipt.backup, b"changed backup").unwrap();
    assert!(receipt.restore(&|| false).is_err());
    fs::write(&receipt.backup, &original).unwrap();
    let retained = receipt.restore(&|| false).unwrap();
    assert_eq!(fs::read(&src).unwrap(), original);
    assert!(!dest.exists());
    assert_eq!(fs::read(retained).unwrap(), encoded);
}
#[test]
fn replacing_aborts_on_cancel_or_source_change() {
    let dir = tempfile::tempdir().unwrap();
    let src = fixture_clip(dir.path());
    let v = probe(&src, &|| false).unwrap();
    let before = fs::read(&src).unwrap();
    let mut opts: Options = serde_json::from_value(
        json!({"engine":"cpu","codec":"h264","format":"mp4","target":0,"limit":0,"quality":28}),
    )
    .unwrap();
    opts.transform.replace = true;
    let cancel = std::cell::Cell::new(false);
    let result = convert(dir.path(), &v, &opts, None, &|| cancel.get(), |phase, _| {
        if phase == "Vérification · CPU" {
            cancel.set(true)
        }
    });
    assert!(result.is_err() && cancel.get());
    assert_eq!(fs::read(&src).unwrap(), before);
    assert!(!dir.path().join(OUTPUT).exists());
    let result = convert(dir.path(), &v, &opts, None, &|| false, |phase, _| {
        if phase == "Vérification · CPU" {
            fs::write(&src, b"source edited").unwrap()
        }
    });
    assert!(result.is_err());
    assert_eq!(fs::read(&src).unwrap(), b"source edited");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}
#[test]
fn replacing_never_keeps_a_larger_video_even_in_conversion_mode() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("small.MP4");
    assert!(
        cmd("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=320x180:r=15:d=3",
                "-c:v",
                "libx264",
                "-crf",
                "48"
            ])
            .arg(&path)
            .status()
            .unwrap()
            .success()
    );
    let v = probe(&path, &|| false).unwrap();
    let bytes = fs::read(&path).unwrap();
    let mut opts:Options=serde_json::from_value(json!({"engine":"cpu","codec":"h264","format":"mp4","target":0,"limit":0,"quality":16,"minGain":-1,"speed":"fast"})).unwrap();
    opts.transform.replace = true;
    let result = convert(dir.path(), &v, &opts, None, &|| false, |_, _| {}).unwrap();
    assert_eq!(result["state"], "Aucun gain");
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert!(!dir.path().join(OUTPUT).exists());
}
#[test]
fn trash_checks_both_files_and_never_falls_back_to_deletion() {
    let dir = tempfile::tempdir().unwrap();
    let src = fixture_clip(dir.path());
    let v = probe(&src, &|| false).unwrap();
    let mut opts: Options = serde_json::from_value(
        json!({"engine":"cpu","codec":"h264","format":"mp4","target":0,"limit":0,"quality":28}),
    )
    .unwrap();
    opts.transform.replace = true;
    let out = convert(dir.path(), &v, &opts, None, &|| false, |_, _| {}).unwrap();
    let r: replacement::Receipt = serde_json::from_value(out["replacement"].clone()).unwrap();
    assert_eq!(r.inspect()["original"], v.size);
    let bytes = fs::read(&src).unwrap();
    assert!(r.trash(&|| true, |_| panic!()).is_err());
    assert!(r.trash(&|| false, |_| Err("unavailable".into())).is_err());
    assert!(r.backup.exists());
    fs::write(&src, b"tampered").unwrap();
    assert!(r.trash(&|| false, |_| panic!()).is_err());
    fs::write(&src, &bytes).unwrap();
    let bin = dir.path().join("mock-bin");
    r.trash(&|| false, |p| fs::rename(p, &bin).map_err(err))
        .unwrap();
    assert_eq!(fs::read(&src).unwrap(), bytes);
    assert_eq!(bin.metadata().unwrap().len(), v.size);
    assert_eq!(r.inspect()["missing"], true);
}
#[test]
fn recommendations_return_real_timing_and_repeatable_offsets() {
    let dir = tempfile::tempdir().unwrap();
    let v = probe(&fixture_clip(dir.path()), &|| false).unwrap();
    let signal = scene_signal(&v, &|| false).unwrap();
    assert!(signal["motion"].as_f64().unwrap() > 0.);
    assert!(signal["light"].as_f64().unwrap() > 0.);
    assert!(scene_signal(&v, &|| true).is_err());
    let mut at = vec![];
    for q in [21, 29] {
        let o: Options = serde_json::from_value(
            json!({"engine":"cpu","codec":"h264","format":"mp4","target":0,"limit":0,"quality":q}),
        )
        .unwrap();
        let data = estimate(&v, &o, None, &|| false, |_, _| {}).unwrap();
        assert!(data["elapsed"].as_f64().unwrap() > 0.);
        let samples = data["samples"].as_array().unwrap();
        assert_eq!(samples.len(), 2);
        at.push(samples.iter().map(|s| s["at"].clone()).collect::<Vec<_>>());
        let worst = samples
            .iter()
            .min_by(|a, b| {
                a["score"]
                    .as_f64()
                    .unwrap()
                    .total_cmp(&b["score"].as_f64().unwrap())
            })
            .unwrap();
        assert_eq!(data["worst"], worst["at"]);
        let preview = compare_at(&v, &o, data["worst"].as_f64(), &|| false).unwrap();
        assert_eq!(preview["point"], data["worst"]);
    }
    assert_eq!(at[0], at[1]);
    assert!(!dir.path().join(OUTPUT).exists())
}
#[test]
fn metadata_and_chapters_are_checked_before_and_after() {
    let dir = tempfile::tempdir().unwrap();
    let source = fixture_clip(dir.path());
    let meta = dir.path().join("chapters.txt");
    fs::write(&meta,";FFMETADATA1\ntitle=Sample\ncomment=Check me\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=0\nEND=6000\ntitle=Intro\n").unwrap();
    let input = dir.path().join("chapter.mkv");
    assert!(
        cmd("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(source)
            .arg("-i")
            .arg(meta)
            .args([
                "-map",
                "0:v",
                "-c",
                "copy",
                "-map_metadata",
                "1",
                "-map_chapters",
                "1"
            ])
            .arg(&input)
            .status()
            .unwrap()
            .success()
    );
    let v = probe(&input, &|| false).unwrap();
    let o:Options=serde_json::from_value(json!({"engine":"cpu","codec":"h264","format":"mkv","target":0,"limit":0,"quality":28,"minGain":-1})).unwrap();
    let audit = &o.impact(&v, 0)["audit"];
    assert_eq!(audit["chapters"][0]["title"], "Intro");
    assert!(
        audit["tags"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "comment")
    );
    let got = convert(dir.path(), &v, &o, None, &|| false, |_, _| {}).unwrap();
    assert_eq!(got["audit"]["chapters"][0]["action"], "kept");
    let mut mp4 = o.clone();
    mp4.format = "mp4".into();
    let result = convert(dir.path(), &v, &mp4, None, &|| false, |_, _| {}).unwrap();
    assert_eq!(result["audit"]["chapters"][0]["action"], "kept");
    let file = fs::read_dir(dir.path().join(OUTPUT))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|s| s == "mp4"))
        .unwrap();
    let recoded = dir.path().join("roundtrip.mp4");
    fs::copy(file, &recoded).unwrap();
    let back = probe(&recoded, &|| false).unwrap();
    let result = convert(dir.path(), &back, &o, None, &|| false, |_, _| {}).unwrap();
    assert_eq!(result["audit"]["chapters"][0]["action"], "kept");
}

#[test]
fn command_paths_are_literal() {
    assert_eq!(
        shell_argument("Plan d'été $x", true).unwrap(),
        "'Plan d''été $x'"
    );
    assert_eq!(
        shell_argument("Plan d'été $x", false).unwrap(),
        "'Plan d'\\''été $x'"
    );
    assert!(shell_argument("path\nsecond", false).is_err());
    assert!(shell_argument("smart’quote", true).is_err());
}

#[test]
fn remembered_tools_are_local_and_resettable() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings/video-tools.json");
    super::store_tools(&file, None).unwrap();
    assert!(!file.exists());
    let tools = dir.path().join("L’été et l'hiver");
    super::store_tools(&file, Some(&tools)).unwrap();
    let read = || {
        serde_json::from_slice::<Option<std::path::PathBuf>>(&std::fs::read(&file).unwrap())
            .unwrap()
    };
    assert_eq!(read(), Some(tools));
    super::store_tools(&file, None).unwrap();
    assert_eq!(read(), None);
}
#[test]
fn hdr_preview_is_sdr_and_does_not_report_sdr_vmaf() {
    if std::env::var_os("TEST_HDR").is_none() {
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("hdr.mkv");
    assert!(cmd("ffmpeg").args(["-v","error","-f","lavfi","-i",
    "testsrc2=s=320x180:r=15:d=2,format=yuv420p10le","-c:v","libx265","-preset","ultrafast",
    "-x265-params","log-level=error:pools=2:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:master-display=G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)L(10000000,1):max-cll=1000,400"])
    .arg(&file).status().unwrap().success());
    let v = probe(&file, &|| false).unwrap();
    let opts:Options=serde_json::from_value(json!({"engine":"auto","codec":"hevc","quality":25,"limit":0,"target":0,"format":"mkv","minGain":-1})).unwrap();
    assert!(
        poster(&v, 0.5)
            .unwrap()
            .starts_with("data:image/jpeg;base64,")
    );
    let pair = compare_at(&v, &opts, Some(0.5), &|| false).unwrap();
    for key in ["before", "after"] {
        assert!(
            pair[key]
                .as_str()
                .unwrap()
                .starts_with("data:image/png;base64,")
        )
    }
    assert_eq!(pair["mode"], "cpu");
    for profile in [None, Some(&opts)] {
        let proxy = media::clip(&v, profile, 0, 5, &|| false).unwrap();
        assert!(proxy["vmaf"].is_null());
        use base64::{Engine, engine::general_purpose::STANDARD};
        let file = temp.path().join("sample.mp4");
        fs::write(
            &file,
            STANDARD
                .decode(
                    proxy["src"]
                        .as_str()
                        .unwrap()
                        .strip_prefix("data:video/mp4;base64,")
                        .unwrap(),
                )
                .unwrap(),
        )
        .unwrap();
        let sample = probe(&file, &|| false).unwrap();
        assert_eq!(sample.codec, "h264");
    }
}
