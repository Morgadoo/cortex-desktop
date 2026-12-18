## Context

R6.19 (`schedule-run-policy`) made a scheduled run pause on an approval card for connector calls (`turn/tools.rs`) and changes outside the connectors (`confirm_change`), and left code runs (`code_gate`) and background commands refusing. An agent's "ask first" tools refused in every scheduled run (`runner.rs::run_inner`), and a task that allows changes never registered a wait, so nothing in it could pause. A run's status was `ok` whenever its last message was the model's, so a run whose every step was refused and that apologised was "done". The wizard's "Advanced" passed only an `Agent` to the full form, built without waiting for the draft, whose empty tool list means every tool. The composer's model button always showed `state.model`, and `send` used the agent's model only for a new chat from the agent's home view. `chat_list_models` fell back to the first model, which on a machine with only the `claude` program was it.

## Decisions

### D1. Pause wherever the task promises to ask (U2-01; `toolkit`, `turn`, layer 2)

`run_task` registers the run's wait whenever the task's policy is "pause" (the default), also when it allows changes: little asks there, but an agent's "ask first" tool and unsandboxed code do, and asking beats refusing. Then:

- `code_gate(mode, isolated, always_allowed, pauses)`: in a pausing run, unsandboxed code asks with its reason (`Unattended` or `Autonomous`); isolated code asks (or runs, with "always allow isolated runs" on) in `Unattended`. Without a pause, as before.
- Background commands: the decision is now a pure `start_gate(mode, risky, pauses) -> StartGate` (Refuse, Run, Check, Ask), so it is tested without a session folder. A pausing `Unattended` run asks; what is hard to undo is refused in `Unattended` and `Autonomous`, as R6.4 says.
- An agent's "ask first" tool refuses only when the run does not pause.

A paused card is the ordinary card, so R6.18's Atividade lists it under "Precisa de ti" and R6.21 offers it to Telegram with no extra code.

**Approval and sandboxing.** Nothing runs that did not before without a person's yes: each of these now waits for a card instead of being refused. Unsandboxed code is never run in a scheduled run without a card. Plan mode still refuses. Hard-to-undo commands are still refused where nobody is known to be watching.

### D2. How a run ends (U2-09; `automation/tasks/run_end.rs`, layer 2)

`problem_of(messages, answered, timed_out) -> Option<RunProblem>`: `TimedOut`; `NoAnswer`; `StepsFailed { count }` when tool results failed and no later result of the same tool succeeded; `NoModel` when there was no model. Why "no later success of the same tool": a page that did not load followed by one that did is the run working around it (marking it failed would be a false alarm that erodes trust the other way); a refused `run_code` with nothing after it is the run not doing what it was asked. A step the person refused on the card counts too: the run did not do it, and the report should say so.

`record_end` sets `last_status` (`failed`, or `timed_out`) and keeps the last 20 runs in `Task.runs: Vec<TaskRun { conversationId, at, status, problem }>` (serde default; the editor cannot erase it: `save` keeps the stored runs). The activity log's run end is `failed`, the notification says it could not finish, the webhook gets `failed`, and the report's status is "Failed: …" (`report_status`, through `ui_text`). The window translates the closed set itself (`problemText`, with `plural()`).

Atividade: a done run whose `TaskRun` is not `ok` is a `failed` row with its reason in the danger colour; an unread one stays in "Precisa de ti" with the reason. The heading "Done" (pt "Concluído") becomes "Ended" ("Terminado"), so a failed row is never under "Concluído".

### D3. The wizard's choices (U2-02, U2-08; `pages/agent-wizard-model.ts`)

- `agent(waitMs)`: the tools are the base's plus the ticked connections'; empty, they are `DEFAULT_TOOLS` (`update_plan`, `use_skill`, `remember`: in-app only), never `[]` (every tool). The chosen model is set.
- `preset()` returns `WizardPreset { agent, when, prompt }`, taking the draft only if it is already there (no 60-second wait behind a click).
- `scheduleTask(agent, when, prompt, id, now)` is the one task both the wizard and the full form save. The full form's "When it runs" (moved to `agent-schedules.ts`) shows the carried schedule with "Remove", and saves it after the agent.
- Step 3's model select is shown with "Mostrar opções avançadas" (simple by default: the default model is right for most; the person who picks models, as Rui, has advanced options on). Default plus setting, as the owner's rule asks.
- The card's state is `agentState` (`agent-status.ts`): Working, Scheduled (with "Next run: Tomorrow at 09:00" from `nextRunLabel`), or Ready.

### D4. The model that answers (U2-03; `chat/composer/answering.ts`, `models/profiles.rs`)

`agentModel(place, conversations, agents)`: in a chat whose agent has a model (or a new chat with it), that model answers; `send` and `regenerate` use `answeringModel`, and the composer button shows the agent's model, with a tooltip and a toast saying it is changed in the agent's settings (the picker would otherwise offer a choice that does nothing). Elsewhere, the composer's model.

`profiles::default_model(saved, models)`: the person's choice while it exists, else Equilibrado, else the first model that is not an external agent (`agent_process::is_external`: ACP or agent program); `None` when only external agents exist, so the composer asks to choose. `providers::models` adds Automático only when a non-external model exists. A scheduled run with no model of its own, its agent's or a saved default runs on Equilibrado (`scheduled::task_model`), the default the composer shows; it used to fail with "no model" while the composer showed Equilibrado. The agents' cards read the scheduled tasks loaded with the agents (`reloadAgents`), refreshed after the wizard or the full form saves a schedule. The agent program is named "Claude Agent" (the third-party label the owner asked for, for the trademark); its group heading is in the catalog.

### D5. Cost (U2-17; `automation/agents/budget.rs`)

`Spend.unpriced_tokens`: tokens of the month's chats with tokens, no cost and a model not on this computer (`profiles::runs_here`). `spentValue`: "Cost unknown" when nothing is priced and some is not; "≥ $x" when part is; "$0" only when everything ran here. Estimating from the catalog was considered: the gateway's model ids do not resolve in the catalog, and a guessed figure would be another number the person cannot trust.

### D6. Texts (U2-04, U2-05)

Telegram: "Allow changes" speaks of chats started from Telegram (which stay unattended, R6.21); "Ask for approval through the messenger" speaks of steps waiting in the app, and points back. Steps (the code-run card too): while a call's card waits (`awaitsApproval`, matching the card's tool and arguments with sorted keys), the step, its run and the group header read `wantsLabel` ("Wants to run a command", …, else "Waiting for your approval"); the status line while the model writes a call reads the same.

## Platforms

Linux, macOS and Windows alike; nothing here is platform-specific.

## Risks / Trade-offs

- A task that allows changes now holds its run open when an agent's "ask first" tool or unsandboxed code asks, up to its wait (24 h by default), instead of refusing at once. That is the promise "Pausar e avisar-me" makes; "Recusar e continuar" restores the old behaviour.
- `StepsFailed` can flag a run the model worked around with a different tool. The reason says what happened, and the report has the tools it used.
- Runs older than the last 20 of a task show as before (no status) in Atividade.
