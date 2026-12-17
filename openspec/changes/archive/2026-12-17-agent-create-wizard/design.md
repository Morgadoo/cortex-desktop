## Context

- "New agent" (`webview/pages/app/pages/agents.ts → newAgent`) is a conversation with the default model: each message drafts or revises an agent (`chat_draft_agent`), then "Review and save" opens `editAgent`, a form of about 20 fields. The draft picks tools from `commands.rs → TOOL_CHOICES`, which has no `email`: in `ux-47` the email agent could not have been given its tool even if the model wanted to.
- An agent's `tools` lists tool names or connector ids (`agents::allows`); empty means all. The Email connector's id is `email` (R8.4); calendars are read by the built-ins `calendar_events` and `find_contact`; the web by `web_search` and `browser`; files by the `filesystem` connector.
- Connection set-up lives in Ligações (R2.8): Email has its own dialog (`email-setup.ts → openEmailSetup`, a modal that resolves when closed); calendars are a card (`connections/calendars.ts → calendarCard`); web search works with no set-up (keyless by default); files need a folder granted (Settings → Files). Readiness: the connector manifest's `readiness.state` (`api.connectors()`), and `chat_calendar_sources` for calendars.
- Scheduled tasks (`tasks.ts`, `chat_save_task`) take a `Frequency` and an optional `agentId`.
- `ui/overlay.ts → modal` listens for Escape on the document: two stacked modals both close on one Escape.
- The templates (`agents/templates.rs`) are English text from Rust; the interface translates only text in its string catalogue, built from `webview/pages/app`. Built-in workflows solved the same problem with a TypeScript list of their text and a test against the Rust source (`builtin-workflows.ts`).
- The Decisor (R5.7) answers choice questions from heuristics, the local tier (`SidecarSource`: only a model the app already serves; it never starts one) and an optional cloud tier.

## Goals / Non-Goals

**Goals:** the `ux-47` sentence leads, before anything is saved, to an offer to connect Email and a pre-chosen morning schedule; the saved agent has the tools and the schedule; the detection is deterministic and tested; the agent form and page fixes of n.º 18 and 19; templates in five languages.

**Non-Goals:** a "Connect" button in the chat; changes to the email set-up; the agent's machine.

## Decisions

### D1. Detection in Rust (layer 2, `chat/automation/agents/needs.rs`)

`Connection { Email, Calendar, Web, Files }` (a closed set, serialised in lower case and exported to TypeScript) and `detect(text, tools) -> Detected { sure, unclear, schedule }`, pure:

