#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Install into the current user's XDG directories, never as root.
set -eu
cd "$(dirname "$0")"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
cfg="${XDG_CONFIG_HOME:-$HOME/.config}"
bin="$HOME/.local/bin/ar-midea"
app=br.local.ArMidea
build=yes
autostart=yes
case "${LANGUAGE:-${LC_ALL:-${LANG:-en}}}" in pt*) pt=yes;; *) pt=no;; esac
say(){ if [ "$pt" = yes ]; then printf '%s\n' "$2"; else printf '%s\n' "$1"; fi; }
if [ "$(id -u)" = 0 ]; then
    say 'Run this installer as a regular user.' 'Execute este instalador como usuário comum.' >&2
    exit 1
fi
for arg in "$@"; do
    case "$arg" in
        --sem-compilar|--no-build) build=no;;
        --no-autostart) autostart=no;;
        --help|-h) echo './instalar.sh [--no-build] [--no-autostart]'; exit 0;;
        *) say 'Unknown option. Try --help.' 'Opção desconhecida. Use --help.' >&2; exit 2;;
    esac
done
if [ -x ./ar-midea ] && [ ! -f Cargo.toml ]; then
    exe=./ar-midea
else
    if [ "$build" = yes ]; then ./scripts/build-release.sh; fi
    exe="${CARGO_TARGET_DIR:-target}/release/ar-midea"
fi
test -x "$exe" || { say 'Release binary missing.' 'Executável de release ausente.' >&2; exit 1; }
install -d "$HOME/.local/bin" "$data/applications" "$data/icons/hicolor/scalable/apps" "$data/ar-midea"
# Avoid truncating an executable or launcher in use.
tmp=$(mktemp -d "$HOME/.local/bin/.ar-midea.XXXXXX")
trap 'rm -f "$tmp/ar-midea" "$tmp/main.desktop" "$tmp/tray.desktop"; rmdir "$tmp"' EXIT
sh packaging/desktop.sh "$bin" > "$tmp/main.desktop"
sh packaging/desktop.sh "$bin" tray > "$tmp/tray.desktop"
if command -v desktop-file-validate >/dev/null 2>&1; then
    desktop-file-validate "$tmp/main.desktop" "$tmp/tray.desktop"
fi
install -m755 "$exe" "$tmp/ar-midea"
mv -f "$tmp/ar-midea" "$bin"
install -m644 assets/ar-midea.svg "$data/icons/hicolor/scalable/apps/$app.svg"
install -m644 LICENSE LICENSE-msmart-ng.md "$data/ar-midea/"
if [ -f THIRD-PARTY-NOTICES.txt ]; then install -m644 THIRD-PARTY-NOTICES.txt "$data/ar-midea/"; fi
install -m644 "$tmp/main.desktop" "$data/applications/$app.desktop"
if [ "$autostart" = yes ]; then
    install -d "$cfg/autostart"
    install -m644 "$tmp/tray.desktop" "$cfg/autostart/$app.desktop"
fi
say "Installed to $bin" "Instalado em $bin"
