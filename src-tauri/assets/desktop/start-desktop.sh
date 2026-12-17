#!/bin/sh
# The agent machine's screen (copied into the image by Containerfile): Xvnc on display :1,
# openbox, and Chromium. The container lives as long as Xvnc does.
#
# VNC listens on 127.0.0.1:5900 inside the container only, without a password: the machine has
# no network of its own to reach it from (it always runs with `--network none`), and the live
# view (R6.5) reaches it through `podman exec`.
#
# When the app mounted /run/cortex-net (any network mode but "none", R6.12), the relay to the
# app's proxy starts first, so the browser finds it.
#
# CORTEX_SCREEN sets the size (1280x800 by default, report 07 §5.1); CORTEX_BROWSER=0 starts
# the screen without Chromium.
set -eu

screen="${CORTEX_SCREEN:-1280x800}"
export DISPLAY=:1

# Process 1 ignores SIGTERM unless it says otherwise: stop everything this script started, then
# end with 0 (a clean stop). `kill 0` signals this script too, so the trap first ignores the
# signal; otherwise it would run itself again until the shell crashed (exit code 139).
trap 'trap "" TERM INT; kill 0; wait; exit 0' TERM INT

if [ -d /run/cortex-net ]; then
    cortex-net-relay &
fi

Xvnc :1 -geometry "$screen" -depth 24 -desktop cortex \
    -localhost -rfbport 5900 -SecurityTypes None -AlwaysShared &
xvnc=$!

tries=0
while [ ! -S /tmp/.X11-unix/X1 ]; do
    tries=$((tries + 1))
    if [ "$tries" -gt 100 ]; then
        echo "cortex-desktop: Xvnc did not start" >&2
        exit 1
    fi
    sleep 0.1
done

openbox &
if [ "${CORTEX_BROWSER:-1}" != 0 ]; then
    cortex-browser about:blank >/dev/null 2>&1 &
fi

wait "$xvnc"
