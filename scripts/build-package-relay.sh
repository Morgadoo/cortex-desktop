#!/usr/bin/env bash
# Builds the helper through which isolated commands reach the package store, for the Linux packages:
#
#   scripts/build-package-relay.sh src-tauri/cortex-package-relay
#
# It runs in any container image, so it is linked statically, with the pinned compiler and the C
# library's `libc.a` (`libc6-dev` on Ubuntu, `glibc-static` on Fedora). `tauri.relay.conf.json` puts
# it in the packages, which no workflow asks for until the store is turned on (docs/releasing.md).
set -euo pipefail

out=$(realpath -m "${1:?usage: scripts/build-package-relay.sh path/to/cortex-package-relay}")
cd "$(dirname "$0")/../src-tauri"
name=cortex-package-relay
cargo rustc --locked --release -p cortex-packages --bin "$name" -- -C target-feature=+crt-static
built=${CARGO_TARGET_DIR:-target}/release/$name
if readelf --program-headers "$built" | grep -q INTERP; then
  echo "build-package-relay: the helper is not static" >&2
  exit 1
fi
install -m 755 "$built" "$out"
echo "build-package-relay: $out, $(stat -c %s "$out") bytes"
