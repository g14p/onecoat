#!/usr/bin/env bash
# Build the .deb in Debian 12 (glibc 2.36), so it runs on Debian 12+, Ubuntu 24.04+ and
# Pop!_OS 24.04+ (INTENTIONS 151). Needs Docker. Output: dist/onecoat-viewer_VERSION-1_amd64.deb
# beside the crate. Usage (from the crate folder): tools/deb/build.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
RUST_IMAGE=rust:1.97-bookworm     # the Rust release the owner's flake.lock also uses (or newer)
CARGO_DEB=3.6.0                   # pinned, so every release packs the same way
. tools/deb/docker-net.sh
mkdir -p dist
docker run --rm "${DOCKER_NET[@]}" -v "$PWD":/src -w /src -e CARGO_TARGET_DIR=/src/target/deb \
    -e HOME=/src/target/deb/home -e CARGO_HOME=/src/target/deb/cargo "$RUST_IMAGE" sh -euc "
  command -v cargo-deb >/dev/null || cargo install cargo-deb --locked --version $CARGO_DEB
  cargo deb --locked --output dist/
  chown -R $(id -u):$(id -g) dist target/deb"
ls -l dist/*.deb
