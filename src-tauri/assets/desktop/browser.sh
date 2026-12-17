#!/bin/sh
# Chromium as the agent machine runs it (copied into the image by Containerfile).
#
# Its own sandbox is on (R6.12): the machine keeps CAP_SYS_CHROOT, which Podman's seccomp profile
# needs before it allows the chroot the sandbox makes, and nested user namespaces work in a
# rootless container. Only when this host forbids user namespaces does it start without the
# sandbox, and it says so; the container is then the only boundary, as before R6.12.
#
# The network is the app's proxy (CORTEX_PROXY, set when the machine has network); without it
# there is none. Chromium's own background traffic (component and update checks, sync, pings,
# metrics) is off, so every domain the person is asked about is one a page or the agent asked
# for. /dev/shm is small in a container, so shared memory goes to /tmp. The profile lives in the
# agent's home, so sign-ins stay with the machine. GTK 4 draws Chromium's dialogs;
# without GL off it looks for OpenGL ES, which the image leaves out (there is no GPU), and aborts.
export GDK_DISABLE=gl
sandbox=""
if ! unshare -U true 2>/dev/null; then
    echo "cortex-browser: this host forbids user namespaces; Chromium runs without its sandbox" >&2
    sandbox="--no-sandbox --test-type"
fi
proxy=""
if [ -n "${CORTEX_PROXY:-}" ]; then
    proxy="--proxy-server=$CORTEX_PROXY"
fi
# shellcheck disable=SC2086 # the two flags are meant to split into words
exec chromium-browser \
    $sandbox $proxy \
    --disable-background-networking --disable-component-update --disable-sync \
    --disable-domain-reliability --no-pings --metrics-recording-only \
    --disable-dev-shm-usage \
    --no-first-run --no-default-browser-check \
    --password-store=basic \
    --user-data-dir="$HOME/.config/cortex-browser" \
    --start-maximized \
    "$@"
