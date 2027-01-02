#!/usr/bin/env bash
# Drives the real app like a user, under a virtual display.
#
# Against the test model (mock_model.py: a local stand-in for a cloud service, no network, no
# cost). These are the journeys CI runs, `run.sh ci`:
#   first-use   the first minutes in Portuguese: a gateway's model list in setup, a continued reply
#               with a failed search, nothing left in English, a code task that starts
#   first-run   the welcome a new person sees, in words without jargon; choosing "on this computer"
#               or a service; connecting the service; the first chat, sent and answered
#   compatible  choose an OpenAI-compatible server in setup and use it again after restarting
#   everyday    with a service set up: Privado on keeps a message from going out and keeps its
#               draft; a project's task shows in Hoje; a routine whose run fails says it failed;
#               a document written in a chat opens from the Biblioteca; a chart in an answer
#               (a widget) is drawn and drawn again when its chat opens again
#   live-runs   a `cortex-desktop -p` started beside the open app appears live in Activity next
#               to a routine of the app, offers controls, and becomes read-only when it finishes
#   local-day   a private chat with a local model and the five basic settings sections
#   routine-versions   two invocations in one chat resolve their own versions across a restart
#   open-run-output    from Today to one run's fifth file, its recorded version, and back to the same
#               button, by keyboard only, before and after a restart
#   turn-limit  a cost stop across two app processes, then one explicit Continue in the same task
#   image-endpoint  image setup, route failures, recovery and restart
#   message-bar  a press, the focus and a menu of the message box survive a drawing, and each button
#               acts on the chat, model, project and Private shown now
#   window-keys  Tab and Shift+Tab stay in the window that is open; fields of code and addresses in Arabic
#   message-buttons  a press, the focus and a menu of the buttons under a message survive a drawing
#   chat-list   a press, the focus, a menu and a drag in the list of chats survive a drawing
#   draft-recovery  rejected send restores both attachments and keeps later edits for retry; what
#               was written during a reply survives its failure, Stop and a restart, unsent
#               and work done outlives a service that goes away and Cortex closing meanwhile
#   canvas-recovery  an artifact with no default keychain, a repair, one Continue and one version
#   activity-gaps    with no keychain the activity log says it records nothing; with one, one entry
#               says between which times activity is missing
#   own-tools  a tool of the person's whose test cannot be checked: kept, marked, replaced after a yes;
#               a path in Arabic and the buttons of a page in a narrow window
#   chat-images   oversized paste, drop and file selection, local preview and delivery
#   app-mouse   a game made in a chat captures the mouse after a click and gives it back on Esc
#   app-check   an app made in a chat is tried before the turn ends, repaired, and never left worse
#   one-app     only one app runs in a chat, and a redrawn reply keeps it as it is
#   package   what only a packaged build can show (../package-smoke/run.sh): an app and a diagram
#             drawn, a sound played and recorded (needs pulseaudio; never this computer's microphone),
#             the system's programs started without the AppImage's libraries,
#             an old data folder kept, a newer one refused; only by name
#   package-isolation  what a package's commands can reach and whether they ask first; by name
#   app-storage an app keeps what it saved after Cortex is closed, alone, until cleared
#   reset       "Reset and restart…" clears the connections; encrypted chats and artifacts still open two
#               starts later, and stay as they are while the key is missing
#   app-downloads a click in an app opens the save dialog for its file, and nothing else does
#   sheet-formulas  a sheet calculates, is edited by keyboard and leaves as Excel with its formulas
#
# The same, by name only, as CI builds without the optional feature it needs:
#   animation-card  the approval of an animation's code, Decline and Private's refusal; a build
#               without `media-extra` is skipped
#
# The everyday suite, one part each (by name only; suite.sh runs the three side by side):
#   suite-return  what survives closing Cortex: Private, a chat's file, a reminder and a routine
#   suite-knows   what Cortex knows and where it goes: memory, projects, decisions, library, cost
#   suite-hands   what a person does: by keyboard, declining, deleting, editing, Notes
#
# Against a real local model, by name only (suite.sh --real runs the first three times). A running
# llama-server at CORTEX_REAL_URL serves CORTEX_REAL_MODEL, an id of the app's catalogue;
# local_server.py stands between the two and keeps what was asked:
#   suite-real     the everyday cases where the model makes a difference, judged also by its answer
#   requests-real  a dozen ordinary requests in Portuguese, measured; what they made is kept to be looked at
#
# With no model at all (also in `ci`, except perf):
#   projects    the project page (R4.1): creating a project opens it, its tabs by click and
#               keyboard, Back and Forward over tabs, instructions saved, a project fact, the
#               Chats tab against a seeded profile, and the Library's project scope (R4.8)
#   code-offline  the Code pillar without a model: the journey writes the tasks' changes itself
#   parallel    two code tasks at once against the test model, one waiting for an approval: the
#               sidebar, the board, Activity and the Agents badge all say "Needs you" for it
#   attempt-check  the app's own run of a code task's tests against the test model: the command
#               chosen, the wait, one correction, a result out of date, a changed test, Stop
#   automatic   Automatic in a code task against the test model: twenty steps with no card, one card
#               where nothing isolates the work, a push declined, a website allowed until the chat
#               reads from somewhere else, a permission taken back
#   automatic-routines  what a routine and Telegram may send with nobody at the app, against
#               stand-ins of a mail tool and of Telegram; a routine that sent by itself is asked about
#   private-and-keys  an imported agent's program runs only once it is turned on; a tool server
#               elsewhere and a command's network end when Private is turned on
#   allowed-folders  the folders kept by an earlier version: one question about a folder that was
#               allowed through a link, the list in Settings, and a folder with a link in its place
#   code-packages    what is known against the packages each repository uses, with no connection;
#               the page's states, its line on a project's page, and a task that waits for a yes
#   usage-context    the window "Usage and context" on made-up chats: its numbers, its states, a low
#               and a narrow window, the keyboard, Portuguese and Arabic
#   startup     the audit fixture and offline navigation through secondary pages
#   perf        the streaming-render measurement (docs/performance.md): a synthetic 20,000-character
#               answer replayed three times, the median written to $OUT/perf.json
#
# Against a real model, run by hand (CORTEX_TEST_PROVIDERS and the provider's key):
#   checklist   the manual checklist of docs/codebase-improvements-plan.md section 8, in the light
#               and dark themes (chat, stop, regenerate, edit, composer menus, modes, queue,
#               sources, settings, pages, search, language)
#   multitask   switching chats while answers run, drafts, unread, two answers at once, and
#               coming back after the app is killed mid-answer
#   adapt       what the user says about themselves in one chat is remembered, shown to them, and
#               used in the next chat without being said again
#   code        the Code pillar: three tasks in parallel in one repository, each in its worktree,
#               their statuses in the sidebar and on the board, approvals, a restore point, review,
#               PR, merge and cleanup (through a fake `gh`), and archiving
#
#   e2e/user-journeys/run.sh ci                       # what CI runs; no key, no network
#   e2e/user-journeys/run.sh ci-2                     # one of its three jobs (ci_shards below)
#   e2e/user-journeys/run.sh check-shards             # every journey is in one job's list
#   e2e/user-journeys/run.sh first-run                # or any one journey
#   CORTEX_TEST_PROVIDERS=path/to/providers.json DEEPSEEK_API_KEY=… e2e/user-journeys/run.sh checklist
#
# CORTEX_TEST_PROVIDERS is a chat/providers.json naming the model to use (its defaultModel); the
# key goes in the provider's usual environment variable, or in CORTEX_TEST_KEY when the file gives the
# OpenAI service another address. Each journey starts from an empty profile
# in a temporary folder, removed at the end; screenshots, results, the app's log and the test
# model's log go to $OUT (default: e2e/user-journeys/out). CORTEX_DRIVER_PORT (default 4444) is
# tauri-driver's port; the native driver takes the next one. Both must be free: a run stops, saying
# who has them, rather than drive another run's app. CORTEX_E2E_DISPLAY (default 99) is
# the first display number tried for the virtual display.
#
# Keys and the artifact store's at-rest key go to a Secret Service on the run's own session bus,
# never the user's keychain: the command in CORTEX_E2E_SECRETS when set (an in-memory one, for
# example), else gnome-keyring-daemon in a throwaway folder. Without either, no artifact is saved.
#
# Needs: xvfb-run, dbus-run-session, WebKitWebDriver (webkit2gtk-driver), tauri-driver
# (cargo install tauri-driver), python3 with selenium, gnome-keyring (or CORTEX_E2E_SECRETS), secret-tool, and a
# debug build (npm run build:webview && (cd src-tauri && cargo build)).
set -euo pipefail

