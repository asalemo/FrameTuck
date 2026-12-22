# Intel hardware encoding on Linux

[Français and detailed historical measurements](linux-intel.fr.md)

Use the native CLI first. Check that the account running FrameTuck can access the render device. A GPU listed by the system may still lack an encoder for the selected codec.

```sh
ls -l /dev/dri/renderD*
vainfo --display drm --device /dev/dri/renderD128
frametuck check --probe --json
frametuck estimate ./sample.mp4 --gpu vaapi --codec hevc --json
```

The VA-API path uses `/dev/dri/renderD128`. Check your node before testing. Compare `--gpu qsv` and `--gpu vaapi` on the same clip if both work. Review quality, output size and time. VMAF availability depends on the FFmpeg build.

## Podman

```sh
podman build -f packaging/Dockerfile.intel -t localhost/frametuck-intel:1.25.1 .
podman run --rm --network none --device /dev/dri/renderD128 \
  localhost/frametuck-intel:1.25.1 check --probe --json
```

The container user needs permission to use the render node. For conversion, mount the source read-only and a separate writable output directory. The earlier Bazzite test with an Arc A770 verified a short HEVC conversion using VA-API. That test does not predict speed on a different driver or NAS.
