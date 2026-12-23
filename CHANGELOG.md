# Release notes

[Detailed release history in French](docs/CHANGELOG.fr.md)

## 1.27.0

- Run the FrameTuck CLI with FFmpeg on Linux AMD64 or ARM64. Each Docker image is tested with a synthetic H.264 clip and a CPU HEVC conversion.
- Import the matching Docker archive or use the multi-platform registry image. Synology Container Manager instructions are available in English and French.
- The Compose example scans a read-only input directory by default and exits. Conversion requires a separate writable output directory.

## 1.26.0

- Desktop setup now checks for FFmpeg and FFprobe, downloads missing tools from GitHub and verifies the archive before installation. You can retry or choose a local folder if setup fails.
- Revised setup, update and troubleshooting messages in all ten interface languages.
- The CLI and diagnostic checks remain offline during tool detection.

## 1.25.2

- Open a file or folder from the first-run guide. Select an extracted FFmpeg folder directly.
- Compare file sizes in consistent decimal units across the desktop app. Batch summaries distinguish reduced file sizes from backups kept on disk.
- Use the official repository for manual update checks by default. Custom repositories are still supported.
- Revised French copy and translated additional error messages.

## 1.25.1

- Linux x64 and macOS Apple Silicon desktop packages and CLI archives join the Windows downloads.
- macOS detects Homebrew's full FFmpeg build before the standard system locations. An explicitly selected FFmpeg directory still takes priority.
- Tests cover VideoToolbox on Mac, NVENC and AMD on supported platforms, CPU AV1 encoding and redirected output paths.
- The README, setup instructions and technical guides now open in English. French copies remain available.

## 1.25.0

- Fixed-quality dual GPU jobs can estimate file size and SSIM separately for NVENC and AMD AMF. Predictions require comparable measurements. Otherwise FrameTuck samples the current file.
- Concurrent measurements are retained in the same process. Conversion details no longer repeat the comparison.

## Earlier versions

Versions 1.19–1.24 added Intel testing, resource controls, replacement choices, hardware decoding and AMD calibration. Earlier releases introduced the desktop app, shared presets, CLI automation, local learning, quality checks and low-power workflows. See the [version-by-version archive](docs/CHANGELOG.fr.md) for the original notes.
