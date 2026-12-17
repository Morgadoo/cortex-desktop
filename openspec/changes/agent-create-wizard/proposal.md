## Why

Roadmap phase **R6 (Agentes)**, package R6.7, from report 03 §4.3 (case `ux-47`), §5 n.º 2, 18 and 19, §6 "Agentes", and report 04 M6. The R6 "Feito quando" asks that creating an agent "que lê os emails todas as manhãs" offers "Ligar Email" and the schedule before saving.

Today "New agent" drafts an agent from a sentence and then opens a form of about 20 technical fields. In `ux-47` the drafted agent "that reads my emails every morning" was saved with no email tool (the draft's tool list does not even offer Email) and no schedule; the form said nothing; the chat later told the user to "connect an email tool" and nothing offered to. The ready-made templates are in English, and the agent's page has an off-screen main button, an English "Composer's model" card, a title in square brackets and a green "Idle" badge.

## What Changes

- **A 3-step wizard replaces the "New agent" dialog.** (1) *What it does*: free text, or a translated ready-made template. (2) *What it needs to reach*: the connections the description needs (Email, Calendar, Web, Files), each shown as ready or with a "Connect" button that opens that connection's own set-up on top of the wizard and comes back to this step. (3) *When*: "Only when I ask", "Every day at…" or "Every week on… at…", pre-chosen from the text ("todas as manhãs" → every day at 08:00). Nothing is saved before "Create agent" on step 3; then the agent is saved with the tools its connections need, and the schedule as a scheduled task that runs as the agent.
- **"Advanced" opens the full form** with what the wizard has so far, from any step.
- **Detection of needed connections is deterministic**: keywords in Portuguese, English, Spanish, French and German, plus template metadata (a template's tools name its connections). Words that only hint at a connection ("messages", "meetings") are put to the Decisor's local tier when a local model is already being served, never the cloud; when it cannot answer, the connection is offered as a suggestion. An advanced setting, "Understand unclear agent descriptions with the local model" (on), turns that off (the owner's rule: where several behaviours are valid, the user chooses).
- **The draft's tool list gains Email**, so a drafted agent can be given it.
- **The agent form (n.º 18)**: Name, avatar, what it does, instructions, tools in plain language and when it runs are shown; title, manager, models, budget, reminder, starters, libraries, vault, group and the other switches move under "Advanced". Email and Calendar join the tool choices.
- **The agent's page (n.º 19)**: the main button says "Chat" and the actions wrap instead of overflowing; the model card says "Chat's model"; the title shows as a muted label, not in brackets; "Idle" is a grey badge.
- **The templates are translated** into the five languages (European Portuguese with "tu"); an agent added from a template is saved in the interface language.
- A modal opened on top of another closes alone on Escape (the wizard stays open under a connection's set-up).

## Capabilities

### New Capabilities

- `agents/create-wizard`: creating an agent in three steps, the detection of the connections and schedule a description needs, and the translated templates.

### Modified Capabilities

None.

## Impact

- `src-tauri/src/chat/automation/agents/needs.rs` (new): detection, schedule, and the Decisor question for unclear hints. `agents/templates.rs` unchanged in content.
- `src-tauri/src/chat/commands/agents_commands.rs`: `chat_agent_needs`; `commands.rs`: `email` in the draft's tool list.
- `src-tauri/src/settings/schema.rs`: one advanced switch under Agents and automation.
- `webview/pages/app/pages/agent-wizard.ts`, `agent-wizard-model.ts`, `agent-templates.ts` (new); `agents.ts`, `agent-list.ts`, `ui/overlay.ts`, `settings/permissions.ts`, styles; new strings in five languages.
- No new dependency. No network call: the local tier reads only a server the app already runs.

## Out of scope

- A "Connect email" button inside the chat when a tool is missing (the second half of n.º 2): it belongs to the chat's tool errors, not to creating an agent.
- The email set-up itself (provider buttons, report 03 n.º 16; done in R8.4) and the agent's machine (R6.1–R6.6).
- The rest of the Agents page (the routing switch, the empty Organization section) and the scheduled-task editor's wording.
- Revising a draft by conversation, as the old dialog did: the full form under "Advanced" edits everything.
