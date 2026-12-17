#!/bin/sh
# The agent machine's screen (copied into the image by Containerfile): Xvnc on display :1,
# openbox, and Chromium. The container lives as long as Xvnc does.
#
# VNC listens on 127.0.0.1:5900 inside the container only, without a password: the machine has
# no network of its own to reach it from (R6.3 starts it with `--network none`), and the live
# view (R6.5) replaces this with a socket and a per-session password.
#
# CORTEX_SCREEN sets the size (1280x800 by default, report 07 §5.1); CORTEX_BROWSER=0 starts
# the screen without Chromium.
set -eu

screen="${CORTEX_SCREEN:-1280x800}"
export DISPLAY=:1

# Process 1 ignores SIGTERM unless it says otherwise: stop everything this script started.
trap 'kill 0' TERM INT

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