which="${1:-all}"

# CI runs these journeys in three jobs side by side: `ci` is all of them, `ci-1` to `ci-3` one list
# each. Every journey of this file is in exactly one of these lists or in `outside_ci`, which
# check_shards holds to, so a new one cannot be forgotten. A journey runs in the order of its block
# below, not of this list; startup measures time, so its block is the last and it ends its job.
ci_shards=(
    "chat-images everyday local-day routine-versions open-run-output app-mouse app-storage reset app-downloads sheet-formulas"
    "draft-recovery canvas-recovery activity-gaps parallel attempt-check automatic automatic-routines private-and-keys allowed-folders code-packages folder-points usage-context performance first-use"
    "first-run compatible image-endpoint message-bar message-buttons chat-list window-keys own-tools one-app app-check live-runs code-offline turn-limit projects startup"
)
# suite.sh runs the three suite-* parts, in a step of its own in CI.
outside_ci="animation-card checklist multitask adapt history code perf suite-return suite-knows suite-hands package package-local package-isolation suite-real requests-real"

check_shards() {
    local script="$here/run.sh" blocks listed problems=""
    blocks=$({
        sed -n 's/^if wants \([a-z-]*\);.*/\1/p; s/^if \[ "$which" = \([a-z-]*\) \];.*/\1/p' "$script"
        sed -n 's/^for variant in \(.*\); do$/\1/p' "$script" | tr ' ' '\n'
    } | sort)
    listed=$(printf '%s ' "${ci_shards[@]}" "$outside_ci" | tr -s ' ' '\n' | sed '/^$/d' | sort)
    if [ "$blocks" != "$listed" ]; then
        problems=$(diff <(printf '%s\n' "$blocks") <(printf '%s\n' "$listed") | grep '^[<>]' || true)
        echo "run.sh: each journey must be in exactly one list of ci_shards, or in outside_ci." >&2
        echo "Lines with < have a block and no list; with > are listed twice or have no block:" >&2
        echo "$problems" >&2
        return 1
    fi
    if [ "$(sed -n 's/^if wants \([a-z-]*\);.*/\1/p' "$script" | tail -n 1)" != startup ]; then
        echo "run.sh: the block of startup must stay the last one, so that it ends its job." >&2
        return 1
    fi
}

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
case "$which" in
    checklist|multitask|adapt|code|all)
        : "${CORTEX_TEST_PROVIDERS:?set CORTEX_TEST_PROVIDERS to a providers.json naming the test model}" ;;
    first-run|compatible|draft-recovery|image-endpoint|message-bar|message-buttons|chat-list|window-keys|own-tools|everyday|live-runs|local-day|routine-versions|open-run-output|projects|code-offline|parallel|attempt-check|automatic|automatic-routines|private-and-keys|allowed-folders|code-packages|folder-points|usage-context|performance|turn-limit|perf|history|chat-images|canvas-recovery|activity-gaps|animation-card|app-mouse|app-check|one-app|app-storage|reset|app-downloads|sheet-formulas|startup|suite-return|suite-knows|suite-hands|first-use|package|package-local|package-isolation) ;;
    ci|ci-[1-3]|check-shards) ;;
    suite-real|requests-real)
        : "${CORTEX_REAL_URL:?set CORTEX_REAL_URL to a running llama-server}" "${CORTEX_REAL_MODEL:?set CORTEX_REAL_MODEL to its id in the catalogue}" ;;
    *) echo "unknown journey: $which" >&2; exit 2 ;;
