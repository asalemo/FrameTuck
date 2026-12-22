# Contributing to FrameTuck

FrameTuck is a local video converter for Windows, macOS and Linux. The source archive is a self-contained project root. See [VALIDATION.md](VALIDATION.md) for build dependencies and commands.

1. Reproduce the issue with a synthetic file. Run `node packaging/demo.mjs` for example inputs.
2. Add a focused regression test in `src/tests.rs`, `src/watch.rs` or `test-ui.mjs`. Native integration checks use the separate `smoke` feature.
3. Keep copy mode as the default. Require explicit one-batch confirmation and a recoverable original for every replacement. Protect unrelated destinations, validate profiles in Rust and avoid storing user paths in exported presets.
4. Update translations in all nine columns of the French-keyed catalog when introducing controls. Check both reading directions.
5. Run formatting, Clippy, locked tests and the browser suite on your platform. Report which hardware encoders were exercised.

Keep real videos, personal paths, local history and installer binaries out of proposed changes. Document any untested platform. For a privacy or data-loss issue, share only a minimal synthetic example and redact personal details.
