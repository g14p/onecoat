# onecoat-viewer in a container: build with Rust, run on Ubuntu 24.04 with the window-system
# libraries and Mesa (software OpenGL, or your GPU when /dev/dri is passed in).
FROM rust:1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY tests ./tests
COPY assets ./assets
COPY fonts ./fonts
COPY icons ./icons
COPY LICENSE THIRD-PARTY-NOTICES.txt CHANGES.md video_urls.json ./
RUN cargo build --release --locked && cargo test --release --locked

FROM ubuntu:24.04
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        libgl1 libegl1 libgl1-mesa-dri \
        libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 libwayland-cursor0 libwayland-egl1 \
        libx11-6 libx11-xcb1 libxcursor1 libxrandr2 libxi6 \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/onecoat-viewer /usr/local/bin/onecoat-viewer
COPY LICENSE THIRD-PARTY-NOTICES.txt /usr/share/doc/onecoat-viewer/
COPY fonts /usr/local/share/onecoat-viewer/fonts
ENV ONECOAT_DIR=/notes
LABEL org.opencontainers.image.title="OneCoat Viewer" org.opencontainers.image.licenses="GPL-3.0-or-later"
ENTRYPOINT ["onecoat-viewer"]
