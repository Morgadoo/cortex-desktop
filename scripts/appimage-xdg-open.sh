#!/bin/sh
# In the AppImage as usr/lib/cortex/bin/xdg-open, the first that Cortex finds: what opens a file or a link is
# a program of the system, and must not take the modules and plugins of the image, which WebKit needs.
here=$(dirname "$(readlink -f "$0")")
image=${APPDIR:-${here%/usr/lib/cortex/bin}}
without() { printf '%s' "$1" | tr ':' '\n' | grep -vF "$2" | paste -sd: -; }
PATH=$(without "$PATH" "$here")
[ -z "${XDG_DATA_DIRS:-}" ] || XDG_DATA_DIRS=$(without "$XDG_DATA_DIRS" "$image/")
for name in GTK_THEME GST_REGISTRY_1_0 $(env | grep -F "=$image" | grep -oE '^[A-Za-z_][A-Za-z0-9_]*=' | tr -d =); do
  case $name in PATH | XDG_DATA_DIRS) ;; *) unset "$name" ;; esac
done
command -v xdg-open > /dev/null || exec gio open "$@"
exec xdg-open "$@"
