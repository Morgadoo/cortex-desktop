# Design: external-agents-per-task

## Context

On `master` at `99b515f` (R3.1 to R3.7 merged):

- `models/acp.rs → run(app, config_dir, conversation, agent, cancel)` starts an ACP agent (`claude-code-acp`, `codex-acp`, `gemini --experimental-acp` or one the user added), sends `initialize`, `session/new` with the chat's folder (or `chat/agent-runs/<id>`) and one `session/prompt` holding the whole chat (`agent_cli::prompt`: the transcript up to 40 000 characters, then the new message). Text and thoughts stream as chat events, tool calls as notices; a `session/request_permission` calls `base/approval.rs → request_approval` with the conversation id (R3.4). The process inherits the app's environment.
- `models/agent_cli.rs → run(app, config_dir, conversation, cli, cancel)` runs `claude -p <prompt> --output-format text`, `codex exec --skip-git-repo-check <prompt>` or `gemini -p <prompt>` once per turn, streaming stdout as text.
- `turn/engine.rs → traced_turn` dispatches to those two before connecting a model. Both need the `AppHandle`, so no turn test covers them.
- `turn/host.rs → TauriHost::approve` tells `task_slots::waiting` that the turn waits (badge "Precisa de ti") around the card; ACP approvals skip it.
- `toolkit/code/tasks.rs → CodeTask` (R3.2), with `last_run` (R3.3) and `environment` (R3.5). The R3.5 design (D4) says the agent CLIs run in the worktree with the app's environment and get no task variables.

## Goals / Non-Goals

**Goals:** a task run by an external agent picked per task, in its worktree; its session kept with the task and resumed after a restart, or a clear fallback; reported costs on the task, "unknown" otherwise; its approvals in the task's status; no task secrets in the agent's process; all of it tested with fake agents.

**Non-Goals:** see the proposal's Out of scope (variants, resume outside tasks, price tables, offering Cortex's tools to the agent, a sandbox).

## Decisions

### D1. The task records who runs it

An external agent is already a model reference: `acp/<id>` or `agentcli/<id>`. But the composer's model is one for the whole app (picking a model saves it as the default), not per chat, so a task's choice cannot live in its chat's model. Instead:

- `CodeTask.agent: Option<String>`: the agent that runs the task, `None` for Cortex's engine.
- `chat_task_create(repo_id, title, agent: Option<String>)`: when `agent` is given it must name an available external agent (`agent_process::available`: ACP agents, then installed programs), else the call fails and nothing is created. Still one backend command (`code/tasks`).
- `chat_task_set_agent(task_id, agent)` changes it later, with the same check.
- `turn/task_slots.rs → send`, where every turn of an active task's chat starts, replaces the request's model with the task's agent (`code::model_for`), as an Agent's chat uses its agent's model whatever the composer shows. So regenerating, resuming a failed turn or a queued turn all use it too.
- The task's chat shows a line above its message box: "This task is run by {0}." with Change (a select: Cortex, then the agents). The Code home's task row shows the agent's name.
- The page asks only when at least one external agent is available, so a user who has none never sees the choice. This is why it is not behind "Mostrar opções avançadas": only someone who installed or added an agent gets the question, and for them it is the point of the feature.

### D2. One driver per kind, with no window (layer 1)

`models/acp.rs → drive(spec, on_event, permit, cancel) -> AcpRun` and `models/agent_cli.rs → drive(spec, on_event, cancel) -> CliRun` take a `RunSpec { program, args, cwd, prompt: Prompt { full, latest }, resume: Option<String> }` and callbacks; they know nothing of Tauri, the chat or the task. They return the stop reason, the session id the agent gave, how the resume went (D3) and what the agent reported (D4). `run(app, …)` leaves both files: the turn layer drives them (D5).

The process: `current_dir(cwd)`, `kill_on_drop`, stdin piped (ACP) or null (CLI), and the environment of D6.

### D3. Sessions and resume

`toolkit/code/agent_runs.rs` (new, layer 1) keeps in the task:

