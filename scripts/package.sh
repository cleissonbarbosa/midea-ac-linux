#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(awk -F'"' '/^version = / {print $2; exit}' Cargo.toml)
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || exit 1
if [[ ${GITHUB_REF_TYPE:-} == tag && ${GITHUB_REF_NAME:-} != "v$version" ]]; then
    echo "Tag must match the Cargo version v$version" >&2
    exit 1
fi
[[ $(uname -m) == x86_64 ]] || { echo "This package targets x86_64." >&2; exit 1; }
bin="${CARGO_TARGET_DIR:-target}/release/ar-midea"
"$bin" --version | grep -F " $version "
if LC_ALL=C grep -aFq -e "$HOME/" -e "$PWD/" "$bin"; then
    echo "Use scripts/build-release.sh to remove local paths first." >&2
    exit 1
fi
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
name="midea-ac-linux-$version-linux-x86_64"
deb="midea-ac-linux_${version}_amd64.deb"
mkdir -p dist
stage="$tmp/$name"
mkdir -p "$stage"/{assets,packaging,docs}
install -m755 "$bin" "$stage/ar-midea"
install -m755 instalar.sh "$stage/"
install -m644 LICENSE LICENSE-msmart-ng.md README.md README.pt-BR.md "$stage/"
install -m644 assets/ar-midea.svg "$stage/assets/"
install -m644 packaging/desktop.sh "$stage/packaging/"
install -m644 docs/*.png docs/*.md "$stage/docs/"
python3 scripts/notices.py > "$stage/THIRD-PARTY-NOTICES.txt"
tar --sort=name --owner=0 --group=0 --numeric-owner -C "$tmp" -czf "dist/$name.tar.gz" "$name"
root="$tmp/deb"
app=br.local.ArMidea
doc="$root/usr/share/doc/midea-ac-linux"
mkdir -p "$root/DEBIAN" "$doc" "$root/usr/share/applications"
install -Dm755 "$bin" "$root/usr/bin/ar-midea"
install -Dm644 assets/ar-midea.svg "$root/usr/share/icons/hicolor/scalable/apps/$app.svg"
sh packaging/desktop.sh /usr/bin/ar-midea > "$root/usr/share/applications/$app.desktop"
sh packaging/desktop.sh /usr/bin/ar-midea tray > "$doc/autostart.desktop"
desktop-file-validate "$root/usr/share/applications/$app.desktop" "$doc/autostart.desktop"
cat LICENSE LICENSE-msmart-ng.md "$stage/THIRD-PARTY-NOTICES.txt" > "$doc/copyright"
install -m644 README.md README.pt-BR.md "$doc/"
cp -r "$stage/docs" "$doc/"
cat > "$root/DEBIAN/control" <<EOF
Package: midea-ac-linux
Version: $version
Section: utils
Priority: optional
Architecture: amd64
Maintainer: Midea AC Linux contributors <cleissonbarbosa@users.noreply.github.com>
Homepage: https://github.com/cleissonbarbosa/midea-ac-linux
Depends: libc6 (>= 2.39), libgcc-s1, libgtk-3-0t64, libglib2.0-0t64, libgdk-pixbuf-2.0-0, libssl3t64, libdbus-1-3, librsvg2-common, ca-certificates
Recommends: gnome-keyring
Description: Local control for Midea air conditioners
 GTK 3 desktop app with Wayland and X11 tray controls and energy monitoring.
 The interface supports English and Brazilian Portuguese.
EOF
dpkg-deb --root-owner-group --build "$root" "dist/$deb"
dpkg-deb --extract "dist/$deb" "$tmp/check"
cmp "$bin" "$tmp/check/usr/bin/ar-midea"
tar -xzf "dist/$name.tar.gz" -C "$tmp/check"
cmp "$bin" "$tmp/check/$name/ar-midea"
export HOME="$tmp/test-home" XDG_CONFIG_HOME="$tmp/test-config" XDG_DATA_HOME="$tmp/test-data"
"$tmp/check/$name/instalar.sh"
cmp "$bin" "$HOME/.local/bin/ar-midea"
test -s "$XDG_CONFIG_HOME/autostart/$app.desktop"
(cd dist && sha256sum "$name.tar.gz" "$deb" > SHA256SUMS && sha256sum -c SHA256SUMS)
