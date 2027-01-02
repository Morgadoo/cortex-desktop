#!/usr/bin/env bash
# Downloads the sherpa-onnx libraries to src-tauri/target/prebuilt/ and refuses them unless their
# SHA-256 is the one below: their crate would download them while it builds and check nothing. A build
# takes them from there, and fails if they are missing, with
#   SHERPA_ONNX_ARCHIVE_DIR=<absolute path of src-tauri/target/prebuilt>
#
#   scripts/fetch-sherpa-libs.sh [rust target]      # this computer's by default
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=2.0.4
case "${1:-$(uname -sm)}" in
  "Linux x86_64" | x86_64-unknown-linux-gnu) build=linux-x64-static-lib sha256=26b2dcc7d07885bf3d0662c656bd6f8bdd24f83dad024fead68b1571aba052ed ;;
  aarch64-apple-darwin) build=osx-arm64-static-lib sha256=9ad41dac6b0dec78a6750a494eb596c9eadce91e0f232bfe1b361b1ced7cd25e ;;
  x86_64-apple-darwin) build=osx-x64-static-lib sha256=70a47de34c8a1708d80720940b3f197fefef690fd6837e1cbb1772527041a9a2 ;;
  x86_64-pc-windows-msvc) build=win-x64-static-MT-Release-lib sha256=e20324f24f74efd6977b7b17bd21f0304e019c49f57f03fc81b40302c29a2be3 ;;
  *) echo "fetch-sherpa-libs: no libraries are pinned for this system; its first build needs a network."; exit 0 ;;
esac
name=sherpa-onnx-v$VERSION-$build.tar.bz2
locked=$(grep -A1 '^name = "sherpa-onnx-sys"' src-tauri/Cargo.lock | sed -n 's/^version = "\([^"]*\)".*/\1/p')
if [ "$locked" != "$VERSION" ]; then
  echo "fetch-sherpa-libs: Cargo.lock has sherpa-onnx-sys $locked and this script pins $VERSION. Update the pin." >&2
  exit 1
fi

sum() { if command -v sha256sum > /dev/null; then sha256sum; else shasum -a 256; fi; }
right() { [ -f "$1" ] && [ "$(sum < "$1" | cut -c1-64)" = "$sha256" ]; }
into=src-tauri/target/prebuilt
shared="${XDG_CACHE_HOME:-$HOME/.cache}/cortex-build"
mkdir -p "$into"
right "$into/$name" && exit 0
if ! right "$shared/$name"; then
  mkdir -p "$shared"
  part=$(mktemp "$shared/$name.XXXXXX")
  trap 'rm -f "$part"' EXIT
  curl --fail --location --silent --show-error --retry 3 --output "$part" \
    "https://github.com/k2-fsa/sherpa-onnx/releases/download/v$VERSION/$name"
  right "$part" || { echo "fetch-sherpa-libs: the downloaded libraries are not the pinned ones." >&2; exit 1; }
  mv "$part" "$shared/$name"
fi
cp "$shared/$name" "$into/$name"
