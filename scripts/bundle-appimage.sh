#!/usr/bin/env bash
# Puts the program that `tauri build` has made into an AppImage, in a Debian 13 container: an AppImage
# brings the WebKit of the system it is bundled on, and Debian's gets its security fixes, while Ubuntu
# 22.04, where the program is compiled, has none since January 2026. Compiles nothing. The image needs
# glibc 2.39 (Ubuntu 24.04), and says so where there is an older one.
#
#   scripts/bundle-appimage.sh [--config <file>]…     CONTAINER=podman to use that in place of Docker
#
# Beside the AppImage it leaves webdriver.tar.gz, the driver of that same WebKit, for e2e/package-smoke.
set -euo pipefail
cd "$(dirname "$0")/.."
target=x86_64-unknown-linux-gnu
if [ "${1:-}" != --inside ]; then
  export XDG_CACHE_HOME="$PWD/src-tauri/target/appimage-tools"
  runtime=$(scripts/fetch-appimage-tools.sh)
  # Tauri asks Cargo where the workspace is. The image is only a start: apt brings today's packages.
  exec "${CONTAINER:-docker}" run --rm --security-opt label=disable -v "$PWD:$PWD" -w "$PWD" \
    -v "$(cd src-tauri && rustup which cargo):/usr/local/bin/cargo:ro" -e XDG_CACHE_HOME -e LDAI_RUNTIME_FILE="$runtime" \
    debian:trixie@sha256:db311a288aef4e4e0a3c2c1de9a948150774c7a16ac449fc117c899faff8902c \
    scripts/bundle-appimage.sh --inside "$@"
fi
shift
export DEBIAN_FRONTEND=noninteractive APPIMAGE_EXTRACT_AND_RUN=1 NO_STRIP=true ARCH=x86_64
# Without this option apt goes on with an old list when it cannot reach Debian's security updates.
apt-get update -q -o APT::Update::Error-Mode=any
apt-get upgrade -y -q > /dev/null
apt-get install -y -q --no-install-recommends nodejs file patchelf binutils dpkg-dev pkgconf desktop-file-utils libglib2.0-bin xdg-utils \
  libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo3 libssl3t64 libvulkan1 libgomp1 webkit2gtk-driver \
  gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad > /dev/null
node_modules/.bin/tauri bundle --bundles appimage --target "$target" "$@" --config src-tauri/tauri.appimage.conf.json

cd "src-tauri/target/$target/release/bundle/appimage"
image=$(ls ./*.AppImage) lib=/usr/lib/x86_64-linux-gnu
# Part of LAME is under the GPL. Only libsndfile asks for it, and a system with sound has its own.
rm -r ./*.AppDir/usr/lib/libmp3lame.so.0 ./*.AppDir/usr/share/doc/libmp3lame0
id() { readelf -n "$1" | grep 'Build ID'; }
for file in libwebkit2gtk-4.1.so.0 libjavascriptcoregtk-4.1.so.0 webkit2gtk-4.1/WebKit{Web,Network,GPU}Process; do
  packed=$(find ./*.AppDir/usr/lib -path "*/$file")
  [ "$(id "$packed")" = "$(id "$lib/$file")" ] || { echo "bundle-appimage: $file in the AppImage is not Debian's of today" >&2; exit 1; }
done
# The system's loader would stop the program before it could say anything.
sed -i "/^set -e$/r $OLDPWD/scripts/appimage-old-system.sh" ./*.AppDir/AppRun
# WebKit plays and records through GStreamer. The plugins are the image's own (tauri.appimage.conf.json), so
# the program that looks at them is too, and what it found is kept apart from what the system's apps keep.
sed -i '/^exec /i export GST_PLUGIN_SCANNER_1_0="$this_dir/usr/lib/gstreamer-1.0/gst-plugin-scanner" GST_REGISTRY_1_0="${XDG_CACHE_HOME:-$HOME/.cache}/io.github.morgadoo.cortex-desktop/gstreamer.bin"' ./*.AppDir/AppRun
grep -q '^export GST_PLUGIN_SCANNER' ./*.AppDir/AppRun
grep -q 'glibc 2.39' ./*.AppDir/AppRun
"$OLDPWD/scripts/appimage-licences.sh" ./*.AppDir
rm "$image"
OUTPUT="$image" "$XDG_CACHE_HOME/tauri/linuxdeploy-plugin-appimage.AppImage" --appdir ./*.AppDir

mkdir -p driver/lib
cp -L /usr/bin/WebKitWebDriver "$lib"/libicu{data,uc,i18n}.so.76 "$lib/libatomic.so.1" driver/lib/
dpkg-query -W -f='${Version}\n' libwebkit2gtk-4.1-0 | tee driver/VERSION
printf '%s\n' '#!/bin/sh' 'lib=$(dirname "$(readlink -f "$0")")/lib' \
  'LD_LIBRARY_PATH="$lib" exec "$lib/WebKitWebDriver" "$@"' > driver/WebKitWebDriver
chmod +x driver/WebKitWebDriver
driver/WebKitWebDriver --help > /dev/null
tar -czf webdriver.tar.gz -C driver .
rm -r driver
# Docker leaves what it makes to root, where a later step cannot clean it.
chown -R --reference="$OLDPWD" .
