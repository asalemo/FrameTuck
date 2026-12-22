# FrameTuck CLI 1.25.1

[Français](CLI.fr.md) · [NAS and containers](docs/nas.md) · [Intel on Linux](docs/linux-intel.md)

Extract the Windows CLI ZIP or the Linux or macOS tar archive. Use `.\bin\frametuck.exe` on Windows or `./FrameTuck/bin/frametuck` on Unix. The examples below assume the binary is on your PATH. FFmpeg and FFprobe must be available together.

## From inspection to conversion

```sh
frametuck check --json
frametuck scan ./videos --recursive --json
frametuck estimate ./videos --profile balanced --min-gain 10 --json
frametuck compress ./videos --profile balanced --min-gain 10 --output ./copies --json
```

The last two commands process only the top level. Add `--recursive` to each for a nested library. A file path works in place of a directory. The default keeps originals and skips existing copies. The destination is a parent directory for `_FrameTuck`. Use a real path with no symbolic links for new destination directories.

## Choose a profile

Start with `balanced`. For a strict upload limit try `--target-size 20MB`. A smaller file can cost detail or resolution. A remux changes the container without encoding the streams again. The destination must support those streams.

Export a profile from the desktop app and pass its file to `--profile`. For a folder of named profiles use `--profiles-dir`. That directory takes precedence over `FRAMETUCK_PROFILES` and the desktop profile directory. Check the available encoders on each machine.

## Compare encoders

```sh
frametuck benchmark ./clip.mp4 --codec hevc --json
frametuck estimate ./videos --gpu dual --gpu-policy predict --jobs 2 --quality 27 --codec hevc --json
```

The second example requires NVENC and AMD AMF. For SDR files of at least six seconds, `matched` compares three samples of up to 48 frames. `predict` can reuse local measurements from at least three similar videos at matching settings. Uncertain predictions trigger sampling. Conversion compares candidates assigned to AMD. HDR and short clips take the reference route.

Read `calibration.forecasts.nvenc` and `calibration.forecasts.amf` for each encoder's quality setting, projected bytes including secondary streams and estimated SSIM. An AMD setting can be shown even if rejected. A null `calibration.quality` means NVENC was selected. The video sample size ratio must fall within 0.90–1.10 and the SSIM drop must not exceed 0.003. These are sample comparisons, not full-file guarantees.

Use `--no-learning` to disable calibration history. Choose `--min-vmaf 92` or `--min-ssim 0.96` instead of fixed-quality matching if you need a quality target. VMAF requires a suitable build of FFmpeg or the [optional CUDA worker](docs/vmaf-cuda.md). Full verification takes longer. Hardware decoding, encoding and metric computation are separate operations.

## Replacement and recovery

Always test copies first. `--replace-originals` enables verified replacement with backups. Supply an existing `--backup-dir` to put those backups on another drive. Keep the backup journal with the files. Use `frametuck restore BACKUP_DIR` to restore from that directory. `--no-backup` combined with replacement permanently deletes the original. Watch mode does not support replacement.

## Automation

```sh
frametuck watch ./incoming --once --gpu cpu --jobs 1 --threads 2 --json
```

Watch waits for stable new files. Omit `--once` for continuous use. For an existing library, schedule `compress` with absolute paths and avoid overlapping runs. Ctrl+C requests a clean stop.

JSON batch reports include `converted`, `estimated`, `skipped`, `failed`, `savingBytes` and `files`. Each file has a status. Check `result.accepted`, `result.estimated` and `result.score` for estimates, or `result.output` and `result.saved` for successful copies. Watch emits one JSON object per line. A command error can return just the error and exit status.

## Command reference

```text
FrameTuck — Local video compression with FFmpeg and FFprobe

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
0 success or skipped, 1 processing error, 2 usage, 3 missing tools, 130 stopped.
```