esac
case "$which" in
    ci*|check-shards) check_shards || exit 1 ;;
esac
[ "$which" = check-shards ] && exit 0
export CORTEX_APP="${CORTEX_APP:-$root/src-tauri/target/debug/cortex-desktop}"
OUT="${OUT:-$here/out}"
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)
export CORTEX_DRIVER_PORT="${CORTEX_DRIVER_PORT:-4444}"
# For the report of an app that did not start (common.py).
export CORTEX_DRIVER_LOG="$OUT/driver.log"

# A tauri-driver already on the port would be taken for this run's, and drive another app. A
# driver that was just stopped gets a few seconds to let go.
need_free_ports() {
    local port holder
    for port in "$CORTEX_DRIVER_PORT" "$((CORTEX_DRIVER_PORT + 1))"; do
        for _ in $(seq 1 25); do
            python3 -c "import socket,sys; s=socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1); s.bind(('127.0.0.1', int(sys.argv[1])))" "$port" 2>/dev/null && continue 2
            sleep 0.2
        done
        holder=$(ss -ltnpH "sport = :$port" 2>/dev/null | grep -o 'users:.*' || true)
        echo "Port $port is in use by ${holder:-a process this run cannot see}. Stop it, or set CORTEX_DRIVER_PORT (it needs that port and the next)." >&2
        exit 1
    done
}

# A virtual display, then a session bus of the run's own: nothing reaches the user's desktop or
# keychain, and the bus ends with the run. It starts no service by itself (bus.conf).
if [ -z "${INSIDE_XVFB:-}" ]; then
    need_free_ports
    # `-n` before `-a`: xvfb-run reads them in order, and looks for a free display from that number
    # on. The other way round it takes the number even while the display before it is closing.
    INSIDE_XVFB=1 exec xvfb-run -n "${CORTEX_E2E_DISPLAY:-99}" -a -s "-screen 0 1440x900x24" "$0" "$@"
fi
if [ -z "${INSIDE_DBUS:-}" ]; then
    INSIDE_DBUS=1 exec dbus-run-session --config-file="$here/bus.conf" -- "$0" "$@"
fi
# This run's results only: a FAIL left from an earlier run must not fail this one.
: > "$OUT/summary.txt"

# What this run starts or makes, stopped and removed on the way out.
driver="" secrets="" watch="" mock="" sound="" homes=()
cleanup() {
    stop_driver
    if [ -n "$mock" ]; then kill "$mock" 2>/dev/null || true; fi
    if [ -n "$sound" ]; then kill "$sound" 2>/dev/null || true; fi
    stop_secrets
    for dir in "${homes[@]}"; do rm -rf "$dir"; done
}
trap cleanup EXIT

# What the bus answers to question $1 about its names, with the rest as its arguments.
ask_bus() {
    dbus-send --session --print-reply --dest=org.freedesktop.DBus /org/freedesktop/DBus "org.freedesktop.DBus.$1" "${@:2}"
}

