#!/usr/bin/env bash
# Puts the programs that Tauri makes an AppImage with where it looks for them, each checked against
# the SHA-256 below. Tauri uses one that is already there; else it downloads it and checks nothing, and
# one of them, and the part that starts every AppImage, from releases that are replaced in place.
# Build with LDAI_RUNTIME_FILE set to the path this prints, or that last part is downloaded all the same.
#
#   export LDAI_RUNTIME_FILE=$(scripts/fetch-appimage-tools.sh)
set -euo pipefail
cd "$(dirname "$0")/.."

# The names are those of this version of Tauri's CLI: look at its linuxdeploy.rs before changing it.
TAURI=2.12.6
locked=$(node -p 'require("./package-lock.json").packages["node_modules/@tauri-apps/cli"].version')
if [ "$locked" != "$TAURI" ]; then
  echo "fetch-appimage-tools: package-lock.json has Tauri's CLI $locked and this script knows $TAURI. Check its tools and update the pins." >&2
  exit 1
fi
tools="${XDG_CACHE_HOME:-$HOME/.cache}/tauri"
mkdir -p "$tools"
while read -r sha256 name url; do
  curl --fail --location --silent --show-error --retry 3 --output "$tools/$name.part" "https://github.com/$url"
  echo "$sha256  $tools/$name.part" | sha256sum --check --quiet >&2
  chmod 770 "$tools/$name.part"
  mv "$tools/$name.part" "$tools/$name"
done <<'PINS'
36a2d7e274d12e1050d0e9ecfe11d339ed54720b2bec464c286d53f8b07f5c62 linuxdeploy-07333c6-x86_64.AppImage tauri-apps/binary-releases/releases/download/linuxdeploy-07333c6/linuxdeploy-x86_64.AppImage
f30140a43a0a59e46db21bdefdf749b9e9f2c6946e92afabbacf98b8ae73fb4f AppRun-x86_64 tauri-apps/binary-releases/releases/download/apprun-old/AppRun-x86_64
992d502a248e14ab185448ddf6f6e7d25558cb84d4623c354c3af350c25fccb3 linuxdeploy-plugin-appimage.AppImage linuxdeploy/linuxdeploy-plugin-appimage/releases/download/1-alpha-20250213-1/linuxdeploy-plugin-appimage-x86_64.AppImage
2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d runtime-x86_64 AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
PINS
echo "$tools/runtime-x86_64"
