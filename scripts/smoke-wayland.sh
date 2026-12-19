#!/usr/bin/env bash
# Weston uses Xvfb for its emulated seat. The application sees Wayland only.
set -euo pipefail
cd "$(dirname "$0")/.."
bin="${1:-${CARGO_TARGET_DIR:-target}/release/ar-midea}"
tmp=$(mktemp -d)
cleanup() {
    if [[ -n ${pid:-} ]]; then kill "$pid" 2>/dev/null || true; wait "$pid" || true; fi
    if [[ -n ${compositor:-} ]]; then kill "$compositor" 2>/dev/null || true; wait "$compositor" || true; fi
    rm -rf -- "$tmp"
}
trap cleanup EXIT
export XDG_RUNTIME_DIR="$tmp" WAYLAND_DISPLAY=wayland-midea-test XDG_SESSION_TYPE=wayland
export XDG_CONFIG_HOME="$tmp/config" XDG_CACHE_HOME="$tmp/cache" GDK_BACKEND=wayland
export GIO_USE_VFS=local NO_AT_BRIDGE=1 G_DEBUG=fatal-criticals
weston --backend=x11-backend.so --use-pixman --shell=kiosk-shell.so --socket="$WAYLAND_DISPLAY" \
    --no-config --idle-time=0 --log="$tmp/weston.log" &
compositor=$!
unset DISPLAY
for _ in {1..80}; do
    if [[ -S "$tmp/$WAYLAND_DISPLAY" ]]; then break; fi
    sleep .1
done
if [[ ! -S "$tmp/$WAYLAND_DISPLAY" ]]; then cat "$tmp/weston.log"; exit 1; fi

# Without a tray host, --tray must not leave an inaccessible background process.
WAYLAND_DEBUG=client "$bin" --lang en --demo --tray 2>"$tmp/fallback.log" &
pid=$!
for _ in {1..100}; do
    if grep -Eq 'xdg_toplevel.*set_title.*Midea.*Demo' "$tmp/fallback.log"; then break; fi
    if ! kill -0 "$pid" 2>/dev/null; then break; fi
    sleep .1
done
if ! grep -Eq 'xdg_toplevel.*set_title.*Midea.*Demo' "$tmp/fallback.log"; then
    tail -30 "$tmp/fallback.log"
    exit 1
fi
echo 'Native Wayland window opened without a tray host'
kill "$pid"
wait "$pid" || true
unset pid

/usr/bin/python3 tests/wayland_tray.py "$bin"
test ! -e "$XDG_CONFIG_HOME/ar-midea/aparelho.json"
test ! -e "$XDG_CONFIG_HOME/ar-midea/descoberta.json"