start_secrets() {
    # The keychain of the person who runs this must be out of reach, also when the run's own ends.
    local names
    names=$(ask_bus ListActivatableNames && ask_bus ListNames) || { echo "The run's session bus does not answer." >&2; exit 1; }
    if grep -qE '"org\.(freedesktop\.secrets|gnome\.keyring|kde\.kwalletd)' <<< "$names"; then
        echo "This session bus has a keychain, or can start one, that is not the run's: nothing was started." >&2
        exit 1
    fi
    if [ -n "${CORTEX_E2E_SECRETS:-}" ]; then
        "$CORTEX_E2E_SECRETS" > "$OUT/secrets.log" 2>&1 &
        secrets=$!
    elif command -v gnome-keyring-daemon > /dev/null; then
        # Its login keyring is made, unlocked, in a throwaway folder; the password only opens it.
        local keys
        keys=$(mktemp -d)
        homes+=("$keys")
        printf 'cortex-e2e' | HOME="$keys" XDG_DATA_HOME="$keys" \
            gnome-keyring-daemon --foreground --components=secrets --control-directory="$keys" --unlock > "$OUT/secrets.log" 2>&1 &
        secrets=$!
    else
        echo "No Secret Service (set CORTEX_E2E_SECRETS or install gnome-keyring): no artifact is saved." >&2
        return
    fi
    for _ in $(seq 1 50); do
        if ask_bus NameHasOwner string:org.freedesktop.secrets 2>/dev/null | grep -q 'boolean true'; then
            watch_secrets &
            watch=$!
            return
        fi
        sleep 0.2
    done
    echo "The Secret Service did not start; see $OUT/secrets.log" >&2
    exit 1
}

# Ends the run when its keychain ends by itself: every later step would fail for that alone.
trap 'exit 1' USR1
watch_secrets() {
    while kill -0 "$secrets" 2>/dev/null; do sleep 0.2; done
    echo "FAIL  keychain: the test's own keychain ended during \`$which\`, so the run stops here. This is not a fault of the app; see $OUT/secrets.log" | tee -a "$OUT/summary.txt"
    # The shell stops as soon as the journey it waits for does.
    kill -USR1 $$
    pkill -TERM -P $$ -x python3
}

stop_secrets() {
    if [ -n "$watch" ]; then kill "$watch" 2>/dev/null || true; fi
    if [ -n "$secrets" ]; then
        kill "$secrets" 2>/dev/null || true
        wait "$secrets" 2>/dev/null || true
    fi
    watch="" secrets=""
}

# For a journey that starts and stops the keychain itself, in this folder (`Keyring`, common.py).
without_secrets() {
    stop_secrets
    CORTEX_E2E_KEYRING=$(mktemp -d)
    homes+=("$CORTEX_E2E_KEYRING")
    export CORTEX_E2E_KEYRING
}

# The test model, for the journeys that talk to one without a key.
start_mock() {
    [ -n "$mock" ] && return
    rm -f "$OUT/mock-port"
    python3 "$here/mock_model.py" "$OUT/mock-port" > "$OUT/mock-model.log" 2>&1 &
    mock=$!
    for _ in $(seq 1 50); do
        [ -s "$OUT/mock-port" ] && break
        sleep 0.1
    done
    export CORTEX_MOCK_URL="http://127.0.0.1:$(cat "$OUT/mock-port")"
}

# Saves key $2 for service $1 as Settings does, in the run's own keychain. One in the environment goes
# only to the service's own address, never to a test model or a gateway.
save_key() {
    [ -n "$secrets" ] || { echo "This journey saves a key and there is no Secret Service: see the message above." >&2; exit 1; }
    command -v secret-tool > /dev/null || {
        echo "secret-tool is missing: install libsecret-tools (Debian, Ubuntu) or libsecret (Fedora)." >&2
        exit 1
    }
    printf '%s' "$2" | secret-tool store --label=journey target default service io.github.morgadoo.cortex-desktop \
        username "connector:local:llm-provider:$1" application rust-keyring || exit 1
}

