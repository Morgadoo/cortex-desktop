# Tasks: external-agents-per-task

## 1. Drivers without a window (design D2, D3, D4, D6)

- [x] 1.1 `models/acp.rs`: `RunSpec`/`Prompt`; `drive` reads `loadSession`, sends `session/load` for a stored id (replay hidden), falls back to `session/new` with the full prompt (`Unsupported` / `Failed`); reads usage (`session/prompt` result, `token_usage`, `usage_update.cost`); the filtered environment; `run(app, …)` removed
- [x] 1.2 `models/agent_cli.rs`: JSON output and resume flags for Claude Code and Codex; parse session id, text and usage; raw-text fallback; one fresh retry when a resume fails with no answer; the filtered environment; `run(app, …)` removed

## 2. The task's sessions and usage (design D3, D4)

- [x] 2.1 New `toolkit/code/agent_runs.rs`: `AgentSession`, `Resume`, `AgentUsage`, `Cost`, `Reported`; `session_for`, `record` (ACP cumulative cost as a delta, costs per currency, unmeasured runs); `CodeTask.agent_sessions`, `CodeTask.agent_usage` (ts-rs)

## 3. The turn and commands (design D1, D5, D7)

- [x] 3.1 New `turn/external.rs`: the task's worktree as `cwd`, the stored session, events through the `Host`, ACP permissions through `Host::approve`, record and notices; `engine.rs` dispatch
- [x] 3.2 `Host::waiting`; `TauriHost::approve` uses it; `TestHost` records it
- [x] 3.3 `CodeTask.agent`; `chat_task_create` takes `agent` (validated); `chat_task_set_agent`; `task_slots::send` runs a task's turns with its agent; `chat_task_agents`; regenerate commands and types

## 4. Tests (fake ACP and CLI agents)

- [x] 4.1 `cwd` is the task's worktree (ACP and CLI)
- [x] 4.2 The session id is stored and resumed on the next turn (ACP `session/load` with only the new message; Claude Code `--resume`)
- [x] 4.3 Fallback: an agent without `loadSession`, and one that refuses the load, start fresh with the summary, say so and store the new id; a CLI resume that fails is run once fresh
- [x] 4.4 Usage: reported tokens and cost add up per task (ACP cumulative cost as a delta); runs that report nothing leave "unknown" and count as unmeasured
- [x] 4.5 An external agent's permission request goes through the host's approval and marks the task waiting
- [x] 4.6 The agent's environment and arguments hold no task variable, port, `CORTEX_*` or copies' folder
- [x] 4.7 The agent check at creation and on change (unknown agent refused, nothing created or changed); a task's turns use its agent until it is handed back to Cortex

## 5. The interface (design D7)

- [x] 5.1 `chat/code-tasks.ts`: "Run by" in New task when agents exist; new `chat/task-agent.ts`: the line in the task's chat with Change, the task row's agent, cost and tokens or "cost unknown", unmeasured runs, the notices listed; CSS on tokens
- [x] 5.2 Run `node scripts/ui-strings.mjs`; translate into pt (European, "tu"), es, fr, de, ar; `npm run check:i18n` passes

## 6. Verification in the app

- [x] 6.1 On :99 with a fresh test HOME and a throwaway repository, a fake ACP agent: create a task run by it, send a message, see the answer, the approval badge and the cost; restart the app, send another, see the session resumed; screenshots. Done: the agent worked in the task's worktree and saw no task variable; its write request showed "Precisa de ti"; after a restart the same session went on at turn 3 with no notice; the row showed US$ 0,0375 and 4.500 tokens over 3 runs; Change back to Cortex hid the task's agent line

## 7. Checks

- [x] 7.1 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate external-agents-per-task --strict`; all pass
