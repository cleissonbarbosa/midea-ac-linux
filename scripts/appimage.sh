#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(awk -F'"' '/^version = / {print $2; exit}' Cargo.toml)
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && $(uname -m) == x86_64 ]] || exit 1
if [[ ${GITHUB_REF_TYPE:-} == tag && ${GITHUB_REF_NAME:-} != "v$version" ]]; then
    echo "Tag must match Cargo.toml" >&2
    exit 1
fi
bin="${CARGO_TARGET_DIR:-target}/release/ar-midea"
"$bin" --version | grep -F " $version "
if LC_ALL=C grep -aFq -e "$HOME/" -e "$PWD/" "$bin"; then
    echo "Use scripts/build-release.sh to remove local paths first." >&2
    exit 1
fi
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
fetch() {
    local name=$1 url=$2 checksum=$3
    if [[ -n ${APPIMAGE_TOOL_DIR:-} ]]; then
        cp "$APPIMAGE_TOOL_DIR/$name" "$tmp/$name"
    else
        curl -fsSL --proto '=https' --retry 3 "$url" -o "$tmp/$name"
    fi
    echo "$checksum  $tmp/$name" | sha256sum --check -
}
fetch appimagetool \
  https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
  ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
fetch runtime-x86_64 \
  https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
  2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
chmod +x "$tmp/appimagetool"
app="$tmp/AppDir"
id=br.local.ArMidea
doc="$app/usr/share/doc/midea-ac-linux"
name="Midea-AC-Linux-$version-x86_64.AppImage"
mkdir -p dist "$doc/docs" "$app/usr/share/applications"
install -Dm755 "$bin" "$app/usr/bin/ar-midea"
install -m755 packaging/AppRun "$app/AppRun"
install -Dm644 assets/ar-midea.svg "$app/usr/share/icons/hicolor/scalable/apps/$id.svg"
ln -s "usr/share/icons/hicolor/scalable/apps/$id.svg" "$app/$id.svg"
ln -s "$id.svg" "$app/.DirIcon"
sh packaging/desktop.sh ar-midea > "$app/$id.desktop"
desktop-file-validate "$app/$id.desktop"
cp "$app/$id.desktop" "$app/usr/share/applications/"
install -m644 LICENSE LICENSE-msmart-ng.md README.md README.pt-BR.md "$doc/"
install -m644 docs/*.md docs/*.png "$doc/docs/"
python3 scripts/notices.py > "$doc/THIRD-PARTY-NOTICES.txt"
python3 scripts/bundle-libs.py "$app"
ARCH=x86_64 VERSION="$version" "$tmp/appimagetool" --appimage-extract-and-run \
    --no-appstream --runtime-file "$tmp/runtime-x86_64" "$app" "$PWD/dist/$name"
chmod +x "dist/$name"
# Exercise the exact image, including path resolution on FUSE-less runners.
"dist/$name" --appimage-extract-and-run --version | grep -F " $version "
(cd dist && sha256sum "$name" > AppImage.sha256 && sha256sum -c AppImage.sha256)
