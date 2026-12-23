"""Stage only the release files produced by the three native jobs."""
import hashlib
import json
import os
from pathlib import Path
import shutil

version = json.loads(Path("package.json").read_text())["version"]
if os.environ["GITHUB_REF_NAME"] != "v" + version:
    raise SystemExit("Tag does not match package version")
prefix = f"FrameTuck-{version}"
out = Path("dist")
out.mkdir()
names = [f"{prefix}-Windows-x64-{kind}" for kind in ("Setup.exe", "CLI.zip", "Portable.zip")]
names.append(f"source-{version}.zip")
files = {name: "Windows/releases/" + name for name in names}
for runner, platform, ext in [("Linux", "Linux-x64", "deb"), ("macOS", "macOS-arm64", "dmg")]:
    name = f"{prefix}-{platform}-CLI.tar.gz"
    files[name] = runner + "/target/" + name
    files[f"{prefix}-{platform}.{ext}"] = f"{runner}/target/release/bundle/{ext}/*.{ext}"

for arch in ("amd64", "arm64"):
    name = f"{prefix}-linux-{arch}.docker.tar.gz"
    files[name] = f"nas-{arch}/{name}"

shutil.copyfile("docker-compose.yml", out / "docker-compose.yml")
lines = [hashlib.sha256((out / "docker-compose.yml").read_bytes()).hexdigest() + "  docker-compose.yml"]
for name, pattern in files.items():
    source, = Path("builds").glob(pattern if pattern.startswith("nas-") else "desktop-" + pattern)
    if not source.is_file() or source.is_symlink() or not source.stat().st_size:
        raise SystemExit(f"Invalid artifact: {source}")
    copy = shutil.copyfile(source, out / name)
    lines.append(hashlib.sha256(copy.read_bytes()).hexdigest() + "  " + name)
(out / f"SHA256SUMS-{version}.txt").write_text("\n".join(sorted(lines)) + "\n")
notes = Path("CHANGELOG.md").read_text().split("## " + version + "\n", 1)[1].split("\n## ", 1)[0]
Path("notes.md").write_text(notes.strip() + """

[Synology setup](https://github.com/asalemo/FrameTuck/blob/main/docs/SYNOLOGY.md) · [Installation and checksums](https://github.com/asalemo/FrameTuck/blob/main/docs/START-HERE.md) · [Verify provenance](https://github.com/asalemo/FrameTuck/blob/main/SECURITY.md)

Windows x64, Linux x64 (Ubuntu 24.04) and Apple Silicon. Choose Setup or Portable for Windows. CLI packages require FFmpeg and FFprobe. No publisher certificates or Apple notarization.
""")
