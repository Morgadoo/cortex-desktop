## Why

Roadmap phase **R6 (Agentes)**, row R6.23 `ux-unattended-trust`, reopened by the independent audit of 18/12 (`audit-fable.md`, findings C6 and C7, screenshots `24-atividade.png`, `28-agent-run.png`, `29-restart2.png`). Also track **T1** of `docs/plano-de-implementacao.md` ("Envelope v1 e lista de tipos"), broken by #152.

- **C6.** A scheduled run that stops before its turn never records an end. In the audit the disk was full: the run could not save its chat, `run_task` returned early, and the task stayed `running` in `tasks.json`. Nothing closes such a run at the next start, so Atividade showed it as "A trabalhar" for ever, labelled "Chat" because the row had no chat to find its task by. After a restart, Hoje listed the same run under "Resultados recentes" with "Relatório", as if it had finished: its end was never written to the task's recent runs, so the window took it for a finished run.
- **C7.** The chat's error card showed the raw error to the person: "could not write /tmp/…/b8d….json.tmp: Quota do disco excedida (os error 122)". It does not say what happened in plain words, nor what to do.
- **T1.** #152 added `task-list` to the envelope's closed `type` list (schema, Rust enum, spec) without changing the canon first. The canon (`VISAO-CANONICA.md` §7, `DECISOES.md` B3 and report 09 §6.1 and §6.7) still says 30 types, 11 internal, and does not describe `task-list`.

## What Changes

- **Every exit of a run records an end.** A run whose chat cannot be saved, or whose follow-up chat is busy answering, ends failed with a new reason, "could not start", in its task's recent runs, its last status, the activity log and a notification. A run records its chat on its task when its turn starts, so a later start knows which chat it was.
- **A start closes the runs left running.** When the app starts, before the scheduler can start anything, every task still marked running is closed as failed with a new reason, "the app closed while it ran", in the task and the activity log. Only one instance of the app runs tasks (single instance), and headless runs never run scheduled tasks, so none of those runs can still be going.
- **Failed reads as failed, everywhere.** A row whose run had no chat belongs to its task (source "scheduled run", not "chat"); a run that failed before it had a chat is listed under "Terminado" as failed with why, and opens the scheduled tasks. Hoje's rows say the failure's reason in red instead of "Execução agendada", so a failed run never looks like a result. The window reads the tasks again when a run ends, also when it never reached its turn.
- **Readable run errors (C7).** The chat's error card says one sentence on what happened and what to do (the disk is full, the provider is busy, the model cannot be reached, or a general one); the raw text is behind a "Detalhes" disclosure and still in "Copiar detalhes". An error already written for the person is shown as it is.
- **The canon lists `task-list`.** The canon's type list becomes 31 types (15 user, 12 internal, 4 Hub), with `task-list`'s purpose and fields described next to the other internal types; `notebook-project` is corrected to `project-notebook`, the name the schema and the code use. No code changes for this.
- Six new strings in five languages (pt with "tu").

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `agents/unattended-trust`: three added requirements: every exit of a run records an end (runs that stop before their turn, runs the app closed under), Hoje shows a failed run as failed, and a failed reply says what happened and what to do.

## Impact

- Rust: `chat/automation/tasks/run_end.rs` (`RunProblem::NotStarted`, `RunProblem::Interrupted`, `close_interrupted`, runs with no chat kept), `chat/automation/tasks/scheduler.rs` (closes at start), `chat/turn/engine/scheduled.rs` (every exit records an end; the run's chat recorded at its start; `run_request` split out), generated types.
- Window: `pages/activity-model.ts`, `pages/activity.ts`, `pages/today.ts`, new `chat/error-text.ts`, `chat/live-turn.ts`, `styles/app/chat/composer.css`, translations.
- Docs: `docs/reports/VISAO-CANONICA.md`, `docs/reports/DECISOES.md`, `docs/reports/09-artefactos.md`, `docs/plano-de-implementacao.md`, `track.md`.
- No new dependency, network call, static, setting or data migration (`TaskRun.conversationId` may now be empty).

## Out of scope

- Turning every raw error of the app into a sentence: only the chat's error card, where run errors show.
- Recovering the interrupted run (running it again on its own): the person sees it failed and can run it again.
- The `extensions` with prefix `hub:` (T1's last box, R9.2).
