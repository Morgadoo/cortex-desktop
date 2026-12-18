#!/usr/bin/env bash
# Runs one harness on a set of benchmark tasks through Harbor, in podman, behind meter.py.
#
#   e2e/harness-bench/run.sh <cortex|oppi|pi> <tb|deepswe> <job-name> [task ...]
#
# Needs: Harbor 0.29 in $HB_VENV, the task repositories in $HB_HOME/research (tb21 at the
# leaderboard's commit d49e28f1, deepswe task folders), the Oppi clone for reference runs, the
# Cortex bundle (bundle.sh) and meter.py listening on $HB_METER_PORT. Results go to
# $HB_HOME/runs/<job-name>. Defaults follow the leaderboard: GLM-5.3-Flash, effort set by the
# meter, one attempt (-k) per task here (the leaderboard runs 3).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
HB_HOME="${HB_HOME:-$HOME/.cache/cortex-agents/harness-bench}"
HB_VENV="${HB_VENV:-$HB_HOME/research/.venv}"
HB_METER_PORT="${HB_METER_PORT:-18787}"
HB_MODEL="${HB_MODEL:-zai-glm-5-3-flash}"
HB_ATTEMPTS="${HB_ATTEMPTS:-1}"
HB_CONCURRENT="${HB_CONCURRENT:-3}"
harness="$1" bench="$2" job="$3"; shift 3
case "$bench" in
  tb) tasks="$HB_HOME/research/tb21/tasks" ;;
  deepswe) tasks="$HB_HOME/research/tasks/deepswe11" ;;
  *) echo "bench: tb or deepswe" >&2; exit 1 ;;
esac
include=()
for t in "$@"; do include+=(-i "$t"); done
export METER_KEY=placeholder   # the real key stays in the meter, on this side
# Podman prints a banner on every `compose` call, which Harbor would read as command output.
export PODMAN_COMPOSE_WARNING_LOGS=false
# Short image names (the egress sidecar's) resolve to Docker Hub, for this run only.
export CONTAINERS_REGISTRIES_CONF="$here/registries.conf"
export PYTHONPATH="$here:$HB_HOME/research/oppi${PYTHONPATH:+:$PYTHONPATH}"
common=(-e podman -p "$tasks" "${include[@]}" -k "$HB_ATTEMPTS" -n "$HB_CONCURRENT" -r 0
  -o "$HB_HOME/runs" --job-name "$job" -m "openai/$HB_MODEL"
  --base-url "http://host.containers.internal:$HB_METER_PORT/v1" --api-key-name METER_KEY
  --api-format openai_chat_completions --agent-setup-timeout-multiplier 3)
case "$harness" in
  cortex) agent=(--agent-import-path cortex_harbor:CortexDesktop) ;;
  oppi) agent=(--agent-import-path cortex_harbor:MeteredOppi --ak model_api=openai-completions
      --ak version=1.2.0 --ak reasoning_effort=high --ae HLB_CONTEXT_WINDOW=200000
      --ae HLB_MAX_OUTPUT_TOKENS=32768 --ae HLB_INPUT_MODALITIES=text) ;;
  pi) agent=(--agent-import-path cortex_harbor:MeteredPi --ak model_api=openai-completions
      --ak version=1.2.0 --ak reasoning_effort=high --ae HLB_CONTEXT_WINDOW=200000
      --ae HLB_MAX_OUTPUT_TOKENS=32768 --ae HLB_INPUT_MODALITIES=text) ;;
  *) echo "harness: cortex, oppi or pi" >&2; exit 1 ;;
esac
exec "$HB_VENV/bin/harbor" run "${common[@]}" "${agent[@]}"
