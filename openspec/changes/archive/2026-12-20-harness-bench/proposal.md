## Why

Roadmap phase **R13** (agents that work better), packages **R13.1 `eval-suite-code`** and the measuring base of R13.3, from `docs/roadmap-agentes.md` §3.0 and the harness study (`.git/claude-tools/harness-lessons.md` §1 and §5, proposal T16). The owner asked to measure Cortex's code agent with the Harness Leaderboard's own method (https://huggingface.co/spaces/harness-hub/harness-leaderboard), on the same models, and to compare it with the board's top harness, Pi with the Oppi plugin.

Today the agent cannot be measured from outside: `cortex-desktop -p` has only read tools, the eval suites check tools and facts but not a finished code task, and nothing runs the code agent inside another program's container. Without a number, every change to the agent (R3.19, R13.4, R13.7) is judged by feel.

## What Changes

- **A headless code run.** `cortex-desktop -p --code <dir> --task-file t.md` runs one code-task turn with no window on the app's own loop and code tools (read, search, edit with ambiguous-edit refusal, `run`, background commands, the stuck guard), in Automático with nobody to ask, and writes `report.json`: model calls, tool calls with each step, failed calls, stuck-guard nudges and stop, tokens (input, output, cached), cost (the provider's and, with `--prices`, at given prices), time and the final message. Limits as `-p`: `--max-turns`, `--max-tokens`, `--max-price`, `--time-limit`.
- **Two places.** On this computer (the default) the run works in a temporary git worktree of the folder, with a throwaway data folder, its commands in the code task's sandbox, and anything that would ask refused. `--unattended-container` lets a run work in the folder itself, reach the whole container and answer every card yes; it is refused unless a container runtime's marker (`/.dockerenv`, `/run/.containerenv`) is present. The desktop app's approvals do not change.
- **A Harbor adapter and a benchmark kit** under `e2e/harness-bench/`: `bundle.sh` packs the binary with its own libraries and loader so it runs in any task image; `cortex_harbor.py` is a Harbor 0.29 installed agent (and metered wrappers of Oppi's own Pi/Oppi adapters); `meter.py` is a metering proxy, like the leaderboard's, that counts every harness's tokens the same way, enforces one reasoning effort and a spending cap, and keeps the gateway key out of the containers; `run.sh` runs one harness on a task list.
- **A pilot and a document.** `docs/medir-o-agente.md` (pt-PT): how the board measures, how to run ours, the pilot's table against the same-machine reference and the board's published numbers, the failure causes from the trajectories, the five improvements they point to, the cost of a full run, and the caveats.

## Capabilities

### New Capabilities

- `code/headless-runs`: a code task run from the command line, with no window, on this computer or in a disposable container, and its report.

## Impact

- Rust: `chat/cli/headless_code.rs` (new), `chat/cli/headless.rs` (flags), `chat/turn/headless_host.rs` (approve in a container only; Code folders), `tools/connectors/{filesystem,bash}.rs` (headless constructors), `cortex-kernel/stuck.rs` (`NUDGE_MARK`).
- New files: `e2e/harness-bench/` (Python and shell, outside the app), `docs/medir-o-agente.md`.
- No new dependency, Tauri command, setting, user-facing string or process-wide static. The headless run reaches the network only through the model connection every chat uses.
- Depends on R3.19 (`dogfood-fixes-1`): the stuck guard, ambiguous-edit refusal, code-task limits and cached-token count; this branch is based on it.

## Out of scope

- The full R13.1 suite of 15 tasks from our own history, and R13.2 (everyday tasks): next, on this runner.
- A full leaderboard run (195 tasks × 3 attempts) and a submission to the board: costed in the document, not run.
- A static (musl) build of the app for containers: the bundle with its own loader is enough for Linux x86-64 task images.
- Changing the agent from what the pilot found: the document lists the improvements; they go to R13.4 and R13.7.
