## 1. Headless code run

- [x] 1.1 `chat/cli/headless_code.rs`: `--code`, `--task-file`, `--unattended-container`, `--keep`, `--prices`; container check; worktree and container setups; the turn in Automático with the code tools; `report.json`
- [x] 1.2 `HeadlessHost`: Code folders, and approve only in a container; `FilesystemConnector::headless`, `BashConnector::headless`; `stuck::NUDGE_MARK`
- [x] 1.3 Tests: prices, the container marker, the stuck guard replay, the flags, only a container run approves, a worktree run set up and taken down

## 2. Harbor kit

- [x] 2.1 `e2e/harness-bench/bundle.sh`: the binary with its libraries and loader
- [x] 2.2 `e2e/harness-bench/meter.py`: tokens by trial, one effort, a budget, the key kept on the host, the gateway's differences smoothed
- [x] 2.3 `e2e/harness-bench/cortex_harbor.py` (Harbor 0.29 installed agent; metered Oppi and Pi) and `run.sh`
- [x] 2.4 Smoke: `fix-git` passes for Cortex and for Oppi in podman
- [x] 2.5 The meter asks for a token of the run (`METER_TOKEN`), sends a streamed call's headers at once with a keep-alive every 10 s, and retries the gateway's 5xx on its side; `summarize.py` leaves endpoint failures out of the count; `analyze.py` measures failure signals per trial

## 3. Pilot and document

- [x] 3.1 Pilot on GLM-5.3-Flash (high effort): 10 Terminal-Bench 2.1 tasks (3 attempts) and 10 DeepSWE v1.1 tasks (1–2 attempts), Cortex and Oppi, under a 15 USD cap
- [x] 3.1a Cortex with Opus 5.5 on the DeepSWE tasks, under its own 25 USD cap (reached before any trial finished; the partial trajectories feed the comparison)
- [x] 3.2 `docs/medir-o-agente.md`: method, one command, pilot table, failure causes, top 5 improvements, cost of a full run, caveats
- [x] 3.3 Plan rows R13.1–R13.3

## 4. Checks

- [x] 4.1 No new user-facing string (nothing to translate)
- [x] 4.2 CONTRIBUTING "Before you push", `scripts/check-network.py`, `measure-plan.py --check`, `LC_ALL=C generate-types.sh --check`, `generate-commands.py --check`, `openspec validate harness-bench --strict`
