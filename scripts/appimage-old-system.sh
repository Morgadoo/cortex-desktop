# Put into the AppImage's AppRun by bundle-appimage.sh.
glibc=$(getconf GNU_LIBC_VERSION 2> /dev/null | cut -d' ' -f2) || true
if [ -n "$glibc" ] && [ "$(printf '%s\n' 2.39 "$glibc" | sort -V | head -n 1)" != 2.39 ]; then
  text="This version of Cortex does not open on this system, which is too old for it. It needs Ubuntu 24.04, Debian 13, Fedora 40 or newer (glibc 2.39; this system has $glibc). Your data was not touched. On this system, use the Flatpak of Cortex."
  echo "$text" >&2
  for show in "zenity --error --no-markup --title=Cortex --text" "kdialog --title Cortex --error" "notify-send Cortex" "xmessage -center"; do
    if command -v "${show%% *}" > /dev/null; then $show "$text" 2> /dev/null || true; break; fi
  done
  exit 1
fi
