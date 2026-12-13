#!/usr/bin/env bash
# Install a OneCoat .deb in clean Debian 12, Debian 13 and Ubuntu 24.04 containers and start it
# there on a virtual X server, so a missing library or file shows up before a release
# (INTENTIONS 151). Needs Docker. Usage: tools/deb/test.sh dist/onecoat-viewer_X-1_amd64.deb
set -euo pipefail
. "$(dirname "$0")/docker-net.sh"
DEB=$(realpath "${1:?usage: $0 path/to/onecoat-viewer.deb}")
fail=0
for img in debian:12 debian:13 ubuntu:24.04; do
  echo "== $img"
  if docker run --rm "${DOCKER_NET[@]}" -v "$DEB":/tmp/oc.deb:ro "$img" bash -euc '
    export DEBIAN_FRONTEND=noninteractive
    [ -z "${http_proxy:-}" ] || echo "Acquire::http::Proxy \"$http_proxy\"; Acquire::https::Proxy \"$http_proxy\";" > /etc/apt/apt.conf.d/90proxy
    # some proxies only pass HTTPS: use the mirrors over https then
    [ -z "${http_proxy:-}" ] || sed -i "s#http://#https://#g" /etc/apt/sources.list.d/* /etc/apt/sources.list 2>/dev/null || true
    [ ! -f /etc/oc-ca.pem ] || echo "Acquire::https::CAInfo \"/etc/oc-ca.pem\";" >> /etc/apt/apt.conf.d/90proxy
    apt-get update -qq >/dev/null
    apt-get install -y -qq /tmp/oc.deb xvfb xauth >/dev/null
    onecoat-viewer --version
    test -n "$(ls /usr/share/onecoat-viewer/fonts/*/*.ttf)"
    test -f /usr/share/onecoat-viewer/icons/eraser.svg
    test -f /usr/share/applications/onecoat-viewer.desktop
    test -f /usr/share/icons/hicolor/scalable/apps/onecoat-viewer.svg
    mkdir -p /tmp/vault /tmp/shot
    export HOME=/tmp/home LIBGL_ALWAYS_SOFTWARE=1
    cd /tmp/shot
    timeout 60 xvfb-run -a -s "-screen 0 1280x800x24" onecoat-viewer --screenshot /tmp/shot/s.png /tmp/vault
    test -s /tmp/shot/s.png && echo "started and drew a frame"
  '; then echo "OK   $img"; else echo "FAIL $img"; fail=1; fi
done
exit $fail
