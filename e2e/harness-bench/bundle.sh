#!/usr/bin/env bash
# Packs the app binary with every shared library it loads, and its own dynamic loader, into one
# folder that runs in any x86-64 Linux container (Debian, Ubuntu, Alpine with glibc missing...),
# whatever that container's own libraries are. The binary is started through the bundled loader
# with --library-path, so programs the agent runs keep the container's own libraries.
#
#   e2e/harness-bench/bundle.sh [binary] [out-dir]
# Run it inside the toolbox the binary was built in.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
bin="${1:-$here/../../src-tauri/target/debug/cortex-desktop}"
out="${2:-$HOME/.cache/cortex-agents/harness-bench/bundle}"
rm -rf "$out.tmp"
mkdir -p "$out.tmp/lib" "$out.tmp/bin"
cp "$bin" "$out.tmp/bin/cortex-desktop"
strip --strip-debug "$out.tmp/bin/cortex-desktop"
ldd "$bin" | awk '/=> \//{print $3} /^\s*\/lib64\/ld-linux/{print $1}' | sort -u | while read -r lib; do
  cp -L "$lib" "$out.tmp/lib/"
done
cp -L /lib64/ld-linux-x86-64.so.2 "$out.tmp/lib/"
# The CA list, for a container without one (SSL_CERT_FILE points at it).
cp -L /etc/pki/tls/certs/ca-bundle.crt "$out.tmp/ca-bundle.crt" 2>/dev/null \
  || cp -L /etc/ssl/certs/ca-certificates.crt "$out.tmp/ca-bundle.crt"
cat > "$out.tmp/cortex" <<'SH'
#!/bin/sh
# Starts the bundled app with its own loader and libraries.
d="$(cd "$(dirname "$0")" && pwd)"
[ -n "${SSL_CERT_FILE:-}" ] || export SSL_CERT_FILE="$d/ca-bundle.crt"
exec "$d/lib/ld-linux-x86-64.so.2" --library-path "$d/lib" "$d/bin/cortex-desktop" "$@"
SH
chmod +x "$out.tmp/cortex"
rm -rf "$out"
mv "$out.tmp" "$out"
du -sh "$out"
