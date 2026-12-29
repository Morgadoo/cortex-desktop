#!/usr/bin/env bash
# The everyday suite (change `eval-suite-everyday`): nineteen cases a person relies on from one day
# to the next, against the test model, judged by what was saved. Its three parts run side by side,
# each with its own profile, driver ports and display (run.sh makes them).
#
#   e2e/user-journeys/suite.sh
#   e2e/user-journeys/suite.sh --real       eleven of them against a real local model, three times
#
# CORTEX_APP picks the binary, as for run.sh: a debug build or a release one. OUT (default:
# out/suite) gets each part's log and report/<case>/report.json with the state the case read.
# CORTEX_SUITE_PORT (default 4691) is the first of six ports, CORTEX_SUITE_DISPLAY (default 250)
# the first of three displays.
#
# --real needs a running llama-server (CORTEX_REAL_URL, and CORTEX_REAL_KEY when it has a key) that
# serves CORTEX_REAL_MODEL, an id of the app's catalogue; see local_server.py. Its runs go one after
# another, since they share the model. A model does not say the same twice: the tally is a
# measurement to compare, not a check for CI. CORTEX_REAL_TIMES changes the three.
set -uo pipefail

here=$(cd "$(dirname "$0")" && pwd)
OUT="${OUT:-$here/out/suite}"
port="${CORTEX_SUITE_PORT:-4691}"
display="${CORTEX_SUITE_DISPLAY:-250}"
if [ "${1:-}" = --real ]; then
    OUT="$OUT-real"
    runs=()
    for n in $(seq "${CORTEX_REAL_TIMES:-3}"); do
        runs+=("run-$n")
        rm -rf "${OUT:?}/run-$n"
        OUT="$OUT/run-$n" CORTEX_DRIVER_PORT="$port" CORTEX_E2E_DISPLAY="$display" "$here/run.sh" suite-real || true
    done
    exec python3 -B "$here/suite.py" --tally "$OUT" "${runs[@]}"
fi
parts=(return knows hands)
# Reports of an earlier run must not stand in for a part that did not get this far.
for part in "${parts[@]}"; do rm -rf "${OUT:?}/$part"; mkdir -p "$OUT/$part"; done

started=$SECONDS
pids=()
for i in "${!parts[@]}"; do
    OUT="$OUT/${parts[$i]}" CORTEX_DRIVER_PORT=$((port + 2 * i)) CORTEX_E2E_DISPLAY=$((display + i)) \
        "$here/run.sh" "suite-${parts[$i]}" > "$OUT/${parts[$i]}/run.log" 2>&1 &
    pids+=($!)
done
status=0
for i in "${!parts[@]}"; do
    wait "${pids[$i]}" || { status=1; echo "suite-${parts[$i]} failed; the end of $OUT/${parts[$i]}/run.log:"; tail -n 15 "$OUT/${parts[$i]}/run.log"; }
done
python3 -B "$here/suite.py" --summary "$OUT" "${parts[@]}" || status=1
echo "The suite took $((SECONDS - started)) s."
exit $status