# An empty profile. `profile mock-new` points the OpenAI service at the test model without
# setting it up, as for a person who has not connected one yet; `profile mock` sets it up.
# `profile real` is for the journeys against a real model, and alone reads CORTEX_TEST_PROVIDERS.
profile() {
    export HOME
    HOME=$(mktemp -d)
    homes+=("$HOME")
    # Include the app, fake gh and all journey subprocesses in the fixture boundary.
    unset GIT_DIR GIT_WORK_TREE GIT_COMMON_DIR GIT_INDEX_FILE GIT_CONFIG GIT_CONFIG_COUNT GIT_CONFIG_PARAMETERS
    unset GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES GIT_TEMPLATE_DIR
    export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null GIT_CEILING_DIRECTORIES="$HOME"
    export GIT_AUTHOR_NAME=Journey GIT_COMMITTER_NAME=Journey GIT_AUTHOR_EMAIL=journey GIT_COMMITTER_EMAIL=journey
    export XDG_CONFIG_HOME="$HOME/.config" XDG_DATA_HOME="$HOME/.local/share"
    local dir="$XDG_CONFIG_HOME/io.github.morgadoo.cortex-desktop"
    mkdir -p "$dir/chat"
    echo '{"updateChecks":false}' > "$dir/diagnostics.json"
    # A v1 folder: without the manifest, a release build would set it aside as made before v1
    # (docs/data-formats.md). The formats it lacks are recorded at their current versions.
    echo '{"formatVersion":1,"formats":{}}' > "$dir/data-format.json"
    case "${1:-}" in
        mock-local)
            printf '{"providers":{"llamacpp":{"enabled":true,"baseUrl":"%s/v1","customModels":["test-model"]}},"defaultModel":"llamacpp/test-model"}\n' "$CORTEX_MOCK_URL" > "$dir/chat/providers.json" ;;
        mock-new)
            printf '{"providers":{"openai":{"baseUrl":"%s/v1"}}}\n' "$CORTEX_MOCK_URL" > "$dir/chat/providers.json" ;;
        mock)
            save_key openai sk-test-model
            printf '{"providers":{"openai":{"enabled":true,"hasKey":true,"baseUrl":"%s/v1","customModels":["test-model"]}},"defaultModel":"openai/test-model"}\n' \
                "$CORTEX_MOCK_URL" > "$dir/chat/providers.json" ;;
        local)
            # As if downloaded: local_server.py reads no file, the server behind it has the model.
            local model="$XDG_DATA_HOME/io.github.morgadoo.cortex-desktop/models/$CORTEX_REAL_MODEL"
            mkdir -p "$model"
            touch "$model/model.gguf" "$model/mmproj.gguf" "$model/.complete"
            printf '{"providers":{},"defaultModel":"local/%s"}\n' "$CORTEX_REAL_MODEL" > "$dir/chat/providers.json"
            export CORTEX_LLAMA_SERVER="$here/local_server.py" CORTEX_REAL_LOG="$OUT/model.jsonl" ;;
        real)
            [ -z "${CORTEX_TEST_KEY:-}" ] || save_key openai "$CORTEX_TEST_KEY"
            cp "$CORTEX_TEST_PROVIDERS" "$dir/chat/providers.json" ;;
    esac
}

# A sound server of the run's own, whose microphone is what its one speaker plays. The address is given
# also when it does not start, so that the app never opens the microphone of the person who runs this.
own_sound() {
    local dir
    dir=$(mktemp -d)
    homes+=("$dir")
    export PULSE_SERVER="unix:$dir/sound"
    HOME="$dir" XDG_RUNTIME_DIR="$dir" pulseaudio -n --daemonize=no --exit-idle-time=-1 --use-pid-file=no \
        -L "module-native-protocol-unix socket=$dir/sound auth-anonymous=1" -L "module-null-sink sink_name=speaker" \
        -L "module-remap-source source_name=microphone master=speaker.monitor" > "$OUT/sound.log" 2>&1 &
    sound=$!
}

# The app draws on the virtual display: X11 even when the session around it is Wayland (else the
# window opens on the user's desktop), no DMA-BUF renderer (Xvfb has no GPU), and the English
# interface the journeys read.
export GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1 LANG=en_US.UTF-8 LANGUAGE=en
unset WAYLAND_DISPLAY
start_driver() {
    need_free_ports
    # Give this driver and its children their own process group, even on a shared machine.
    setsid tauri-driver --port "$CORTEX_DRIVER_PORT" --native-port "$((CORTEX_DRIVER_PORT + 1))" \
        --native-driver "$(command -v WebKitWebDriver)" >> "$OUT/driver.log" 2>&1 &
    driver=$!
    # Ready once both accept connections: tauri-driver passes a session on to the native driver,
    # which may start after it.
    for _ in $(seq 1 150); do
        python3 -c "import socket,sys; [socket.create_connection(('127.0.0.1', int(p)), 1) for p in sys.argv[1:]]" "$CORTEX_DRIVER_PORT" "$((CORTEX_DRIVER_PORT + 1))" 2>/dev/null && return
        sleep 0.2
    done
}
# Ends tauri-driver and the app it started; with a journey's name, keeps the app's log under it.
stop_driver() {
    if [ -n "$driver" ]; then
        kill -- "-$driver" 2>/dev/null || true
        wait "$driver" 2>/dev/null || true
        driver=""
    fi
    local logs="${XDG_DATA_HOME:-/nonexistent}/io.github.morgadoo.cortex-desktop/logs"
    if [ -n "${1:-}" ] && [ -d "$logs" ]; then
        mkdir -p "$OUT/logs/$1"
        cp -r "$logs/." "$OUT/logs/$1/"
    fi
    sleep 1
}

# Whether journey `$1` is in this run.
wants() {
    [ "$which" = "$1" ] && return 0
    case "$which" in
        all) [ "$1" != code-offline ] ;;
        ci) [[ " ${ci_shards[*]} " == *" $1 "* ]] ;;
        ci-*) [[ " ${ci_shards[${which#ci-} - 1]} " == *" $1 "* ]] ;;
        *) return 1 ;;
    esac
}

# Define stop_driver before any setup failure can trigger the EXIT trap.
start_secrets
status=0
if wants first-run; then
    start_mock
    profile mock-new
    start_driver
    python3 "$here/first_run.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver first-run
