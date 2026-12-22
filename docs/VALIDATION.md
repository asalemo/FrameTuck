# Build and validation

[Historical measurements in French](VALIDATION.fr.md) · [GitHub Actions](https://github.com/asalemo/FrameTuck/actions/workflows/desktop.yml)

Use stable Rust with rustfmt and Clippy, Node.js 22, npm, FFmpeg and FFprobe. The desktop app needs the Tauri v2 build dependencies for your platform. On macOS install Homebrew `ffmpeg-full` and put its bin directory first on PATH. The test suite uses CPU AV1 encoding. See the [workflow](../.github/workflows/desktop.yml) for Linux packages and exact build commands.

```sh
npm ci
cargo fmt --all -- --check
node packaging/notices.mjs
cargo clippy --locked --all-targets --features smoke -- -D warnings
cargo clippy --locked -p frametuck --all-targets -- -D warnings
cargo test --locked --workspace
npm run build:cli
node tests/test-cli.mjs target/release/frametuck
npm test
npm run build
```

On Windows use `target/release/frametuck.exe`. Set `BROWSER_CHANNEL=chrome` to use installed Chrome instead of Edge. The interface tests use synthetic data. `TEST_MAC_UI=1` exercises Mac-specific controls on another host. Actual macOS packaging still requires a Mac.

Check the CLI separately with `cargo build --locked --release -p frametuck`. The native desktop build produces NSIS on Windows, a DEB on Linux and an app bundle and DMG on macOS. Packages are unsigned. The workflow tests dependencies with `squeeze-video --check` and also checks the CPU image on Linux.

A successful workflow validates the tested builds and synthetic examples. It does not certify playback on every device or exercise the user's GPU. For performance comparisons, use the same material, an idle machine, matching output settings and independent quality checks. Report elapsed time, bytes and quality together.

## Windows package checks

Run `packaging/package-windows.ps1` from PowerShell 7 after staging the Windows binaries and installer. By default the script generates synthetic test clips inside a temporary folder. The source archive includes only the explicitly listed project files. Existing example and presentation assets enter the checksum manifest only when requested with `-MediaVersion` or `-FilmVersion`.

The portable ZIP keeps `portable.ini.example` at its root. The source template and application icons live in `packaging/`. Example profiles live in `docs/examples/profiles/`.