- **Words.** The text is lower-cased and its accents removed; each connection has *strong* words (email: email, e-mail, mail, correio, inbox, caixa de entrada, gmail, outlook, correo, courriel, posteingang…; calendar: calendar, calendário, agenda, reunião, meeting, appointment, compromisso, cita, réunion, termin, kalender…; web: web, internet, online, site, website, notícias, news, pesquisa na web, search the web, google, hacker news, noticias, actualités, nachrichten…; files: file, ficheiro, arquivo, pasta, folder, document, documento, pdf, csv, spreadsheet, folha de cálculo, fichier, datei…) and *weak* words that only hint (email: mensagens, messages, mensajes, nachrichten-as-messages is left out to avoid German news; calendar: horário, schedule-as-noun is left out because "schedule" is about when; manhã-only is not a hint). Words match on word boundaries, so "mail" does not match "small" and "pasta" is a folder only as a word. A strong word makes the connection *sure*; only weak words make it *unclear*.
- **Template metadata.** The tools the agent already has (a template's, or the draft's) name connections: `email`/`email__*` → Email; `calendar_events`, `find_contact` → Calendar; `web_search`, `browser`, `browser_view`, `browser_act` → Web; `filesystem`, `read_document` → Files. These are *sure*.
- **Schedule.** `Frequency` (the scheduled tasks' type): "every morning / todas as manhãs / cada mañana / chaque matin / jeden Morgen" → daily at 08:00; evening/night → daily at 19:00; "every day / todos os dias / diariamente / daily" → daily at 09:00 (08:00 with a morning word); "weekdays / dias úteis" → weekly Monday–Friday; a weekday name with "every/todas as/todos os" → weekly on that day; "every week / todas as semanas / semanalmente / weekly" → weekly on Monday; "every month / todos os meses / mensalmente / monthly" → monthly on day 1. Times written in the text ("às 7h", "at 7:30", "7am") replace the default. No schedule when nothing matches.

Tested in Portuguese and English, with the `ux-47` sentence, and with the false friends above.

### D2. The Decisor for unclear hints only, local tier only

`chat_agent_needs(description, tools, askLocal)` runs `detect`; for each *unclear* connection, when `askLocal` is true, it asks `Decisor::new().with_local(SidecarSource)` a yes/no question ("Does an AI agent described like this need to read or act on the user's email?"), threshold 0.75, with no cloud tier and no recording (the description may be personal and the answer is not worth calibrating). A confident yes makes it *sure*, a confident no drops it, anything else (no local model being served, a timeout, unsure) keeps it as *maybe*: the wizard shows a maybe as a suggestion, unticked. The Decisor's local tier never starts a model, so with none running this costs nothing. The Decisor fits cheaply, so it is used; when it cannot help, the deterministic answer stands.

The switch "Understand unclear agent descriptions with the local model" (advanced, Agents and automation, on) is the owner's rule: the user may prefer that nothing reads the description but the keyword list. It is kept in the window's preferences (`cortex.agentNeedsLocalModel`) and sent with each request, like other per-device conveniences; the backend has nothing to store.

### D3. The wizard (webview: `pages/agent-wizard.ts`, DOM; `pages/agent-wizard-model.ts`, pure)

The model holds the step (1 to 3), the text, the chosen template, the detected and chosen connections, the schedule, and the draft promise; it has no DOM and no IPC of its own (they are passed in), so the flow is unit-tested.

- **Step 1, What it does.** A text area and the templates as chips (translated, D5). Picking a template fills the text with its description and keeps the template. "Next" needs a text of 8 characters or more; it asks `chat_agent_needs` and, without a template, starts drafting (`chat_draft_agent`) in the background so the draft is ready by step 3.
- **Step 2, What it needs to reach.** One card per *sure* connection, ticked, and per *maybe*, unticked; the others can be added from a short list. Each card says "Ready" or shows "Connect <name>": Email opens `openEmailSetup`, Calendar opens the calendar card in a dialog, Files opens Settings at Files, Web needs nothing (keyless search). Each set-up is a modal on top of the wizard; when it closes, the wizard re-reads readiness and stays on step 2. Going on with a connection not set up is allowed; the summary says it is not connected yet.
- **Step 3, When.** "Only when I ask", "Every day at [time]", "Every week on [day] at [time]", pre-chosen from the detected schedule; a monthly detection shows as its own option. "Create agent" is the only action that saves.
- **Saving.** The agent: the template (translated) or the draft; when the draft failed or is not back within its time, a fallback from the text (name from its first words, the text as instructions) so creating never depends on a model. Its tools: the draft's or template's, plus each ticked connection's (`email`; `calendar_events` and `find_contact`; `web_search` and `browser`; `filesystem`); an empty list stays empty (all tools, which includes them). Then, with a schedule, a task titled with the agent's name, running the user's text as the agent. Then the agent's page opens.
- **Advanced**, on every step, closes the wizard and opens the full form filled with what it has (draft or template, text, tools); nothing is saved until that form's "Create agent".

The old builder conversation (revising a draft by chat) goes; the full form edits everything.

### D4. The form and the page (n.º 18, 19)

- `editAgent`: the visible part is Name and avatar, "What it does" (description), Instructions, Tools ("All tools" and the tool chips, with Email and Calendar added and plain labels) and "When it runs" (the agent's schedules, with "Add a schedule" opening the task editor preset for this agent with its description as the prompt). Everything else is in a `<details>` "Advanced".
- `AgentPage`: the main button reads "Chat"; `.page-actions` wraps; the model stat reads "Chat's model"; `agentName` shows the title as a muted label without brackets (the org chart and the option text in "Reports to" drop the brackets too); the agent card's "Idle" uses a neutral badge (`status-badge` with no tone), "Working" stays a warning tone.

### D5. Translated templates (webview: `pages/agent-templates.ts`)

`AGENT_TEMPLATE_TEXT`: every template's name, description and instructions as shipped, so the catalogue holds them; a test reads `templates.rs` and fails when the two differ. The wizard and the template cards show them through `translate`, and an agent made from a template is saved with the translated name, description and instructions (what the user sees is what the agent is). Five languages; European Portuguese addresses the user as "tu"; the instructions keep tool names as written.

### D6. Stacked modals

`modal` closes on Escape only when its backdrop is the last one in the document, so Escape in a connection's set-up closes that set-up and leaves the wizard open.

## Layers

- `chat/automation/agents/needs.rs`: layer 2 (automation), uses `models/decisor` (layer 1) and `automation/tasks::Frequency`.
- `chat/commands/agents_commands.rs`: layer 3, a thin wrapper.
- Webview files as listed; no new process-wide state.

## Approval and sandboxing

Nothing here runs commands or reads files. The wizard gives an agent tools the user ticked; using them still goes through each tool's approval and policy. The description goes only to the default model the user set up (the existing draft) and, for unclear hints, to a local model the app already serves.

## Platforms

All the code is portable (Rust, the webview); nothing is platform-specific. The app check runs on Linux.

## Risks

- **Keyword false positives**: "pasta" (Portuguese for folder and for pasta), "mail" in "small", "news" in "newsletter". Word boundaries and tests for these; a false positive costs a ticked card the user can untick.
- **The draft is slow**: the draft starts at step 1's "Next" and step 3 waits at most 60 s for it, then uses the fallback.

## Notes from the implementation

- The ready-made agents on the Agents page also open the wizard (at step 1 with the template chosen), so a template's connections and schedule are offered the same way.
- Whether a calendar is set up is read through `connections/calendars.ts → hasCalendar`, so only Ligações calls the calendar command (the connections centre's guard test).
- "Pasta" is Portuguese for a folder and also food: it is a hint (Files suggested, unticked), not a sure word.
- Deleting an agent still leaves its scheduled tasks (existing behaviour, not changed here); the app check removed the task by hand.

## App check (2026-12-17)

Own Xvfb (:167), fresh home, private D-Bus with the mock keyring, Claude Haiku 5.5, interface in Portuguese. "Novo agente" → "um agente que lê os meus emails todas as manhãs e me resume" → step 2 showed Email ticked with "Ligar Email"; "Ligar Email" opened the email account dialog over the wizard and Escape came back to step 2 → step 3 had "Todos os dias" at 08:00 chosen and said Email was not connected yet → "Criar agente" saved "Resumo Matinal" (drafted by the model) with the Email tool and one daily task at 08:00. The agent's page showed "Chat", "Modelo da conversa" and the title without brackets; the form showed "Quando corre" with the task and "Avançado" folded. The agent and its task were then deleted.

## Follow-up: deleting agents and the draft's language

- Deleting an agent now deletes the scheduled tasks that run as it (`agents::delete(dir, id, keep_tasks)`), since the wizard creates them and they would otherwise run as a missing agent. The confirmation says how many go ("Também apaga a sua tarefa agendada.") and a "Manter as tarefas agendadas" checkbox keeps them (default: delete). The org tool's `remove` deletes them too.
- The drafting and refining prompts name the interface language with `title_language`, the helper the title prompt uses; for pt they ask for European Portuguese addressing the user as "tu", never "você". `api.draftAgent` sends `uiLanguage`.
- App check on Xvfb :167 with a fresh HOME: a pt description produced "Lê os teus emails… envia-te um resumo" and instructions in "tu"; the delete dialog showed the count and checkbox; after deleting, `chat/tasks.json` was `[]`. The HOME was deleted afterwards.
