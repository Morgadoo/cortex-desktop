# Proposal: external-agents-per-task

## Why

Roadmap phase **R3 (Código)**, package R3.10. Source: report 08 §7 phase 6 ("Agentes externos e variantes": ACP with `session/load` and resume, `cwd` = the task's worktree, an agent per task, costs the agents report), §5.3 point 3 (a task's work is done by Cortex's engine or by an ACP/CLI agent with `cwd` = worktree), §5.4 ("Custos": for ACP/CLI agents, show what the agent reports or "não medido") and §8 (external agents have their own permissions; force `cwd` = worktree).

Since R3.2 a task is a branch, a worktree and a chat, and that chat can already pick an ACP agent or an agent program (Claude Code, Codex, Gemini CLI) as its model. But an external agent is a poor fit for a task today:

- **Every turn starts from nothing.** Each message starts the agent again with a new session and the whole chat pasted as its prompt; after a restart, or even between two messages, the agent has lost its own context (files it read, its plan, its tool results).
- **Its costs are invisible.** Agents report tokens and money, and the task shows nothing.
- **Its approvals do not reach the task's badge.** An ACP permission request draws a card in the task's chat (R3.4), but the task does not turn "Precisa de ti" (R3.3 left this gap), so a task waiting on Claude Code looks as if it were working.
- **The worktree is not enforced.** The agent runs in the chat's folder, which is the worktree only as long as the chat's folder is; and the rule of R3.5 that an external agent gets none of the task's secrets is a fact of today's code, not a tested promise.

## What Changes

- **An agent per task.** When at least one external agent is available (an ACP agent the user added or found installed, or an agent program on `PATH`), New task asks who runs the task: Cortex (the default) or one of those agents. The task keeps the choice; its chat says which agent runs it, with Change to pick another (or Cortex) later. Its turns use the agent whatever model the composer shows.
- **`cwd` = worktree.** A turn of an external agent in a task's chat runs in the task's worktree, always.
- **Resume.** The agent's session id is stored with the task, per chat and agent. The next turn, also after the app restarts, resumes it: ACP `session/load` (when the agent says it can), Claude Code `--resume <id>`, Codex `exec resume <id>`. A resumed turn sends only the new message. When the agent cannot resume (no `loadSession`, no resume flag, as Gemini CLI) or resuming fails, the chat says so in a notice and the agent starts a new session with a summary of the chat (the transcript it gets today).
- **Costs.** Tokens and money the agent reports (ACP `usage_update` / `token_usage` / the prompt result's `usage`; Claude Code's `total_cost_usd` and `usage`; Codex's `turn.completed` usage) are added to the task and shown on its row on the Code home. Runs that report nothing are counted as not measured; a task with no figure says "cost unknown". No price table: nothing is estimated.
- **"Precisa de ti".** An external agent's permission request goes through the same gate as the engine's approvals, which also marks the task waiting, so its badge reads "Precisa de ti" until the user answers.
- **No secrets.** The agent's process gets the app's own environment minus `PORT` and every `CORTEX_*` variable, never the task's env-file variables, ports or `CORTEX_ENV_DIR`, and its arguments never name the task's copied files. Tested with a fake agent that dumps what it sees.
- Strings in five languages; CSS on tokens.

### "N variantes"

Report 08 §7 phase 6 runs "N variants" of a task through `models/arena.rs`; decision A3 deletes the arena (R8.2). **Left out.** As the roadmap's interim answer says, N variants become N code tasks in parallel (each with its own branch and worktree, under R3.3's limit), which the user can already create; nothing here depends on the arena, so R8.2 can delete it.

## Capabilities

### New Capabilities

- `code/external-agents`: a task run by an external agent: the choice per task, `cwd` = worktree, the stored session and its resume or fallback, reported costs, approvals in the task's status, and what the agent's process does not get.

### Modified Capabilities

None. `code/tasks` keeps its requirements (creating a task is still one backend command, now with an optional agent); `code/approvals` already covers external agents' cards naming their conversation; `code/environment`'s rule that the agent CLIs get no task secrets is restated here as a tested requirement.

## Impact

- Rust: `models/acp.rs` (session load, usage, the environment, a driver with no Tauri handle), `models/agent_cli.rs` (JSON output, resume flags, usage, the environment), new `toolkit/code/agent_runs.rs` (layer 1: the sessions and usage kept in the task), `toolkit/code/tasks.rs` (`CodeTask.agent_sessions`, `CodeTask.agent_usage`, an optional agent at creation), new `turn/external.rs` (layer 2: one turn of an external agent through the `Host`), `turn/engine.rs` (dispatch), `commands/code_commands.rs` (`chat_task_create` takes `agent`; `chat_task_agents`, `chat_task_set_agent`), generated `handlers.rs`, `permissions/commands.toml`, TypeScript bindings.
- Webview: `chat/code-tasks.ts` (New task's "Run by" choice), new `chat/task-agent.ts` (the line in the task's chat with Change, the task row's agent and cost), `chat/chat-view.ts`, CSS.
- Stored format: three new fields in the task file, with defaults (no migration, proposal rule).
- No network call by the app. Linux, macOS and Windows alike.

## Out of scope

- "N variants" through the arena (see above).
- Resuming an external agent's session in a chat that is not a code task (it keeps today's behaviour: a new session with the chat as prompt).
- Prices for agents that report tokens but no money: no price table is added, the cost stays unknown.
- Offering Cortex's own tools (file system, terminal) to an ACP agent (`fs`, `terminal` client capabilities) and MCP servers in `session/new`.
- A sandbox for the agent (C1, R6.9): until then it runs on the computer with its own permission settings, as the shell does.
- Importing past Claude Code or Codex sessions into tasks (Import sessions stays as it is).
