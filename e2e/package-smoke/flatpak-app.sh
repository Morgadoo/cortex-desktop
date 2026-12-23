#!/usr/bin/env bash
# Stands where the app's binary does (CORTEX_APP) and starts Cortex inside its Flatpak, so the
# journeys drive the installed package. The installation is the one in CORTEX_FLATPAK_DIR, never
# the person's own: it holds installation/ (FLATPAK_USER_DIR), run/ (XDG_RUNTIME_DIR, mode 700)
# and tmp/, where the run's throwaway homes must be, as a Flatpak does not share /tmp.
# From a toolbox it starts `flatpak` on the host with flatpak-spawn. FLATPAK_APP_COMMAND starts
# something else in the sandbox than the app (to look around it).
set -euo pipefail
: "${CORTEX_FLATPAK_DIR:?the folder of the installation made for this proof}"
app=io.github.morgadoo.cortex-desktop

# The cookie of the virtual display, for any host name: the toolbox and the host have two.
auth="${XAUTHORITY:-}"
if [ -n "$auth" ] && command -v xauth > /dev/null; then
    auth="$CORTEX_FLATPAK_DIR/run/xauthority"
    rm -f "$auth"
    xauth -f "$XAUTHORITY" nlist | sed 's/^..../ffff/' | xauth -f "$auth" nmerge - 2> /dev/null
fi

inside=()
for name in $(compgen -e | grep -E '^(TAURI_|WEBKIT_|CORTEX_|OPENAI_|RUST_|XDG_CONFIG_HOME$|XDG_DATA_HOME$|LANG$|LANGUAGE$|GDK_BACKEND$)'); do
    inside+=("--env=$name=${!name}")
done
[ -z "${FLATPAK_APP_COMMAND:-}" ] || inside+=("--command=$FLATPAK_APP_COMMAND")
outside=(env -u WAYLAND_DISPLAY "HOME=$HOME" "XDG_RUNTIME_DIR=$CORTEX_FLATPAK_DIR/run"
    "FLATPAK_USER_DIR=$CORTEX_FLATPAK_DIR/installation" "DISPLAY=${DISPLAY:-}" "XAUTHORITY=$auth"
    "DBUS_SESSION_BUS_ADDRESS=${DBUS_SESSION_BUS_ADDRESS:-}"
    flatpak run --user --die-with-parent "${inside[@]}" "$app" "$@")

if command -v flatpak > /dev/null; then
    exec "${outside[@]}"
fi
DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$(id -u)/bus" exec flatpak-spawn --host --watch-bus "${outside[@]}"
