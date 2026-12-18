## Why

The independent audit of 18/12 (`audit-fable.md`, findings table) found five things that make the personal app look unfinished or untrustworthy. They belong to roadmap phases **R6** (Hoje, R6.22, and the routines' suggestions), **R5** (Privado, R5.8) and **R2** (the request the chat sends).

- **M1 (P1).** Hoje did not show the work. With four open tasks without dates and a reminder for tomorrow, it said "Não há nada agendado para hoje" (`14-hoje.png`). It had no "Amanhã" and no count of open tasks per project.
- **C9 (P2).** With Privado on, the composer showed "Privado" beside "Claude Haiku 5.5" (`32-privado-send.png`). Nobody could tell who would answer.
- **C10 (P2).** "Desligar o Privado" in the "Não enviada" card turned Privado off and sent the message to the cloud at once (`32`, `34`). One click sent a private message out.
- **M4 (P2).** A plain "Olá" sent every built-in tool's definition: about 10,000 tokens of request in the app (`34`), and 36 tools, about 6,800 tokens of definitions, in the engine's own test. This costs money in the cloud and time on a local model.
- **M7 (P3).** Agendado suggested only AI-industry news and markets to someone whose profile is "Pessoal" (`23-agendado.png`).

## What Changes

- **Hoje shows the work (M1).** "Hoje" lists what is due today or overdue first, then today's routines and events by time, then the open tasks with no date, oldest first (a project's next step stays on its project row). Each active project's row says how many tasks are open, beside its next step. A new "Amanhã" section lists tomorrow's routines and the tasks due or reminding tomorrow. It shows only when tomorrow has something, so the screen stays calm. The empty "Hoje" says what to do ("Adiciona uma tarefa a um projeto ou pede um lembrete", with "Experimentar"). The overview read gains two lists, `tomorrow` and `undated`, and Hoje reads tomorrow's planned runs with the same local command. No new command, and no network call.
- **The composer names who answers (C9).** With Privado on, the model button names the model on this computer that answers. If there is none yet, it says "Sem modelo local", and clicking it shows one sentence, the download of the recommended model (as in the Privado card, #145) and "Desligar o Privado". A model picked by name that runs elsewhere gives way to the local one when the message is sent from the composer, so what the button says is what answers.
- **Turning Privado off does not send (C10).** "Desligar o Privado" in the card only turns Privado off. The card then says "O Privado está desligado. A mensagem não saiu deste computador." and offers "Enviar para Anthropic" (the service by name). The person presses it to send. An advanced setting, "Desligar o Privado numa mensagem recusada também a envia" (off), brings back the one click as a secondary "Desligar e enviar para …".
- **A lighter request (M4).** The built-in tools a chat uses now and then (the canvas, sub-agents, writing tools and scripts, the usage statistics and traces, saving a skill, proposals) wait to be loaded through the existing `find_tools`, like connector tools past 30. Core tools always go out: web search, the plan, memory and knowledge, earlier chats, skills, the task list, routines, asking the person and notifying. A call to a waiting tool by name still runs. An agent's run and a worker with chosen tools are unchanged. An advanced setting, "Enviar todas as ferramentas em cada pedido" (off), sends all of them, as before. Measured on the engine's request for "Olá": 36 tools and about 6,849 tokens of tool definitions (8,116 for the whole request) before; 24 tools and about 3,134 (4,499) after.
- **Routine suggestions by profile (M7).** Agendado suggests routines for the place chosen in the welcome. Pessoal, and no place chosen, gets a morning summary, bills and deadlines, a weekly plan, local weather and something to read. Trabalho keeps the news and markets with a morning summary and a weekly plan. Estudo gets a weekly plan, deadlines, a weekly review and reading. A routine made from a suggestion is written in the person's language.
- New strings in five languages (pt with "tu").

## Capabilities

### New Capabilities

- `chat/lean-requests`: which tools a request sends and how the rest are loaded.
- `agents/routine-suggestions`: the routines Agendado suggests, per profile.

### Modified Capabilities

- `shell/today-home`: Hoje's order gains "Amanhã"; "Hoje" lists the open tasks; projects show their open count; "Amanhã" is hideable.
- `models/profiles`: the composer names who answers with Privado on; turning Privado off from the card does not send.

## Impact

- Rust: `chat/grounding/project_tasks.rs` (`TasksOverview.tomorrow`, `undated`), `chat/turn/deferred.rs` (`Deferral`, `OCCASIONAL`), `chat/turn/engine/turn_parts.rs`, `engine.rs`, `steps.rs`, `handlers/ranking.rs`, `settings.rs` (`send_all_tools`), `settings/schema.rs` (two settings), generated types.
- Window: `pages/today-model.ts`, `pages/today.ts`, `core/tasks.ts`, `core/prefs.ts`, `settings/home.ts`, `chat/composer/private-answer.ts` (new), `chat/composer/private-model.ts` (new), `chat/composer/private-badge.ts`, `chat/composer/composer.ts`, `chat/send.ts`, `chat/private-card.ts`, `chat/route-reason.ts`, `settings/providers.ts`, `settings/permissions.ts`, `core/api.ts`, `pages/routine-suggestions.ts` (new), `pages/tasks.ts`, translations.
- No new dependency, command, network destination or process-wide static. No data migration: `TasksOverview` is only read.

## Out of scope

- An agent's fixed cloud model under Privado: it is still refused with the card (the composer names the agent's model, as U2-03 decided).
- Edit and retry of an earlier message with Privado on keep the chosen model; a cloud one is refused with the card, which offers the local model.
- Tomorrow's calendar events on Hoje: only routines and tasks (the calendar read stays one day).
- Choosing tools per message with the Decisor or a classifier. The split here is static and loads the rest on demand.
- Time to first word with Privado (audit F6).
