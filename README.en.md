# FrameTuck

[Français](README.md) · [Download 1.25.0](https://github.com/asalemo/fremtok/releases/tag/v1.25.0)

I built FrameTuck to reclaim space on my video server without checking hundreds of files by hand. It runs FFmpeg locally, compares settings on short samples and lets you decide how much space a conversion should save. No account is required.

## Try it on Windows x64

Download **Setup** or extract **Portable**. Open FrameTuck and point it to [FFmpeg and FFprobe](https://ffmpeg.org/download.html) if prompted. The desktop app also needs WebView2. Drop a few files, select a preset and estimate the savings. Keep the originals until you have checked motion, audio and subtitles. Permanent replacement deletes the source without a backup.

With NVIDIA and AMD hardware, choose dual GPU, constant quality and AMD prediction. Version 1.25 estimates file size and SSIM separately for each encoder. A score closer to 1 means higher similarity on the compared frames. FrameTuck samples three sections when local history is insufficient. Neither size nor quality is guaranteed.

The [CLI](CLI.md) supports unattended jobs. See the [NAS and Docker guide](docs/nas.md) for server use. Other platforms require a local build.

[Contributing](CONTRIBUTING.md) · [MIT license](LICENSE) · [Third-party notices](THIRD-PARTY-NOTICES.txt)