fi
if wants compatible; then
    start_mock
    profile mock-new
    for visit in setup restart; do
        start_driver
        python3 "$here/compatible.py" "$OUT" "$visit" | tee -a "$OUT/summary.txt" || status=1
        stop_driver "compatible-$visit"
    done
fi
if wants image-endpoint; then
    start_mock
    profile mock
    start_driver
    python3 "$here/image_endpoint.py" "$OUT" run | tee -a "$OUT/summary.txt" || status=1
    sleep 3
    python3 "$here/image_endpoint.py" "$OUT" after-restart | tee -a "$OUT/summary.txt" || status=1
    stop_driver image-endpoint
fi
if wants message-bar; then
    start_mock
    profile mock
    start_driver
    python3 "$here/message_bar.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver message-bar
fi
if wants message-buttons; then
    start_mock
    profile mock
    start_driver
    python3 "$here/message_buttons.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver message-buttons
fi
if wants chat-list; then
    start_mock
    profile mock
    start_driver
    python3 "$here/chat_list.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver chat-list
fi
if wants window-keys; then
    start_mock
    profile mock
    start_driver
    python3 "$here/window_keys.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver window-keys
fi
if wants everyday; then
    start_mock
    profile mock
    start_driver
    python3 "$here/everyday.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver everyday
fi
if wants chat-images; then
    start_mock
    profile mock-local
    start_driver
    python3 "$here/chat_images.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver chat-images
fi
if wants draft-recovery; then
    start_mock
    profile mock-local
    start_driver
    python3 "$here/draft_recovery.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver draft-recovery
    # The app closes in the middle of a reply and opens again on the same profile.
    profile mock
    for phase in first reopened; do
        start_driver
        if ! python3 "$here/waiting_messages.py" "$OUT" "$phase" | tee -a "$OUT/summary.txt"; then
            status=1
            stop_driver "waiting-messages-$phase"
            break
        fi
        stop_driver "waiting-messages-$phase"
    done
fi
if wants canvas-recovery; then
    start_mock
    profile mock-local
    without_secrets
    start_driver
    python3 "$here/canvas_recovery.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver canvas-recovery
    start_secrets
fi
if wants activity-gaps; then
    start_mock
    profile mock-local
    without_secrets
    start_driver
    python3 "$here/activity_gaps.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver activity-gaps
    start_secrets
fi
if wants own-tools; then
    start_mock
    profile mock-local
    without_secrets
    start_driver
    python3 "$here/own_tools.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver own-tools
    start_secrets
fi
if wants app-mouse; then
    start_mock
    profile mock-local
    start_driver
    python3 "$here/app_mouse.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver app-mouse
fi
if wants app-check; then
    start_mock
    profile mock-local
    start_driver
    python3 "$here/app_check.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver app-check
fi
if wants one-app; then
    start_mock
    profile mock-local
    start_driver
    python3 "$here/one_app.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver one-app
fi
if wants app-storage; then
    start_mock
    profile mock-local
    for visit in save reopen; do
        start_driver
        python3 "$here/app_storage.py" "$OUT" "$visit" | tee -a "$OUT/summary.txt" || status=1
        stop_driver "app-storage-$visit"
    done
fi
if wants reset; then
    start_mock
    for encryption in on off; do
        profile mock
        for visit in before after later gone back; do
            start_driver
            if ! python3 "$here/reset.py" "$OUT" "$visit" "$encryption" | tee -a "$OUT/summary.txt"; then
                status=1
                stop_driver "reset-$encryption-$visit"
                break
            fi
            stop_driver "reset-$encryption-$visit"
        done
    done
fi
if wants app-downloads; then
    start_mock
    profile mock-local
    start_driver
    python3 "$here/app_downloads.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver app-downloads
fi
if wants sheet-formulas; then
    start_mock
    profile mock-local
    start_driver
    python3 "$here/sheet_formulas.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver sheet-formulas
fi
if [ "$which" = animation-card ]; then
    start_mock
    profile mock-local
    start_driver
    python3 "$here/animation_card.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver animation-card
fi
if [ "$which" = package ]; then
    # What only a packaged build can show (../package-smoke); CORTEX_PRE_V1 is for a debug build,
    # which leaves an old folder alone, and a release build ignores it.
    start_mock
    profile mock
    # The stand-ins of checks.py for two programs of the system.
    export PATH="$HOME/bin:$PATH"
    own_sound
    for visit in draw older newer back reset kept-1 kept-2; do
        # The reset starts from a profile with a service set up: the one before was left clean.
        [ "$visit" = reset ] && profile mock
        [ "$visit" = older ] && { export CORTEX_PRE_V1=move; python3 "$here/../package-smoke/checks.py" "$OUT" older-setup || status=1; }
        [ "$visit" = newer ] || start_driver
        python3 "$here/../package-smoke/checks.py" "$OUT" "$visit" | tee -a "$OUT/summary.txt" || status=1
        [ "$visit" = newer ] || stop_driver "package-$visit"
        unset CORTEX_PRE_V1
    done
fi
if [ "$which" = package-isolation ]; then
    # What a package's commands can reach (../package-smoke/isolation.py).
    start_mock
    profile mock
    python3 "$here/code_fixture.py" > /dev/null
    export PATH="$HOME/bin:$PATH"
    start_driver
    python3 "$here/../package-smoke/isolation.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver package-isolation
