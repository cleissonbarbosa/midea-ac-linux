#!/usr/bin/env bash
# Remove build-machine paths from Rust source locations and C __FILE__ macros.
set -euo pipefail
cd "$(dirname "$0")/.."
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$PWD=/src --remap-path-prefix=$HOME=/builder"
export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$PWD=/src -ffile-prefix-map=$HOME=/builder"
export CXXFLAGS="${CXXFLAGS:-} -ffile-prefix-map=$PWD=/src -ffile-prefix-map=$HOME=/builder"
cargo build --locked --release
exe="${CARGO_TARGET_DIR:-target}/release/ar-midea"
if LC_ALL=C grep -aFq -e "$HOME/" -e "$PWD/" "$exe"; then
    echo "Refusing to package a binary with local build paths" >&2
    exit 1
fi
"$exe" --version
