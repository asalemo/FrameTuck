FROM docker.io/library/rust:1-bookworm AS build
WORKDIR /work
COPY Cargo.lock Cargo.toml build.rs ./
COPY src/ src/
COPY cli/Cargo.toml cli/
COPY cli/src/ cli/src/
COPY ui/presets.js ui/
RUN cargo build --jobs 2 --locked --release -p frametuck

FROM docker.io/library/debian:trixie-slim
LABEL org.opencontainers.image.source="https://github.com/asalemo/FrameTuck"
LABEL org.opencontainers.image.title="FrameTuck"
LABEL org.opencontainers.image.description="Local batch video compression with FFmpeg for NAS and Linux servers"
RUN apt-get update && apt-get install -y --no-install-recommends ffmpeg \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /work/target/release/frametuck /usr/local/bin/frametuck
ENV HOME=/tmp XDG_CONFIG_HOME=/tmp/frametuck-config XDG_CACHE_HOME=/tmp/frametuck-cache
USER 1000:1000
ENTRYPOINT ["/usr/local/bin/frametuck"]
CMD ["--help"]
