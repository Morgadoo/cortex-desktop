#!/bin/sh
# Chromium as the agent machine runs it (copied into the image by Containerfile).
#
# The container is the sandbox: Chromium's own sandbox needs user namespaces, which a rootless
# container without capabilities does not give it. /dev/shm is small in a container, so shared
# memory goes to /tmp. The profile lives in the agent's home, so sign-ins stay with the machine.
# GTK 4 draws Chromium's dialogs; without GL off it looks for OpenGL ES, which the image leaves
# out (there is no GPU), and aborts.
export GDK_DISABLE=gl
exec chromium-browser \
    --no-sandbox --test-type \
    --disable-dev-shm-usage \
    --no-first-run --no-default-browser-check \
    --password-store=basic \
    --user-data-dir="$HOME/.config/cortex-browser" \
    --start-maximized \
    "$@"
