#!/usr/bin/env bash
# Puts in an AppImage's folder the copyright file of every Debian package that a file of it comes from,
# and the licence texts that these files point to. linuxdeploy does it only for the libraries it finds by
# itself, not for what its plugins and tauri.appimage.conf.json add. bundle-appimage.sh runs it, on Debian.
#
#   scripts/appimage-licences.sh <AppDir> [<root of the Debian system, for the test>]
set -euo pipefail
root=${2:-}
cd "$1"
stop() { echo "appimage-licences: $1" >&2; exit 1; }

# Not Debian's: llama.cpp, which linuxdeploy also copies beside the other libraries, and what is made here.
find usr/lib usr/share/glib-2.0 -type f ! -path 'usr/lib/cortex/*' ! -name '*.cache' ! -name gschemas.compiled | while read -r file; do
  name=${file##*/}
  [ ! -e "usr/lib/cortex/llama.cpp/$name" ] || continue
  packages=$(dpkg-query -S "*/$name" 2> /dev/null | cut -d: -f1 | sort -u) || stop "no Debian package has $file"
  for package in $packages; do
    [ ! -e "usr/share/doc/$package/copyright" ] || continue
    [ -s "$root/usr/share/doc/$package/copyright" ] || stop "$package, which has $file, has no copyright file"
    install -Dm644 "$root/usr/share/doc/$package/copyright" "usr/share/doc/$package/copyright"
  done
done
mkdir -p usr/share/common-licenses
grep -rhoE '/usr/share/common-licenses/[A-Za-z0-9.+-]*[A-Za-z0-9]' usr/share/doc | sort -u | while read -r text; do
  [ -s "$root$text" ] || stop "a copyright file points to $text, which is not there"
  install -m644 "$root$text" usr/share/common-licenses/
done
echo "appimage-licences: $(find usr/share/doc -name copyright | wc -l) copyright files, $(find usr/share/common-licenses -type f | wc -l) licence texts"