fi
if [ "$which" = package-local ]; then
    # smoke.py on a throwaway profile: no model, then a real local one. package-smoke/run.sh
    # starts this with the network cut off.
    : "${CORTEX_SMOKE_MODEL:?a small GGUF file that stands in for a downloaded model}"
    start_mock
    profile mock
    # `profile mock` saved a key, so the Secret Service on this run's bus is the run's own.
    CORTEX_SMOKE_THROWAWAY_HOME=1 CORTEX_SMOKE_THROWAWAY_KEYCHAIN=1 python3 "$here/../release-smoke/smoke.py" --app "$CORTEX_APP" --out "$OUT" \
        --model "$CORTEX_SMOKE_MODEL" --phases welcome,chat,nomodel,private \
        --native-driver "$(command -v WebKitWebDriver)" || status=1
fi
if wants live-runs; then
    start_mock
    profile mock
    start_driver
    python3 "$here/live_runs.py" "$OUT" ${CORTEX_E2E_SHOTS:+"$CORTEX_E2E_SHOTS"} | tee -a "$OUT/summary.txt" || status=1
    stop_driver live-runs
fi

if wants local-day; then
    start_mock
    profile mock-local
    start_driver
    python3 "$here/local_day.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver local-day
fi
if wants routine-versions; then
    start_mock
    profile mock-local
    for phase in run restart; do
        start_driver
        python3 "$here/routine_versions.py" "$OUT" "$phase" | tee -a "$OUT/summary.txt" || status=1
        stop_driver "routine-versions-$phase"
    done
fi
if wants open-run-output; then
    start_mock
    profile mock-local
    mkdir -p "$HOME/Garden" "$XDG_CONFIG_HOME/io.github.morgadoo.cortex-desktop/accounts/local"
    printf '{"filesystem_allowed_roots":["%s/Garden"]}\n' "$HOME" \
        > "$XDG_CONFIG_HOME/io.github.morgadoo.cortex-desktop/accounts/local/settings.json"
    for phase in run restart; do
        start_driver
        python3 "$here/open_run_output.py" "$OUT" "$phase" | tee -a "$OUT/summary.txt" || status=1
        stop_driver "open-run-output-$phase"
    done
fi
if wants checklist; then
    for theme in light dark; do
        profile real
        start_driver
        python3 "$here/checklist.py" "$OUT" "$theme" | tee -a "$OUT/summary.txt" || status=1
        stop_driver "checklist-$theme"
    done
fi
if wants multitask; then
    profile real
    start_driver
    python3 "$here/multitask.py" "$OUT" run | tee -a "$OUT/summary.txt" || status=1
    sleep 3
    python3 "$here/multitask.py" "$OUT" after-restart | tee -a "$OUT/summary.txt" || status=1
    stop_driver multitask
fi
if wants adapt; then
    profile real
    start_driver
    python3 "$here/adapt.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver adapt
fi
if [ "$which" = history ]; then
    profile
    start_driver
    HISTORY_DRIVER="$driver" python3 "$here/history.py" | tee -a "$OUT/summary.txt" || status=1
    stop_driver history
fi
if wants perf; then
    profile
    start_driver
    python3 "$here/perf.py" "$OUT" light | tee -a "$OUT/summary.txt" || status=1
    stop_driver perf
fi
for variant in code code-offline; do
    if wants "$variant"; then
        if [ "$variant" = code ]; then profile real; else profile; fi
        # A repository with a bare remote, a fake `gh` and the repository approved for Code.
        python3 "$here/code_fixture.py" > /dev/null
        export PATH="$HOME/bin:$PATH"
        start_driver
        python3 "$here/code.py" "$OUT" "$([ "$variant" = code ] && echo model || echo offline)" | tee -a "$OUT/summary.txt" || status=1
        stop_driver "$variant"
    fi
done
if wants first-use; then
    start_mock
    profile mock-new
    python3 "$here/code_fixture.py" > /dev/null
    export PATH="$HOME/bin:$PATH"
    start_driver
    python3 "$here/first_use.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver first-use
fi
if wants parallel; then
    start_mock
    profile mock
    python3 "$here/code_fixture.py" api > /dev/null
    export PATH="$HOME/bin:$PATH"
    start_driver
    python3 "$here/parallel.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver parallel
fi
if wants attempt-check; then
    start_mock
    profile mock
    python3 "$here/code_fixture.py" > /dev/null
    export PATH="$HOME/bin:$PATH"
    start_driver
    python3 "$here/attempt_check.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver attempt-check
fi
if wants automatic; then
    start_mock
    usual_path=$PATH
    for place in isolated open; do
        profile mock
        python3 "$here/code_fixture.py" > /dev/null
        if [ "$place" = open ]; then
            # What the app would isolate with is found first here, and does not work.
            for program in bwrap podman flatpak-spawn distrobox-host-exec; do
                printf '#!/bin/sh\nexit 1\n' > "$HOME/bin/$program"
                chmod +x "$HOME/bin/$program"
            done
        fi
        # The website's cards come before a browser starts, and this one opens nothing.
        CORTEX_BROWSER=/bin/true PATH="$HOME/bin:$usual_path" start_driver
        python3 "$here/automatic.py" "$OUT" "$place" | tee -a "$OUT/summary.txt" || status=1
        stop_driver "automatic-$place"
    done
