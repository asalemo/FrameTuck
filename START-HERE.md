# Getting started with FrameTuck 1.25.1

[Français](START-HERE.fr.md) · [Downloads and SHA-256 checksums](https://github.com/asalemo/fremtok/releases/tag/v1.25.1)

## Install or update

**Finish any active conversion and close FrameTuck before updating.** An installer can close a running instance. Keep the queue and backup folders until you have checked your output.

Download the package for your operating system and compare its SHA-256 digest with the matching line in `SHA256SUMS-1.25.1.txt`. Use `Get-FileHash` in PowerShell, `sha256sum` on Linux or `shasum -a 256` on macOS. Packages are built without a publisher certificate. The macOS build has not been notarized. Follow your system's security policy if it blocks an application.

### Windows x64

Run Setup for a per-user installation, or extract the entire portable ZIP to a writable folder and open `FrameTuck.exe`. WebView2, FFmpeg and FFprobe are external dependencies. If prompted, point FrameTuck at the directory containing both video tools.

Portable mode is optional. Close the app and rename `portable.ini.example` to `portable.ini` beside the executable to use `FrameTuckData`. Existing settings stay in your system profile. History can contain private paths. Keep this folder private.

### Linux x64

The package is built on Ubuntu 24.04. Install the local file with apt so it can resolve FFmpeg, WebKitGTK and desktop dependencies.

```sh
sudo apt install ./FrameTuck-1.25.1-Linux-x64.deb
```

For servers, use the separate CLI archive or the [container guide](docs/nas.md). The desktop package requires a graphical session.

### macOS on Apple Silicon

Install FFmpeg and FFprobe. The Homebrew command `brew install ffmpeg-full` includes the CPU AV1 encoder used by the AV1 profile. Open the DMG and drag FrameTuck into Applications. Choose VideoToolbox for supported H.264 and HEVC conversions. The published application targets Apple Silicon.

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
