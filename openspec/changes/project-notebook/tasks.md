# Tasks: project-notebook

## 1. The notebook: sections, ownership, consolidation, prompt (grounding)

- [x] 1.1 `grounding/project_notebook.rs`: sections (D2), the record and ownership by fingerprint, `merge` (D3), the consolidation prompt and parser, the extract (D4), the notebook prompt section, `project_context` with the shared budget and `ContextInUse` (D5, D6); `chat_cards::prompt_section` also reports which cards it kept. Unit tests: sections and code fences; formatting alone keeps a section Cortex's; a person's edit is kept and other sections still update; a deleted section is not added back; proposals for new headings are appended; the extract writes a section per chat; an unusable reply falls back; the notebook budget (≤ 1,500, whole sections, counts the rest); notebook + cards ≤ 2,400 and cards ≤ 1,200; the in-use record matches the sections
- [x] 1.2 `grounding/project_notebook/stored.rs`: find, create, save (by Cortex or the person, keeping the record), versions, a version's text, restore, delete (D1); tests: created with the project as origin and one Cortex version; history Cortex → person → Cortex; restore adds a version; the text is not in the clear on disk; the gallery does not list it

## 2. Background consolidation and the prompt (turn)

- [x] 2.1 `turn/engine/notebook.rs`: `NotebookJobs` in `ChatState::part`, `schedule` (30-second quiet period, latest ticket runs), `run` (one at a time, merge on the head as it is when saving), `notebook_model` (local chat's model, else Rápido, else extract); `refresh_card` reports the project when it saved a card and `run_turn_on` schedules; `ChatEvent::Notebook`. Tests with a fake model on a `TestHost`: consolidation from cards writes the notebook; a chat with sharing off is not sent; an edit made while the model runs survives; a burst schedules one run; no model → extract and no request
- [x] 2.2 `TurnState::project_notebook` (D7) and the notebook in `system_prompt` / `engine/prompt.rs` (D5): tests that a new chat's prompt has the notebook, another project's has not, and a second turn reads no notebook file
- [x] 2.3 The notebook in `search_project` (D10): `Origin::Notebook`, a keyword list fused with the chats and the library, the tool's description; test: a matching section is found and cited, a section that does not match is not, and a project that does not share still finds it

## 3. Commands

- [x] 3.1 `chat_project_notebook`, `chat_project_notebook_version`, `chat_save_project_notebook`, `chat_restore_project_notebook`, `chat_refresh_project_notebook`, `chat_project_context` in `commands/notebook_commands.rs` (D9); `chat_delete_project` deletes the notebook; regenerate `handlers.rs`, `permissions/commands.toml`, the TypeScript commands and types

## 4. Interface

- [x] 4.1 `pages/project-notebook.ts`: view, Edit (R2.14 editor), History with Restore, Update now, empty state, refresh on the `notebook` event (D8); `PANELS.notebook`; `DEFAULT_PROJECT_TAB = 'notebook'`; adapt `core/project-page.test.ts` and the `projects` user journey
- [x] 4.2 `core/context-in-use.ts` with tests (items, plural, nothing used); the header's "Using:" button and its details popover in `chat/chat-view.ts`, drawn in both modes beside the header's entries (not a `simple-mode.ts` id: a Code chat's header has no project line)
- [x] 4.3 Styles on tokens (`check:tokens`); run `node scripts/ui-strings.mjs` and translate the new strings into pt (tu), es, fr, de and ar; `npm run check:i18n`

## 5. Checks

- [x] 5.1 In the running app (fresh profile with the Secret Service mock, claude-haiku-5-5): two chats in a project; the notebook updates; an edit survives the next consolidation; "Using:" shows; screenshots
- [ ] 5.2 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate project-notebook --strict`
