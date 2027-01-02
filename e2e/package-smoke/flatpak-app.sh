#!/usr/bin/env bash
# Stands where the app's binary does (CORTEX_APP) and starts Cortex inside its Flatpak, so the
# journeys drive the installed package. The installation is the one in CORTEX_FLATPAK_DIR, never
# the person's own: it holds installation/ (FLATPAK_USER_DIR), run/ (XDG_RUNTIME_DIR, mode 700)
# and tmp/, where the run's throwaway homes must be, as a Flatpak does not share /tmp.
# From a toolbox it starts `flatpak` on the host with flatpak-spawn. FLATPAK_APP_COMMAND starts
# something else in the sandbox than the app (to look around it). Only for a session bus of the
# run's own, never the desktop's.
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
for name in $(compgen -e | grep -E '^(TAURI_|WEBKIT_|CORTEX_|OPENAI_|RUST_|LANG$|LANGUAGE$|GDK_BACKEND$)'); do
    inside+=("--env=$name=${!name}")
done
# Flatpak sets the XDG folders itself, over --env: the run's profile is named from inside.
profile=()
for name in XDG_CONFIG_HOME XDG_DATA_HOME; do
    [ -z "${!name:-}" ] || profile+=("$name=${!name}")
done
outside=(env -u WAYLAND_DISPLAY "HOME=$HOME" "XDG_RUNTIME_DIR=$CORTEX_FLATPAK_DIR/run"
    "FLATPAK_USER_DIR=$CORTEX_FLATPAK_DIR/installation" "DISPLAY=${DISPLAY:-}" "XAUTHORITY=$auth"
    "DBUS_SESSION_BUS_ADDRESS=${DBUS_SESSION_BUS_ADDRESS:-}" ${PULSE_SERVER:+"PULSE_SERVER=$PULSE_SERVER"}
    # A run's own bus has no Flatpak portal, which a desktop has and the runtime counts on (its
    # image loader starts itself through it, and GTK stops the app when that fails): one is
    # started for the bus. A second one finds the name taken and leaves; all leave with the bus.
    sh -c '/usr/libexec/flatpak-portal > /dev/null 2>&1 & sleep 0.3; exec "$@"' sh
    flatpak run --user --die-with-parent "${inside[@]}" --command=env "$app"
    "${profile[@]}" "${FLATPAK_APP_COMMAND:-cortex-desktop}" "$@")

if command -v flatpak > /dev/null; then
    exec "${outside[@]}"
fi
DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$(id -u)/bus" exec flatpak-spawn --host --watch-bus "${outside[@]}"
