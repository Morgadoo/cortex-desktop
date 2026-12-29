#!/usr/bin/env bash
# What a code task needs before it can build Cortex without a network (`cortex.json`): the npm and
# Cargo packages, and the sherpa-onnx libraries, which their crate otherwise downloads while it
# builds. Runs in the task's folder, with a network, once the person approved it.
#
# The libraries go to src-tauri/target/prebuilt/. A build without a network takes them from there:
#   SHERPA_ONNX_ARCHIVE_DIR="$(git rev-parse --show-toplevel)/src-tauri/target/prebuilt" cargo build
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=2.0.4
NAME=sherpa-onnx-v$VERSION-linux-x64-static-lib.tar.bz2
SHA256=26b2dcc7d07885bf3d0662c656bd6f8bdd24f83dad024fead68b1571aba052ed

[ -d node_modules ] || npm ci
cargo fetch --locked --manifest-path src-tauri/Cargo.toml

if [ "$(uname -sm)" != "Linux x86_64" ]; then
  echo "prepare-task: no libraries are pinned for this system; its first build needs a network."
  exit 0
fi
locked=$(grep -A1 '^name = "sherpa-onnx-sys"$' src-tauri/Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p')
if [ "$locked" != "$VERSION" ]; then
  echo "prepare-task: Cargo.lock has sherpa-onnx-sys $locked and this script pins $VERSION. Update the pin." >&2
  exit 1
fi

right() { [ -f "$1" ] && echo "$SHA256  $1" | sha256sum --check --status; }
into=src-tauri/target/prebuilt
mkdir -p "$into"
if ! right "$into/$NAME"; then
  shared="${XDG_CACHE_HOME:-$HOME/.cache}/cortex-build"
  if ! right "$shared/$NAME"; then
    mkdir -p "$shared"
    part=$(mktemp "$shared/$NAME.XXXXXX")
    trap 'rm -f "$part"' EXIT
    curl --fail --location --silent --show-error --output "$part" \
      "https://github.com/k2-fsa/sherpa-onnx/releases/download/v$VERSION/$NAME"
    right "$part" || { echo "prepare-task: the downloaded libraries are not the pinned ones." >&2; exit 1; }
    mv "$part" "$shared/$NAME"
  fi
  cp "$shared/$NAME" "$into/$NAME"
fi
echo "prepare-task: ready to build without a network."