```rust
pub struct AgentSession {      // CodeTask.agent_sessions: Vec<AgentSession>, #[serde(default)]
    pub conversation: String,  // the task's chat it belongs to
    pub agent: String,         // the model reference, `acp/claude-code`
    pub name: String,          // as shown
    pub session_id: String,
    pub resume: Resume,        // how its last turn began: New | Resumed | Unsupported | Failed
    pub cost_seen: Option<Cost>, // ACP's cumulative cost for this session, last reported
    pub at: DateTime<Utc>,
}
```

One per (chat, agent): a task with two chats, or a chat that switched from Codex to Claude Code, keeps each session apart. Archive keeps them (restore puts the worktree back at the same path when it can; ACP and the CLIs resume by id, and `session/load` gets the current `cwd`).

A turn looks up the session for its chat and agent:

- **ACP.** After `initialize`, if there is a stored id and the answer's `agentCapabilities.loadSession` is true, it sends `session/load { sessionId, cwd, mcpServers: [] }`. The `session/update` notifications that replay the history during the load are not shown (the chat already has them). On success it prompts with `latest` (the new message only): `Resumed`. If the agent cannot load (`loadSession` absent or false) the turn is `Unsupported`; if `session/load` returns an error, `Failed`. In both it sends `session/new` and prompts with `full` (the chat's transcript, then the new message: the "summary" it gets today). No stored id: `session/new` with `full`, `New`.
- **Claude Code.** `-p <prompt> --output-format stream-json --verbose`, plus `--resume <id>` with `latest` when there is an id. The session id is the `session_id` of the `system`/`init` or `result` line.
- **Codex.** `exec --json --skip-git-repo-check <prompt>`, or `exec --json --skip-git-repo-check resume <id> <prompt>` with `latest`. The session id is `thread.started`'s `thread_id`.
- **Gemini CLI** (and any program with no resume flag): `Unsupported` whenever there was an earlier turn; it runs as today, with `full`.
- A CLI resume that ends without an answer and with a non-zero exit (the session is gone, the flag changed) is run once more without the id, with `full`: `Failed`. It cannot spend twice: the first run produced nothing.

`Unsupported` and `Failed` emit a notice in the chat: "{0} could not resume its earlier session, so it started a new one with a summary of this chat." (`Unsupported` says "cannot resume sessions"). The notice text is listed in the page's source so it is translated. The new session id replaces the old one. A cancelled turn keeps the id it got, since the agent saved its session.

### D4. Reported usage

What a run reports, as the driver read it (`Reported { tokens: Option<u64>, cost: Option<Cost>, session_cost: Option<Cost> }`):

- ACP: tokens from the `session/prompt` result's `usage.totalTokens`, else the sum of the turn's `token_usage` updates' `usage.totalTokens`; `session_cost` from the last `usage_update`'s `cost` (cumulative for the session, per the ACP usage RFD). `usage_update.used` is the context window, not spending, and is ignored.
- Claude Code: the `result` line's `total_cost_usd` (the run's cost, USD) and `usage` (input + output + cache read + cache creation tokens).
- Codex: `turn.completed`'s `usage` (`input_tokens` + `output_tokens`; cached input is part of input). No money.
- Gemini CLI and any text-only output: nothing.

`agent_runs::record(config_dir, task_id, conversation, agent, name, session_id, resume, reported)` adds it to `CodeTask.agent_usage`:

```rust
pub struct AgentUsage { pub runs: u32, pub unmeasured: u32, pub tokens: Option<u64>, pub costs: Vec<Cost> }
pub struct Cost { pub amount: f64, pub currency: String }   // ISO 4217
```

An ACP session cost counts as its increase over `cost_seen` (0 for a new session; a value lower than before counts in full, as a new session would). Costs add up per currency. A run with neither tokens nor money is `unmeasured`. `tokens` and `costs` stay empty until something is reported: the page shows "cost unknown", never a zero or an estimate. A run that fails (the agent errors or closes before answering) records nothing: the driver returns no report for it, so its spending, if any, stays unknown rather than guessed. A cancelled run is recorded with what it reported.

### D5. The turn (layer 2, `turn/external.rs`)

