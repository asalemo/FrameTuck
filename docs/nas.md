# Linux servers, Raspberry Pi and NAS

[Synology DSM](SYNOLOGY.md) · [Docker Compose](../docker-compose.yml)

[Français](nas.fr.md) · [CLI reference](CLI.md)

Use the Linux x64 CLI on compatible x86-64 hosts. For ARM64, build the image on the target or use Buildx. Check the CPU architecture and container support of your NAS first. A working hardware decoder does not imply a hardware encoder is available.

## CPU container

Run from the source directory. Use a small test folder. The source mount is read-only and the output mount must be writable by your account.

```sh
docker build -t frametuck:1.27.0 .
docker run --network none --rm frametuck:1.27.0 check --json
mkdir -p "$HOME/frametuck-out"
docker run --rm --network none --cpus=1.5 --memory=1g \
  --user "$(id -u):$(id -g)" \
  -v "$HOME/videos:/in:ro" -v "$HOME/frametuck-out:/out" \
  frametuck:1.27.0 compress /in --output /out --eco --codec hevc \
  --gpu cpu --quality 27 --min-gain 10 --format mp4 --json
```

For a multi-architecture OCI archive use `docker buildx build --platform linux/amd64,linux/arm64 --output type=oci,dest=frametuck.oci.tar .`

On Raspberry Pi, try a short native H.264 encode with `--gpu v4l2m2m` only if your kernel and FFmpeg expose the encoder. Check the output before batching. Earlier Docker tests on a Raspberry Pi 4 left the hardware codec driver unavailable until reboot. Use CPU mode in containers until you have validated your driver. The CPU container above does not expose host video devices. See [Intel on Linux](linux-intel.md) for a separate GPU setup.

## Remote jobs

Install the CLI on a trusted Linux machine. Make it available to non-interactive SSH sessions. Configure an SSH alias, confirm the host key independently and test authentication before opening the desktop SSH panel.

```sh
ssh -o BatchMode=yes -o StrictHostKeyChecking=yes pi 'frametuck check --json'
```

Enter the alias and an absolute Linux media path in the desktop app. Test the connection and estimate first. The videos must already be on the server. Remote jobs create MP4 copies with a 10% minimum gain, without recursive scanning or replacement. Closing a panel or losing the connection may leave the job running. Check the server before retrying.
