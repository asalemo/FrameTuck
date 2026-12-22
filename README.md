# FrameTuck

**Compress a folder of videos without guessing which files are worth converting.**

[Download 1.25.1](https://github.com/asalemo/fremtok/releases/tag/v1.25.1) · [Getting started](docs/START-HERE.md) · [Command line](docs/CLI.md) · [Français](docs/README.fr.md)

I started FrameTuck because my video library was filling up my server. Re-encoding every file took hours, and some copies barely saved any space. I wanted to compare settings on a few scenes, set a minimum saving and leave the rest of the folder alone.

FrameTuck runs FFmpeg on your computer. Drop in a file or a folder, choose whether to include subfolders and compare presets before starting a batch. The desktop app and CLI share profiles. You can run scheduled jobs on a server without an account or a hosted service.

## Choose a download

| Platform | Desktop | For scripts |
| --- | --- | --- |
| Windows x64 | [Setup](https://github.com/asalemo/fremtok/releases/download/v1.25.1/FrameTuck-1.25.1-Windows-x64-Setup.exe) or [portable ZIP](https://github.com/asalemo/fremtok/releases/download/v1.25.1/FrameTuck-1.25.1-Windows-x64-Portable.zip) | [CLI ZIP](https://github.com/asalemo/fremtok/releases/download/v1.25.1/FrameTuck-1.25.1-Windows-x64-CLI.zip) |
| Linux x64 (Ubuntu 24.04) | [Debian package](https://github.com/asalemo/fremtok/releases/download/v1.25.1/FrameTuck-1.25.1-Linux-x64.deb) | [CLI tar.gz](https://github.com/asalemo/fremtok/releases/download/v1.25.1/FrameTuck-1.25.1-Linux-x64-CLI.tar.gz) |
| macOS (Apple Silicon) | [Disk image](https://github.com/asalemo/fremtok/releases/download/v1.25.1/FrameTuck-1.25.1-macOS-arm64.dmg) | [CLI tar.gz](https://github.com/asalemo/fremtok/releases/download/v1.25.1/FrameTuck-1.25.1-macOS-arm64-CLI.tar.gz) |

Install [FFmpeg and FFprobe](https://ffmpeg.org/download.html). Windows also needs WebView2. On macOS, use `brew install ffmpeg-full` for AV1 support. These builds have no publisher signature or Apple notarization. See the [installation guide](docs/START-HERE.md) for requirements and checksums.

## Try a small batch

1. Choose two or three videos, including one with motion or grain. Start with **Balanced** and keep the originals.
2. Estimate the savings. Set a minimum gain of 10% to skip small improvements.
3. Convert the sample, then check playback, audio and subtitles. Copies go into `_FrameTuck`. Only expand to the full folder once the results look right.

With NVIDIA and AMD together, constant-quality mode can estimate file size and SSIM separately for each encoder. FrameTuck uses local measurements from similar videos or compares three short samples. A score closer to 1 means the sampled frames look more like the reference. A brief sample can miss a difficult scene.

## Guides

- [Profiles, reports and automation](docs/CLI.md) · [NAS, Docker and SSH](docs/nas.md)
- [Intel on Linux](docs/linux-intel.md) · [Optional VMAF CUDA worker](docs/vmaf-cuda.md)
- [Release notes](CHANGELOG.md) · [Build and test](docs/VALIDATION.md) · [Contributing](CONTRIBUTING.md)

[MIT license](LICENSE) · [Third-party notices](THIRD-PARTY-NOTICES.txt)
