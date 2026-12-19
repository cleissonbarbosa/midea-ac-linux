#!/usr/bin/env bash
# Run only inside xvfb-run and a fresh D-Bus session. No device or login required.
set -euo pipefail
cd "$(dirname "$0")/.."
bin="${1:-${CARGO_TARGET_DIR:-target}/release/ar-midea}"
tmp=$(mktemp -d)
export XDG_CONFIG_HOME="$tmp/config" XDG_CACHE_HOME="$tmp/cache" GIO_USE_VFS=local NO_AT_BRIDGE=1
export G_DEBUG=fatal-criticals GDK_BACKEND=x11
cleanup(){
    if [[ -n ${pid:-} ]]; then kill "$pid" 2>/dev/null || true; fi
    rm -rf -- "$tmp"
}
trap cleanup EXIT
wait_window(){
    timeout 12s xdotool search --sync --onlyvisible --name "$1" >/dev/null
}
"$bin" --lang en --help | grep -F 'Open the connection guide'
"$bin" --lang pt-BR --help | grep -F 'Abrir o guia de conexão'
"$bin" --demo --lang en &
pid=$!
wait_window '^Midea • Demo$'
"$bin" --demo --lang pt-BR
wait_window '^Midea • Demonstração$'
"$bin" --demo --lang en
wait_window '^Midea • Demo$'
kill "$pid"
wait "$pid" || true
unset pid
"$bin" --lang en --guide &
pid=$!
wait_window '^Midea • Quick guide$'
kill "$pid"
wait "$pid" || true
unset pid
test ! -e "$XDG_CONFIG_HOME/ar-midea/aparelho.json"
test ! -e "$XDG_CONFIG_HOME/ar-midea/descoberta.json"
