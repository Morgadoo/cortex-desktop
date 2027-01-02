#!/usr/bin/env bash
# Proves one built Linux package (change `linux-package-smoke`) on throwaway profiles: the essential
# journeys, the everyday suite and what only a package can show, then one result file.
#
#   e2e/package-smoke/run.sh PACKAGE [OUT]     PACKAGE: an AppImage, an executable that starts one,
#                                              or a Flatpak bundle
#
# A Flatpak bundle must already be installed in an installation made for the proof, never in the
# person's own, named by CORTEX_FLATPAK_DIR (flatpak-app.sh says what it holds):
#   mkdir -p $D/installation $D/run $D/tmp && chmod 700 $D/run
#   export FLATPAK_USER_DIR=$D/installation
#   flatpak remote-add --user flathub https://dl.flathub.org/repo/flathub.flatpakrepo
#   flatpak install --user --bundle Cortex.flatpak      # brings the GNOME runtime
# Removing $D removes all of it. The part "local" is not run for a Flatpak.
#
# An AppImage brings its own WebKit, which only a WebKitWebDriver of the same version can drive: with
# another one every step says that the app did not start. CORTEX_SMOKE_DRIVER names the
# webdriver.tar.gz that CI builds beside the AppImage; without it, this system's driver is used.
#
# Needs what e2e/user-journeys/run.sh needs, and pulseaudio, for a speaker and a microphone of the run's own. Ports from CORTEX_SMOKE_PORT (default 4681, two) and
# CORTEX_SUITE_PORT, displays from CORTEX_SMOKE_DISPLAY (default 240) and CORTEX_SUITE_DISPLAY.
# CORTEX_SMOKE_MODEL, a small GGUF, adds the part "local": no model, then an answer from that one, in
# a network namespace with nothing but this computer. CORTEX_SMOKE_STEPS picks the parts (default
# "journeys suite package", and "local" with a model). Nothing is installed.
set -uo pipefail

here=$(cd "$(dirname "$0")" && pwd)
journeys="$here/../user-journeys"
package=$(realpath "${1:?usage: e2e/package-smoke/run.sh PACKAGE [OUT]}")
out=$(realpath -m "${2:-$here/out}")
app="$package"
flatpak=""
case "$package" in
    *.flatpak)
        : "${CORTEX_FLATPAK_DIR:?the folder of the installation made for this proof (see the top of $0)}"
        flatpak=1
        app="$here/flatpak-app.sh"
        # A Flatpak does not share /tmp: the throwaway homes go under the installation's folder.
        CORTEX_SMOKE_TMP="${CORTEX_SMOKE_TMP:-$CORTEX_FLATPAK_DIR/tmp}"
        mkdir -p "$CORTEX_SMOKE_TMP" ;;
    *) [ -x "$package" ] || { echo "not an executable package: $package" >&2; exit 2; } ;;
esac
# An AppImage without FUSE unpacks itself at each start.
export CORTEX_APP="$app" APPIMAGE_EXTRACT_AND_RUN=1
export CORTEX_DRIVER_PORT="${CORTEX_SMOKE_PORT:-4681}" CORTEX_E2E_DISPLAY="${CORTEX_SMOKE_DISPLAY:-240}"
rm -rf "$out"
mkdir -p "$out"
# The throwaway homes and the unpacked AppImage (over half a gigabyte) go to a folder of this run's,
# removed at the end: the drivers are stopped hard, so the AppImage cannot clean up after itself.
tmp=$(mktemp -d "${CORTEX_SMOKE_TMP:-${TMPDIR:-/tmp}}/cortex-smoke.XXXXXX")
export TMPDIR="$tmp"
trap 'rm -rf "$tmp"' EXIT
if [ -n "${CORTEX_SMOKE_DRIVER:-}" ]; then
    mkdir "$tmp/webdriver"
    tar -xzf "$CORTEX_SMOKE_DRIVER" -C "$tmp/webdriver" || exit 2
    export PATH="$tmp/webdriver:$PATH"
    WebKitWebDriver --help > /dev/null 2>&1 || { echo "the driver in $CORTEX_SMOKE_DRIVER does not run here" >&2; exit 2; }
fi

rows=""
full=""
step() { # name, command...
    local name=$1 start=$SECONDS result=pass
    shift
    echo "== $name"
    "$@" > "$out/$name.log" 2>&1 || result=FAIL
    grep -E '^(pass|FAIL)' "$out/$name.log"
    # A full disk or quota makes steps fail that have nothing wrong with them: say so.
    if [ "$result" = FAIL ] && grep -rqsE 'Disk quota exceeded|No space left on device' "$out"; then
        full="Some steps ran with no room to write (see the logs): free space, or set CORTEX_SMOKE_TMP, and run again."
    fi
    rows+="| $name | $result | $((SECONDS - start)) s | $name.log |"$'\n'
}

default="journeys suite package"
[ -n "${CORTEX_SMOKE_MODEL:-}" ] && [ -z "$flatpak" ] && default="$default local"
for part in ${CORTEX_SMOKE_STEPS:-$default}; do
    case "$part" in
        journeys)
            for journey in first-run everyday projects one-app app-storage app-mouse reset; do
                step "$journey" env OUT="$out/$journey" "$journeys/run.sh" "$journey"
            done ;;
        suite) step everyday-suite env OUT="$out/suite" "$journeys/suite.sh" ;;
        package) step package env OUT="$out/package" "$journeys/run.sh" package ;;
        local)
            # A network of its own with only this computer in it, shown to be so before it is used.
            step no-network unshare --user --map-current-user --keep-caps --net sh -c \
                'ip link set lo up && ! curl -sS -m 5 https://example.com'
            step local env OUT="$out/local" unshare --user --map-current-user --keep-caps --net sh -c \
                'ip link set lo up && exec setpriv --inh-caps=-all --ambient-caps=-all -- "$0" package-local' "$journeys/run.sh" ;;
        *) echo "unknown part: $part" >&2; exit 2 ;;
    esac
done

repo="$here/../.."
{
    echo "# Package proof"
    echo
    echo "- File: $(basename "$package"), $(du -h "$package" | cut -f1)"
    echo "- SHA-256: $(sha256sum "$package" | cut -d' ' -f1)"
    echo "- Commit: ${CORTEX_SMOKE_COMMIT:-$(git -C "$repo" rev-parse --short HEAD)}"
    echo "- Built: ${CORTEX_SMOKE_BUILT:-not said (set CORTEX_SMOKE_BUILT)}"
    echo "- Driver: WebKitWebDriver $(cat "$tmp/webdriver/VERSION" 2>/dev/null || echo "of this system")"
    echo "- A package built outside CI proves the procedure; the one to hand over comes from CI."
    echo "- Every step ran with no tray host: the virtual display has none, so no tray icon could be shown."
    echo
    echo "| Step | Result | Time | Log |"
    echo "|---|---|---|---|"
    printf '%s' "$rows"
    [ -z "$full" ] || printf '\n%s\n' "$full"
    echo
    echo "## Not run"
    echo
    echo "- A migration restored from data-backups: no format has a second version yet."
    grep -q '| local |' <<< "$rows" || echo "- A local model with the network off (set CORTEX_SMOKE_MODEL)."
} > "$out/result.md"
cat "$out/result.md"
! grep -q '| FAIL |' "$out/result.md"
