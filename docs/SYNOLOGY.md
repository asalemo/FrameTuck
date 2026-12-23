# FrameTuck on Synology DSM

[Français](SYNOLOGY.fr.md) · [Container Manager models](https://www.synology.com/en-global/dsm/packages/ContainerManager) · [DSM projects](https://kb.synology.com/en-global/DSM/help/ContainerManager/docker_project)

This is a one-shot command-line task. There is no web UI, listener or automatic folder watcher. Use a NAS that supports Container Manager, Linux x86-64 (AMD64) or ARM64. Check your model in DSM and its CPU specification. If SSH is already available, `uname -m` reports `x86_64` or `aarch64`. For an unsupported model, run FrameTuck on another computer against a mounted share.

## Install

1. Install Container Manager from Package Center. In File Station create a project directory such as `/volume1/docker/frametuck`, with two separate subdirectories named `input` and `output`. Put a copy of one short video directly in input. Keep the output outside any watched library.
2. Use a dedicated account with read access to input and write access to output. Obtain its numeric UID and GID from your administrator or run `id username` over an existing SSH connection. Do not grant administrator permissions to the container.
3. Download [docker-compose.yml](../docker-compose.yml) from the [1.27.0 release](https://github.com/asalemo/FrameTuck/releases/tag/v1.27.0). Replace `1000:1000` with that UID:GID. Keep `/in:ro`. You may replace the relative host paths with absolute DSM paths.
4. The project uses `ghcr.io/asalemo/frametuck:1.27.0`. For an offline install or if pulling fails, download the matching `.docker.tar.gz` release asset, verify its SHA-256, decompress the gzip layer to a tar file and import the image in Container Manager. AMD64 covers both Intel and AMD x64. Keep the embedded image name and tag. Do not use the source ZIP.
5. Under Project, choose Create, set the project directory and upload or paste the edited YAML. Leave the web portal disabled. Start the project and inspect the container log. A successful scan exits with code 0. No video is changed.

## Convert

Replace the active `command` line with the commented compression command in the example, then rebuild the project configuration and start it. Only files at the input root are processed. Add `"--recursive"` to the argument list to include subfolders. The CPU job runs one video at a time, targets HEVC in MP4 and requires 10% savings. Look in `output/_FrameTuck` and check playback, audio and subtitles. A skipped file may already be small enough.

The example limits CPU to one core, memory to 1 GiB and temporary storage to 256 MiB. No GPU is passed through. Start with a short clip. If DSM reports exit 137 check RAM and resource limits. For permission errors check the numeric IDs, shared folder ACLs and both paths. For an architecture error verify the selected archive. If DSM cannot enforce the resource limits, test on another host first.

From a shell in the project directory, equivalent checks are `docker compose run --rm frametuck check --json` and `docker compose run --rm frametuck`. On other NAS platforms adapt the volume paths and permissions. [CLI reference](CLI.md)
