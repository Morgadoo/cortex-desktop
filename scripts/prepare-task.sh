#!/usr/bin/env bash
# What a code task needs before it can build Cortex without a network (`cortex.json`): the npm and
# Cargo packages, and the sherpa-onnx libraries, which their crate otherwise downloads while it
# builds. Runs in the task's folder, with a network, once the person approved it.
#
# The libraries go to src-tauri/target/prebuilt/. A build without a network takes them from there:
#   SHERPA_ONNX_ARCHIVE_DIR="$(git rev-parse --show-toplevel)/src-tauri/target/prebuilt" cargo build
set -euo pipefail
cd "$(dirname "$0")/.."

[ -d node_modules ] || npm ci
cargo fetch --locked --manifest-path src-tauri/Cargo.toml

scripts/fetch-sherpa-libs.sh
echo "prepare-task: ready to build without a network."
