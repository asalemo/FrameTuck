# Project priorities

FrameTuck focuses on local batch video compression. The desktop and command-line interfaces should agree on profile behavior, file safety and quality checks.

## Next checks

- Validate first-launch setup on clean Windows, Linux and macOS machines, including offline recovery.
- Verify Intel, AMD and NVIDIA encoding separately from CPU fallback on the same inputs.
- Test restoring interrupted jobs on network shares before expanding NAS automation.

## Areas for further testing

- Resume large queues after interruptions without repeating completed work.
- Compare predicted and actual size and quality on unfamiliar footage.
- Test GPU support across driver versions and verify installation on clean systems.
- Collect feedback on the Linux and macOS packages before expanding the supported platform list.

These are areas for investigation, not release dates. The [earlier planning notes](ROADMAP.fr.md) are available in French.
