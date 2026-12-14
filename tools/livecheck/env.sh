# Live-check harness for OneCoat: a virtual X screen (Xvfb :98), the cargo-built viewer on Nix's
# glibc and software Mesa, xdotool to click and type, `shot NAME` for screenshots.
# Usage (bash):  export LC=<scratch dir>; . tools/livecheck/env.sh; start [VAULT]; ...; stop
# Screenshots land in $LC/NAME.png; the viewer's log in $LC/viewer.log; settings in $LC/home.
# Needs: nix, python3 with Pillow. First call builds/fetches the pinned packages (cached after).
: "${LC:?set LC to a scratch directory}"
mkdir -p "$LC/home"
LCDIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
_np='git+https://github.com/NixOS/nixpkgs?rev=c555305170f8bdcc9d420912c04cdf3d6d61d08c&shallow=1'
_p() { nix build --no-link --print-out-paths "$_np#$1" 2>/dev/null | head -1; }
if [ ! -s "$LC/paths" ]; then
  { for a in xdotool xvfb xorg.xwd mesa glibc libxkbcommon xorg.libXcursor xorg.libX11 xorg.libXrandr xorg.libXi wayland libglvnd; do
      echo "$a=$(_p "$a^out")"; done; } > "$LC/paths"
fi
_g() { sed -n "s/^$1=//p" "$LC/paths"; }
export DISPLAY=:98
X="$(_g xdotool)/bin/xdotool"
ONECOAT_BIN=${ONECOAT_BIN:-$(cd "$LCDIR/../.." && pwd)/target/debug/onecoat-viewer}
_libs="$(_g glibc)/lib"; for a in mesa libxkbcommon xorg.libXcursor xorg.libX11 xorg.libXrandr xorg.libXi wayland libglvnd; do _libs="$_libs:$(_g $a)/lib"; done
# Started through ld-linux, the viewer cannot find its fonts next to itself; point it at a Nix
# build's share/ folder or the source tree's fonts/. LC_HOME replaces the scratch home if set.
_fonts=$(cd "$(dirname "$ONECOAT_BIN")/../share/onecoat-viewer/fonts" 2>/dev/null && pwd || echo "$LCDIR/../../fonts")
viewer() {
  ONECOAT_FONTS="${ONECOAT_FONTS:-$_fonts}" __EGL_VENDOR_LIBRARY_FILENAMES="$(_g mesa)/share/glvnd/egl_vendor.d/50_mesa.json" __GLX_VENDOR_LIBRARY_NAME=mesa \
  LIBGL_DRIVERS_PATH="$(_g mesa)/lib/dri" LIBGL_ALWAYS_SOFTWARE=1 HOME="${LC_HOME:-$LC/home}" ONECOAT_NO_PORTAL=1 \
  "$(_g glibc)/lib/ld-linux-x86-64.so.2" --library-path "$_libs" "$ONECOAT_BIN" "$@"
}
shot() { "$(_g xorg.xwd)/bin/xwd" -root -silent > "$LC/$1.xwd" && python3 "$LCDIR/xwd2png.py" "$LC/$1.xwd" "$LC/$1.png" && rm "$LC/$1.xwd"; }
start() {
  pkill -f "Xvfb :98"; sleep 0.3; rm -f /tmp/.X98-lock
  "$(_g xvfb)/bin/Xvfb" :98 -screen 0 1360x860x24 +extension GLX >/dev/null 2>&1 &
  for _ in $(seq 50); do $X getdisplaygeometry >/dev/null 2>&1 && break; sleep 0.2; done
  viewer "$@" > "$LC/viewer.log" 2>&1 &
  for _ in $(seq 150); do WID=$($X search --name OneCoat 2>/dev/null | head -1); [ -n "$WID" ] && break; sleep 0.2; done
  sleep 2; WID=$($X search --name OneCoat | head -1)
  $X windowmove "$WID" 0 0 windowsize "$WID" 1360 860 windowfocus "$WID"; sleep 1
}
stop() { pkill -x onecoat-viewer; pkill -x ld-linux-x86-64; sleep 1; pkill -x Xvfb; }
# path x0 y0 x1 y1 ...: press at the first point, move in small steps through the rest, release.
path() {
  local x=$1 y=$2; shift 2
  $X mousemove "$x" "$y" mousedown 1; sleep 0.05
  while [ $# -ge 2 ]; do
    local tx=$1 ty=$2; shift 2
    for i in 1 2 3 4 5 6 7 8; do $X mousemove $((x+(tx-x)*i/8)) $((y+(ty-y)*i/8)); sleep 0.02; done
    x=$tx; y=$ty
  done
  sleep 0.1; $X mouseup 1
}
