# Security and release verification

Please [report a vulnerability privately](https://github.com/asalemo/FrameTuck/security/advisories/new). Include the version, operating system, impact and minimal reproduction. Redact paths, hostnames and personal data. Do not upload private videos. Fixes target the latest stable version.

Download from [GitHub Releases](https://github.com/asalemo/FrameTuck/releases). Compare the file hash against the SHA256SUMS file for that version. Starting with 1.26.0, check the build provenance using the GitHub CLI, for example

```sh
gh attestation verify FrameTuck-1.26.0-Windows-x64-Setup.exe --repo asalemo/FrameTuck --signer-workflow asalemo/FrameTuck/.github/workflows/desktop.yml
```

For [1.26.0](https://github.com/asalemo/FrameTuck/releases/tag/v1.26.0), compare the [signed commit’s checksum list](docs/SHA256SUMS-1.26.0.txt) with the downloads. The source commit is [4e49f56](https://github.com/asalemo/FrameTuck/commit/4e49f567ef6417b3fa4471c1cb676f31da859137). The [release workflow](https://github.com/asalemo/FrameTuck/actions/runs/51166735395) verified pinned Windows and Linux builds from the tag and the [macOS build from the same commit on main](https://github.com/asalemo/FrameTuck/actions/runs/51159947076). Its attestation identifies the recovery workflow commit 3233f2b. The original source commit and tag were unsigned.

A matching digest detects a changed file. The attestation ties the build to the workflow. Windows publisher signing and Apple notarization are separate and are currently unavailable.

Only choose trusted FFmpeg folders. A selected executable runs with your permissions. Keep a backup when trying replacement modes. Read [data and network use](docs/PRIVACY.md) before processing sensitive media.
