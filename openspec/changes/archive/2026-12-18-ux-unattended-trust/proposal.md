## Why

Roadmap phase **R6 (Agentes)**, from the UX audit of 17/12 (`u2-avancado.md`, the power user "Rui", findings U2-01, U2-02, U2-03, U2-04, U2-05, U2-08, U2-09 and U2-17; synthesis package `ux-unattended-trust`). The owner's focus is a personal agent that helps manage day-to-day projects, and the audit's question was "would Rui trust this without watching?". Three traps made him doubt what he had set up:

- A scheduled task set to "Pausar e avisar-me" refused to run code with an English error, and Atividade listed the run as "Concluído" (U2-01, U2-09). R6.19 paused only for connector calls and changes outside them; code runs, background commands and an agent's "ask first" tools still refused.
- "Avançado" in the new-agent wizard dropped the schedule the wizard had read from the description and turned on every tool (terminal, code, real browser, email) for an RSS agent; the model could not be chosen in the wizard; the agent card said "Inativo" while it had scheduled tasks (U2-02, U2-08).
- The composer said "Claude Code", the default only because the `claude` program is on `PATH`, while the agent's Claude Haiku answered; follow-ups in an agent's chat were in fact sent to the composer's model; "AGENT PROGRAMS" was untranslated; "$0 gasto" stood next to 134k tokens on a paid model with no known price (U2-03, U2-17).
- The Telegram card's two texts contradicted each other about approvals (U2-04), and a call waiting for approval read in the past tense ("Executou um comando", "Ficheiro editado") (U2-05).

## What Changes

- **Pause, never refuse, where the task promises to ask.** In a scheduled run whose task pauses for approval (the default), running code, starting a background command and an agent's "ask first" tools ask on the card, wait, and reach the messenger as R6.21 already does for every card; they no longer refuse. Code that would run without a sandbox asks with that reason, also in a task that allows changes. What is hard to undo is still refused (R6.4); "Recusar e continuar" keeps refusing.
- **A failed run says so.** A run that ends without an answer, times out, or whose needed steps failed (a step failed and no later call of the same tool succeeded) is recorded as failed with a reason: in the task's recent runs, its last status, the activity log's run end, the notification, the run's report ("Falhou: …") and Atividade, where the row is red with the reason and never "Concluído". The Done group is now "Terminado".
- **The wizard's choices reach the agent.** "Avançado" carries the description, the ticked connections, the schedule and the model to the full form, which saves the schedule as the agent's task. An agent the wizard makes gets only the tools of its connections, or in-app tools (plans, skills, knowledge) when it needs none: never "every tool". Step 3 offers the model (with "Mostrar opções avançadas"). The card says "Agendado" with the next run, or "Pronto", never "Inativo".
- **The composer shows the model that answers.** In an agent's chat (new or existing, scheduled runs included) the model button shows the agent's model, and messages are sent with it. An external agent (agent program or ACP agent) is never the default model just because it is installed, and Automático is not offered when only such agents exist. The group is translated, and the agent program is labelled "Claude Agent".
- **Cost unknown, not $0.** An agent's spend counts apart the tokens of chats on a model elsewhere with no known price; the page says "Custo desconhecido" (or "≥ $x" when part is priced).
- **Consistent Telegram texts** and **present tense while a call waits**: "Quer executar um comando", "Quer editar um ficheiro", or "A aguardar a tua aprovação".
- Strings in five languages (pt with "tu"), CSS on tokens.

## Capabilities

### New Capabilities

- `agents/unattended-trust`: what a scheduled run does where its task promises to ask, how a failed run is reported, what the wizard hands the agent, which model the composer shows and sends, and how unknown cost and waiting calls read.

### Modified Capabilities

None (the R6.19 spec is still a change, `schedule-run-policy`; its "out of scope" item for code and background commands is done here).

## Impact

- Rust: `toolkit/sandbox.rs` (`code_gate`), `turn/engine/runner.rs` (`start_gate`, ask-first), `turn/engine/scheduled.rs`, new `automation/tasks/run_end.rs`, `automation/tasks.rs` (`Task.runs`), `automation/run_results.rs`, `automation/agents/budget.rs`, `models/profiles.rs` (`default_model`), `models/providers.rs`, `models/agent_process.rs`, `models/agent_cli.rs`, `commands/providers_commands.rs`.
- Window: `pages/activity*.ts`, `pages/agent-wizard*.ts`, new `pages/agent-schedules.ts` and `pages/agent-status.ts`, `pages/agents.ts`, `pages/tasks.ts`, `pages/connections/messengers.ts`, new `chat/composer/answering.ts`, `chat/composer/composer.ts`, `chat/send.ts`, `chat/tool-labels.ts`, `chat/transcript.ts`, `chat/coderun.ts`, `chat/live-turn.ts`, `pages/agent-list.ts`, `core/model-list.ts`, generated types, translations, `styles/app/pages/activity.css`, `styles/app/pages/agents-scheduled-tasks.css`.
- No new dependency, network call, static or data migration (`tasks.json` gains `runs`, absent in older files).

## Out of scope

- Answering from Telegram in chats started from Telegram (they stay unattended, as R6.21 says); only the texts change.
- Pricing models the catalog does not know, or a per-model price setting (U2-17's second proposal): "cost unknown" is said instead.
- Run names, durations and tokens in Atividade, and its "A seguir" section (rest of U2-09); the code pillar's findings (U2-06, U2-13, another package).
- Translating the model-facing refusal texts shown in a tool step's raw output.
