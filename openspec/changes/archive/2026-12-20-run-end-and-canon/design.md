## Context

`run_task` (`chat/turn/engine/scheduled.rs`) runs a scheduled task. The scheduler (`take_due`), "Run now" (`start_now`), new files and feeds mark the task `running` in `tasks.json` before the run starts; only the end of a run that reached its turn wrote the end (`record_end`), and only the "no model" exit wrote one before it. The window's Atividade and Hoje build their rows from the tasks (`lastStatus`, `lastConversation`, `runs`) and the chats.

## Decisions

### D1. Every exit records an end, with a reason from the existing list

The exits of `run_registered`: no config folder; no model (already recorded as `NoModel`); the run's chat cannot be saved; the follow-up chat it continues is busy (`ChatState::begin` refuses); the turn ran. The two new middle ones call `not_started`, which records `RunProblem::NotStarted` with no chat, ends the activity log's run as failed and notifies with the reason's sentence. Without a config folder nothing can be written, the task's status included; the next start closes it (D2).

`RunProblem` gains two reasons next to #147's (`noAnswer`, `timedOut`, `stepsFailed`, `noModel`), so every place that already says a run failed and why (task runs, report, notification, Atividade) says these too: `NotStarted` "Failed: it could not start. Try running it again." and `Interrupted` "Failed: the app closed while it ran."

A run with no chat is now kept in the task's recent runs, as the one entry with an empty chat id (replaced by the next such run), so the window can say why the latest run with no chat failed.

When its turn starts, a run records its chat on its task (still `running`), so a start that finds it running knows its chat.

### D2. A start closes the runs left running

`tasks::close_interrupted` runs in `scheduler::start`, synchronously, before the scheduler loop or a command can start a run. Every task with `lastStatus: running` becomes failed with `Interrupted`, in its recent runs (with the chat recorded by D1, or none) and in the activity log (an `agent_run` entry, failed, with the agent's name).

Why is "still marked running at start" the same as "its process is gone"? Runs live only in the app's process (`ScheduledRuns` is in-memory state), the app is single instance (`tauri_plugin_single_instance`), and the headless mode never runs scheduled tasks. So at start no run of the last session can still be going. A pid or a lock file would add a second source of truth for the same fact.

### D3. The window reads failed runs as failed

- `activity-model.ts`: a row with no chat finds its task by the `taskId` it was given, so the running row of a run with no chat says "Execução agendada", not "Chat". A task whose last run failed with no chat gets a failed row under "Terminado", with the reason from the run with the empty chat id; it opens the scheduled tasks (`openRow`).
- `today.ts`: a row with a problem says the reason (in the danger colour) instead of the source label, so a failed run in "Resultados recentes" reads "Falhou: …" and never "Execução agendada · Relatório".
- `run_task` emits `chat://scheduled-runs` when a run ends, so the window reads the tasks again also after a run that never reached a turn (before, only a turn's events did).

### D4. A readable error card (C7)

`chat/error-text.ts` picks one sentence by a few well-known marks in the raw error: a full disk (`no space left`, `disk quota`, `os error 28/122/69/112`), a busy provider (`429`, `529`, rate limit, overloaded), an unreachable model (connection refused, DNS, timed out). Anything else that looks technical (a path, `os error`, JSON, a stack) gets a general sentence; an error with none of these, already written for the person, is shown as it is. The raw text is under a `<details>` "Detalhes" and still in "Copiar detalhes". Matching English and system marks is approximate, so the fallback is always a true sentence ("Algo correu mal…") and nothing is lost. All three systems: the disk codes cover Linux (28, 122), macOS (28, 69) and Windows (112).

Considered: classifying in Rust (`ChatError` kinds). Errors reach the card as strings from many layers (store, providers, tools) and the window already has them; a typed error would mean changing every producer. The window's classifier is small, tested and can grow.

### D5. Canon

The canon gets `task-list` with its purpose and fields where the other internal types are described: the count in `VISAO-CANONICA.md` §7 and `DECISOES.md` B3 (31 types: 15, 12, 4), the list in report 09 §6.1, and a row in §6.7's table. `notebook-project` in report 09 and 10 becomes `project-notebook`, as in the schema and code. The schema, the Rust enum and the envelope spec already list `task-list` (#152); no code change.

## Layers

`run_end.rs` and `scheduler.rs` are in `chat/automation` and call `chat/storage/audit` (below). `scheduled.rs` stays in `chat/turn/engine`. `error-text.ts` is in the window's `chat/`, with no DOM.

## Safety

Nothing here runs commands, reads files or lets a model act. The activity log entries carry only ids, the task's title and the agent's name, as before.

## Risks

- A task marked running by a run that never got its first `record` (the app killed between `take_due` and the turn) is closed with no chat: its row says why, with no chat to open, and opens the scheduled tasks.
