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
id() { readelf -n "$1" | grep 'Build ID'; }
for file in libwebkit2gtk-4.1.so.0 libjavascriptcoregtk-4.1.so.0 webkit2gtk-4.1/WebKit{Web,Network,GPU}Process; do
  packed=$(find ./*.AppDir/usr/lib -path "*/$file")
  [ "$(id "$packed")" = "$(id "$lib/$file")" ] || { echo "bundle-appimage: $file in the AppImage is not Debian's of today" >&2; exit 1; }
done
# The system's loader would stop the program before it could say anything.
sed -i "/^set -e$/r $OLDPWD/scripts/appimage-old-system.sh" ./*.AppDir/AppRun
# WebKit plays and records through GStreamer. The plugins are the image's own (tauri.appimage.conf.json), so
# the program that looks at them is too, and what it found is kept apart from what the system's apps keep.
sed -i '/^exec /i export GST_PLUGIN_SYSTEM_PATH_1_0="$this_dir/usr/lib/gstreamer-1.0" GST_PLUGIN_SCANNER_1_0="$this_dir/usr/lib/gstreamer-1.0/gst-plugin-scanner" GST_REGISTRY_1_0="${XDG_CACHE_HOME:-$HOME/.cache}/io.github.morgadoo.cortex-desktop/gstreamer.bin"' ./*.AppDir/AppRun
# AppRun.wrapped gives LD_LIBRARY_PATH, PYTHONHOME and more to all that Cortex starts, and the system's git,
# curl, ffmpeg, Python and browser then stop. Each file finds the image's libraries by its own path instead:
# those beside each other in usr/lib do already, and a program's (RPATH) also serves the system's libraries.
(cd ./*.AppDir && find usr -type f ! -path 'usr/lib/*.so*' -o -type f -path 'usr/lib/*/*.so*' | while read -r file; do
  patchelf --print-rpath "$file" > /dev/null 2>&1 || continue
  kind=--force-rpath; case $file in *.so*) kind= ;; esac
  patchelf $kind --set-rpath "\$ORIGIN:\$ORIGIN/$(realpath --relative-to="$(dirname "$file")" usr/lib)" "$file"
done
# linuxdeploy's second copies of llama.cpp's libraries take no room while they are the same.
for file in usr/lib/cortex/llama.cpp/*.so*; do [ ! -e "usr/lib/${file##*/}" ] || cp "$file" usr/lib/; done)
for file in ./*.AppDir/usr/bin/* $(find ./*.AppDir/usr/lib -name 'WebKit*Process' -o -name gst-plugin-scanner -o -name llama-server); do
  ldd "$file" | while read -r name _ path _; do
    case $path in /lib/* | /usr/lib/*) [ ! -e "$(echo ./*.AppDir)/usr/lib/$name" ] || { echo "bundle-appimage: $file takes $name from the system" >&2; exit 1; } ;; esac
  done
done
install -D "$OLDPWD/scripts/appimage-xdg-open.sh" "$(echo ./*.AppDir)/usr/lib/cortex/bin/xdg-open"
sed -i -e '/^source /i export XDG_DATA_DIRS="${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"' \
  -e 's#^exec .*#export PATH="$this_dir/usr/lib/cortex/bin:$PATH"\ncd "$this_dir/usr"\nexec "$this_dir/usr/bin/cortex-desktop" "$@"#' ./*.AppDir/AppRun
grep -q '^exec "$this_dir/usr/bin/cortex-desktop"' ./*.AppDir/AppRun
rm ./*.AppDir/AppRun.wrapped
grep -q '^export GST_PLUGIN_SYSTEM_PATH_1_0' ./*.AppDir/AppRun
grep -q 'glibc 2.39' ./*.AppDir/AppRun
"$OLDPWD/scripts/appimage-licences.sh" ./*.AppDir
rm "$image"
OUTPUT="$image" "$XDG_CACHE_HOME/tauri/linuxdeploy-plugin-appimage.AppImage" --appdir ./*.AppDir

mkdir -p driver/lib
cp -L /usr/bin/WebKitWebDriver "$lib"/libicu{data,uc,i18n}.so.76 "$lib/libatomic.so.1" driver/lib/
dpkg-query -W -f='${Version}\n' libwebkit2gtk-4.1-0 | tee driver/VERSION
# By its own path as well: the app under test would inherit the variable.
patchelf --force-rpath --set-rpath '$ORIGIN' driver/lib/WebKitWebDriver
printf '%s\n' '#!/bin/sh' 'exec "$(dirname "$(readlink -f "$0")")/lib/WebKitWebDriver" "$@"' > driver/WebKitWebDriver
chmod +x driver/WebKitWebDriver
driver/WebKitWebDriver --help > /dev/null
tar -czf webdriver.tar.gz -C driver .
rm -r driver
# Docker leaves what it makes to root, where a later step cannot clean it.
chown -R --reference="$OLDPWD" .