`run(host, config_dir, conversation, agent: External, cancel)`, `External = Acp(AcpAgent) | Cli(&Cli)`, called by `traced_turn` in place of the two `run(app, …)`:

1. The task: `code::task_of(conversation)`, when active. `cwd` is its worktree (must be a folder, else the turn fails with "The task's folder is missing; restore the task."). Without a task: the chat's folder, else `chat/agent-runs/<id>`, as today.
2. The stored session for (chat, agent), only in a task.
3. The driver, with events through `host.emit` (text, thoughts, a notice per tool call) and ACP permissions through `host.approve(gate, toolCall, None)`.
4. The answer saved as today; then, in a task, `agent_runs::record`, and the notice of D3.

Going through the `Host` gives two things: `TauriHost::approve` already marks the task waiting (`task_slots::waiting`) and names the conversation on the card, so an external agent's request turns the badge "Precisa de ti" (R3.3's gap); and whole external turns run in tests with `TestHost` and a fake agent. To test the badge, `Host` gains `waiting(why)` (default: nothing); `TauriHost::approve` calls it around the card instead of calling `task_slots::waiting` inline, and `TestHost` records the calls, its `approve` calling it the same way.

### D6. What the agent's process gets

The app's own environment (the agent needs `HOME`, `PATH` and its login), minus `PORT` and every variable whose name starts with `CORTEX_` (ignoring case), removed explicitly so a later change that sets one on the app's process cannot leak it. Never the task's env-file variables, ports or `CORTEX_ENV_DIR` (R3.5 D3): those are built only for the processes the user starts. Its arguments are the agent's own and the prompt, which is the chat's text; the task's copied files are never named by path (the model's tools name them by file name only, and an external agent is not offered those tools). `cwd` is the worktree, where there is nothing secret (R3.5).

### D7. Commands and the interface

- `chat_task_create(repo_id, title, agent)` and `chat_task_set_agent(task_id, agent)` (D1). `chat_task_agents() -> Vec<ModelView>`: the external agents available now (ACP, then installed programs), for New task and Change.
- `chat/code-tasks.ts`: `newTask` asks for the title as now; when `chat_task_agents` lists any, the dialog adds a "Run by" select (Cortex first and chosen). The Code home's New task (`code-home.ts`) uses the same function.
- New `chat/task-agent.ts`: the "Run by" select, the line above a task chat's message box with Change (`chat-view.ts` draws it with the queue notice), and the task row's agent and usage.
- The task row (Code home) shows, when the task has external runs, a line: the last agent's name, then the cost (`Intl.NumberFormat` currency) and tokens, or "cost unknown", and "{0} runs not measured" when some were (`plural`); its tooltip says the figures are what the agent reported. Classes `code-task-agent` on tokens.
- The notices of D3 are listed in `chat/task-agent.ts` so the catalogue has them.

### Approval and sandbox

The agent acts with its own tools and permission settings (report 08 §8). ACP agents ask through `session/request_permission`, which comes to the user as an approval card in the task's chat (and now in its badge); Cortex answers only with the agent's own options. The CLIs run non-interactively with their own settings, as today. Nothing here widens what they can reach: `cwd` is the worktree, which holds nothing secret, and the environment carries no task variable. There is no sandbox until R6.9 (C1): like the shell, an agent can read any file the user can if it looks for it; this is the residual risk R3.5 already states.

### Platforms

The same on Linux, macOS and Windows: the programs are found on `PATH` (with `.exe`/`.cmd` on Windows, as today), the environment is filtered the same way, and the resume flags are the programs' own. The fake agents in tests are Python scripts, run where `python3` exists (the tests skip otherwise, like the existing ACP test).

## Risks / Trade-offs

- **Agent output formats change.** Claude Code's `stream-json` and Codex's `--json` events are parsed leniently: unknown lines are skipped, and a run whose output has no recognised answer falls back to the raw text, so a format change loses the session id or usage, not the answer.
- **Resume spends context.** A resumed session carries the agent's whole history; that is the agent's own choice and what the user expects from "resume".
- **Two concurrent turns in one session** cannot happen: a chat runs one turn at a time (`ChatState::begin`).