fi
if wants automatic-routines; then
    start_mock
    profile mock
    python3 "$here/automatic_routines.py" "$OUT" prepare
    CORTEX_TELEGRAM_API="http://127.0.0.1:$(python3 -c "import socket; s = socket.socket(); s.bind(('127.0.0.1', 0)); print(s.getsockname()[1])")"
    export CORTEX_TELEGRAM_API
    start_driver
    python3 "$here/automatic_routines.py" "$OUT" run | tee -a "$OUT/summary.txt" || status=1
    stop_driver automatic-routines
    unset CORTEX_TELEGRAM_API
fi
if wants private-and-keys; then
    start_mock
    # A model that counts as on this computer: with Private on no other one answers.
    profile mock-local
    python3 "$here/code_fixture.py" > /dev/null
    PATH="$HOME/bin:$PATH" start_driver
    python3 "$here/private_and_keys.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver private-and-keys
fi
if wants allowed-folders; then
    start_mock
    profile mock
    python3 "$here/allowed_folders.py" "$OUT" prepare
    start_driver
    python3 "$here/allowed_folders.py" "$OUT" run | tee -a "$OUT/summary.txt" || status=1
    stop_driver allowed-folders
fi
if wants code-packages; then
    start_mock
    profile mock-local
    python3 "$here/code_packages.py" "$OUT" prepare
    start_driver
    python3 "$here/code_packages.py" "$OUT" run | tee -a "$OUT/summary.txt" || status=1
    stop_driver code-packages
fi
if wants folder-points; then
    start_mock
    profile mock
    python3 "$here/folder_points.py" "$OUT" prepare
    start_driver
    python3 "$here/folder_points.py" "$OUT" run | tee -a "$OUT/summary.txt" || status=1
    stop_driver folder-points
fi
if wants performance; then
    start_mock
    profile mock
    python3 "$here/code_fixture.py" > /dev/null
    PATH="$HOME/bin:$PATH" start_driver
    python3 "$here/performance.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver performance
fi
if wants usage-context; then
    start_mock
    profile mock
    python3 "$here/usage_context.py" "$OUT" prepare
    start_driver
    python3 "$here/usage_context.py" "$OUT" run | tee -a "$OUT/summary.txt" || status=1
    stop_driver usage-context
fi
if wants turn-limit; then
    start_mock
    profile mock
    python3 "$here/code_fixture.py" > /dev/null
    # Keep one disposable profile and mock, but restart the driver and app together.
    for phase in first reopened; do
        PATH="$HOME/bin:$PATH" start_driver
        if ! python3 "$here/turn_limit.py" "$OUT" "$phase" | tee -a "$OUT/summary.txt"; then
            status=1
            stop_driver "turn-limit-$phase"
            break
        fi
        stop_driver "turn-limit-$phase"
    done
fi
if wants projects; then
    profile
    start_driver
    python3 "$here/projects.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver projects
fi
if [ "$which" = suite-return ]; then
    start_mock
    profile mock
    for phase in before after private; do
        start_driver
        python3 "$here/suite_return.py" "$OUT" "$phase" | tee -a "$OUT/summary.txt" || status=1
        stop_driver "suite-return-$phase"
    done
fi
if [ "$which" = suite-knows ]; then
    start_mock
    profile mock
    start_driver
    python3 "$here/suite_knows.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver suite-knows
fi
if [ "$which" = suite-hands ]; then
    start_mock
    profile mock
    python3 "$here/code_fixture.py" > /dev/null
    export PATH="$HOME/bin:$PATH"
    start_driver
    python3 "$here/suite_hands.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver suite-hands
fi
if [ "$which" = suite-real ]; then
    rm -f "$OUT/model.jsonl" "$OUT/carried.json"
    profile local
    python3 "$here/code_fixture.py" > /dev/null
    export PATH="$HOME/bin:$PATH"
    for phase in before after private; do
        start_driver
        python3 "$here/suite_real.py" "$OUT" "$phase" | tee -a "$OUT/summary.txt" || status=1
        stop_driver "suite-real-$phase"
    done
fi
if [ "$which" = requests-real ]; then
    rm -f "$OUT/model.jsonl"
    profile local
    export LANG=pt_PT.UTF-8 LANGUAGE=pt
    start_driver
    python3 "$here/requests_real.py" "$OUT" | tee -a "$OUT/summary.txt" || status=1
    stop_driver requests-real
fi
# Last: it measures time.
if wants startup; then
    profile
    start_driver
    python3 "$here/startup.py" | tee -a "$OUT/summary.txt" || status=1
    stop_driver startup
fi
# A journey that stopped before printing a step has no FAIL line; its exit status still counts.
if grep -q '^FAIL' "$OUT/summary.txt"; then status=1; fi
exit $status
