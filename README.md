<img src="docs/assets/frametuck.svg" width="72" alt="">

# FrameTuck

[![Release](https://img.shields.io/github/v/release/asalemo/FrameTuck)](https://github.com/asalemo/FrameTuck/releases/latest) [![Desktop checks](https://github.com/asalemo/FrameTuck/actions/workflows/desktop.yml/badge.svg?branch=main)](https://github.com/asalemo/FrameTuck/actions/workflows/desktop.yml) [![MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

**Compress a folder of videos without guessing which files are worth converting.**

[Download 1.27.0](https://github.com/asalemo/FrameTuck/releases/tag/v1.27.0) · [Getting started](docs/START-HERE.md) · [Command line](docs/CLI.md) · [Français](docs/README.fr.md)

I started FrameTuck because my video library was filling up my server. Re-encoding every file took hours, and some copies barely saved any space. I wanted to compare settings on a few scenes, set a minimum saving and leave the rest of the folder alone.

FrameTuck runs FFmpeg on your computer. Drop in a file or a folder, choose whether to include subfolders and compare presets before starting a batch. The desktop app and CLI share profiles. You can run scheduled jobs on a server without an account or a hosted service.

![FrameTuck comparing NVIDIA and AMD estimates for a sample queue](docs/assets/desktop.png)

*Example queue with synthetic test data. Estimates depend on the source video and encoder.*

## Choose a download

[Checksums for 1.27.0](https://github.com/asalemo/FrameTuck/releases/tag/v1.27.0) · [Build provenance](SECURITY.md)

| Platform | Desktop | For scripts |
| --- | --- | --- |
| Windows x64 | [Setup](https://github.com/asalemo/FrameTuck/releases/download/v1.27.0/FrameTuck-1.27.0-Windows-x64-Setup.exe) or [portable ZIP](https://github.com/asalemo/FrameTuck/releases/download/v1.27.0/FrameTuck-1.27.0-Windows-x64-Portable.zip) | [CLI ZIP](https://github.com/asalemo/FrameTuck/releases/download/v1.27.0/FrameTuck-1.27.0-Windows-x64-CLI.zip) |
| Linux x64 (Ubuntu 24.04) | [Debian package](https://github.com/asalemo/FrameTuck/releases/download/v1.27.0/FrameTuck-1.27.0-Linux-x64.deb) | [CLI tar.gz](https://github.com/asalemo/FrameTuck/releases/download/v1.27.0/FrameTuck-1.27.0-Linux-x64-CLI.tar.gz) |
| macOS (Apple Silicon) | [Disk image](https://github.com/asalemo/FrameTuck/releases/download/v1.27.0/FrameTuck-1.27.0-macOS-arm64.dmg) | [CLI tar.gz](https://github.com/asalemo/FrameTuck/releases/download/v1.27.0/FrameTuck-1.27.0-macOS-arm64-CLI.tar.gz) |

With FrameTuck 1.26 or later, the desktop app downloads and verifies FFmpeg and FFprobe from GitHub on first launch if it cannot find both tools. For the CLI or earlier releases, install [FFmpeg and FFprobe](https://ffmpeg.org/download.html). Windows also needs WebView2. On macOS, use `brew install ffmpeg-full` for AV1 support. These builds have no publisher signature or Apple notarization. See the [installation guide](docs/START-HERE.md) for requirements and checksums.

## Try a small batch

1. Choose two or three videos, including one with motion or grain. Start with **Balanced** and keep the originals.
2. Estimate the savings. Set a minimum gain of 10% to skip small improvements.
3. Convert the sample, then check playback, audio and subtitles. Copies go into `_FrameTuck`. Only expand to the full folder once the results look right.

With NVIDIA and AMD together, constant-quality mode can estimate file size and SSIM separately for each encoder. FrameTuck uses local measurements from similar videos or compares three short samples. A score closer to 1 means the sampled frames look more like the reference. A brief sample can miss a difficult scene.

## Docker and Synology

[Synology Container Manager setup](docs/SYNOLOGY.md) · [Guide en français](docs/SYNOLOGY.fr.md) · [Compose example](docker-compose.yml)

The Docker image includes FFmpeg and FFprobe for Linux AMD64 and ARM64. Start with a read-only scan. The example runs once and exits. For offline installation, import the matching Docker archive from the release.

```sh
docker run --rm --network none ghcr.io/asalemo/frametuck:1.27.0 check --json
```

## Hardware and home servers

| Hardware | Encoder to try | What to check |
| --- | --- | --- |
| NVIDIA | NVENC | Driver support for the chosen codec |
| AMD Radeon | AMF | FFmpeg build and driver on Windows |
| Intel Arc or integrated graphics | Quick Sync | [Linux device access](docs/linux-intel.md) |
| Apple Silicon | VideoToolbox | H.264 or HEVC support |
| Raspberry Pi | CPU or V4L2 M2M where available | Test the kernel driver on one clip first |

On a NAS, start with a small read-only input folder and a separate writable destination. Use the [CLI and Docker guide](docs/nas.md) to schedule batches. Check playback on the devices you use before replacing any originals.

## How much space can I save?

In a [historical HEVC test](docs/VALIDATION.fr.md) with two clips totalling 110.20 MB, FrameTuck 1.13 produced the following results. Each configuration ran once with a 20% CPU budget. The first two reused measurements from those clips.

| Encoder | Time | Output | Mean VMAF by clip |
| --- | ---: | ---: | --- |
| RTX 3090 | 53.43 s | 42.97 MB | 92.23 / 92.72 |
| RTX 3090 + Radeon | 48.15 s | 56.41 MB | 92.23 / 93.63 |
| Radeon, first run | 55.72 s | 71.79 MB | 93.42 / 93.63 |

The two GPUs finished about five seconds sooner than the RTX alone and used 13.44 MB more. Compare a sample of your own footage before choosing a profile.

## Guides

- [Roadmap](docs/ROADMAP.md) · [Privacy](docs/PRIVACY.md) · [Verify downloads or report a security issue](SECURITY.md)

- [Profiles, reports and automation](docs/CLI.md) · [NAS, Docker and SSH](docs/nas.md)
- [Intel on Linux](docs/linux-intel.md) · [Optional VMAF CUDA worker](docs/vmaf-cuda.md)
- [Release notes](CHANGELOG.md) · [Build and test](docs/VALIDATION.md) · [Contributing](CONTRIBUTING.md)

[MIT license](LICENSE) · [Third-party notices](THIRD-PARTY-NOTICES.txt)
