#!/usr/bin/env bash
# For CI, after the Rust cache is restored: sherpa-onnx-sys records an absolute link path and takes
# any existing lib/ for a complete one, while the cache leaves the libraries out. Refreshes that
# path and lets the build extract them again from the cached tarball.
set -euo pipefail
cd "$(dirname "$0")/../src-tauri"
target=${CARGO_TARGET_DIR:-target}
# Ask Cargo to invalidate its own layout, including the 1.100 build tree.
cargo clean --locked -p sherpa-onnx-sys
for lib in "$target"/sherpa-onnx-prebuilt/sherpa-onnx-v*-linux-*-static-lib/lib; do
  if [[ -d "$lib" && ! -s "$lib/libsherpa-onnx-c-api.a" ]]; then
    rm -rf -- "$lib"
  fi
done
