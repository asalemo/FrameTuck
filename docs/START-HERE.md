# Getting started with FrameTuck

[Français](START-HERE.fr.md) · [Downloads and SHA-256 checksums](https://github.com/asalemo/FrameTuck/releases/tag/v1.26.0)

## First launch in 1.26 and later

The desktop app first checks for a working FFmpeg and FFprobe installation. If neither your configured tools, system tools nor a previous download work, it fetches a versioned archive from GitHub using system curl and tar. Windows x64 downloads about 110 MB from [Gyan](https://github.com/GyanD/codexffmpeg/releases/tag/8.1.2). Windows ARM64, macOS and Linux (x64 and ARM64) use [Jellyfin](https://github.com/jellyfin/jellyfin-ffmpeg/releases/tag/v8.1.3-2). Codec and filter availability varies by build.

FrameTuck checks SHA-256 before extraction and runs both tools before saving their location. They stay in the app’s user data directory under `engine`, or in `FrameTuckData/engine` in portable mode. Setup leaves PATH unchanged. It sends no videos.

Offline, or if setup fails, retry or select a trusted folder containing both programs. For the CLI, supply them on PATH or use `--ffmpeg-dir`. The CLI never downloads tools.

## Install or update

**Finish any active conversion and close FrameTuck before updating.** An installer can close a running instance. Keep the queue and backup folders until you have checked your output.

Download the package for your operating system and compare its SHA-256 digest with the matching line in `SHA256SUMS-1.26.0.txt`. Use `Get-FileHash` in PowerShell, `sha256sum` on Linux or `shasum -a 256` on macOS. Packages are built without a publisher certificate. The macOS build has not been notarized. Follow your system's security policy if it blocks an application.

### Windows x64

Run Setup for a per-user installation, or extract the entire portable ZIP to a writable folder and open `FrameTuck.exe`. WebView2, FFmpeg and FFprobe are external dependencies. If prompted, extract the FFmpeg archive and select its folder. FrameTuck looks for FFmpeg and FFprobe there and in the bin subfolder. Select the option to remember this folder to reuse it next time.

Portable mode is optional. Close the app and rename `portable.ini.example` to `portable.ini` beside the executable to use `FrameTuckData`. Existing settings stay in your system profile. History can contain private paths. Keep this folder private.

### Linux x64

The package is built on Ubuntu 24.04. Install the local file with apt so it can resolve FFmpeg, WebKitGTK and desktop dependencies.

```sh
sudo apt install ./FrameTuck-1.26.0-Linux-x64.deb
```

For servers, use the separate CLI archive or the [container guide](nas.md). The desktop package requires a graphical session.

### macOS on Apple Silicon

For releases before 1.26, install FFmpeg and FFprobe. The Homebrew command `brew install ffmpeg-full` includes the CPU AV1 encoder used by the AV1 profile. Open the DMG and drag FrameTuck into Applications. Choose VideoToolbox for supported H.264 and HEVC conversions. The published application targets Apple Silicon.

## Updates

Open Preferences and choose Updates. Select Check version to contact the official GitHub repository. You can change the repository under Advanced. FrameTuck never starts an installation from this panel.

## First conversion

Choose a file or folder. Enable recursion only if you want to scan subfolders. Set a destination with enough free space for both the originals and the new files. Select a preset and estimate first. Use the preview to compare motion and detail.

| Output choice | What happens |
| --- | --- |
| Copies | Source files stay in place. New files go under `_FrameTuck`. |
| Replace with backup | FrameTuck verifies the conversion and keeps a recoverable original. A backup on the same drive still occupies space. |
| Permanent replacement | The original is removed after verification. There is no built-in undo. |

## Resume an interrupted batch

Open History and choose Restore for the interrupted session. Wait for the rescan. FrameTuck matches pending files by name, size and modification time. Check the selection, output and replacement mode before starting compression again. Check missing or changed files separately.

Keep `_FrameTuck` and older `_SqueezeVideo` directories until you have identified any backups. Restoring a queue selects work to resume. Restoring a backup recovers a source file.

See the [CLI guide](CLI.md) for profiles and scheduled jobs.
