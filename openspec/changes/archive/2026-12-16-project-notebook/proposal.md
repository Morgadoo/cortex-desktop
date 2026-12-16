# Proposal: project-notebook

## Why

Roadmap phase **R4 (Projetos)**, package R4.3. Report 08 §4.3 (point 3, the notebook; point 4, what reaches each chat's prompt) and §4.4 (the Notebook tab and the "Contexto do projeto" indicator), §7 phase 1; report 09 §6.7 and §14 R4: the project notebook is born in the artifact envelope (`type: project-notebook`). R4's "Feito quando" asks that "O topo do chat diz o que está a usar ("A usar: instruções + 2 chats")".

After R4.2 each project chat keeps a card, and a new chat receives its siblings' cards. That is a list of what each chat said, newest first, cut at 1,200 tokens: a project with many chats loses its older decisions, and nothing gives the project one place where what is known is written down, readable and correctable by the person. The notebook is that place: a living Markdown document per project, written by Cortex from the cards in the background and edited by the person, whose word wins.

R4.4 (decisions) builds on it: accepted decisions will feed the same consolidation and the same prompt budget.

## What Changes

- **A notebook per project**, stored as one `project-notebook` artifact in the app's artifact store (sealed by default, every version kept, R2.11), with the project as its origin. Its source is `source/notebook.md`; a small record `assets/notebook.json` says which sections Cortex wrote and which the person removed. The history is the artifact's versions, each by Cortex or by the person.
- **Background consolidation**: after a chat's card is updated (R4.2), the project's notebook is consolidated from the cards that changed, at most once per project in a 30-second quiet period, in the background; a turn never waits for it. It adds or rewrites sections only, from the cards of chats that share with the project. It is written by the Rápido profile, or by the chats' own model when a card came from a chat whose model runs on this computer; with no model, or when the model fails, a cheap extract writes one section per chat instead. No other service is contacted.
- **Person's edits win**: a section the person wrote or changed since Cortex wrote it is theirs: consolidation never rewrites or removes it, and a section the person deleted is not added back.
- **The Caderno tab** shows the notebook rendered, with Edit (the R2.14 document editor), History (each version, by whom and when, with Restore) and "Atualizar agora" (consolidate now from every shared card). It becomes the project page's default tab.
- **The prompt**: a project chat receives the notebook (up to 1,500 tokens) beside its siblings' cards; the two share a 2,400-token project budget, so the cards get what the notebook leaves, never more than their own 1,200.
- **"A usar: …"**: the chat header of a project chat says what the chat uses from its project (instructions, notebook, n chats) and opens the details: which chats, when the notebook changed, and the existing context view.
- Strings in five languages; CSS on tokens.

## Capabilities

### New Capabilities

- `projects/project-notebook`: the notebook artifact, its consolidation and who wins, the Caderno tab, the notebook in the prompt and its budget, and the "A usar" view.

### Modified Capabilities

- `projects/project-page` (R4.1): the project opens at the Notebook tab; the Notebook tab no longer says the project has none.
- `chat/simple-mode`: the chat header also shows "A usar" for a chat in a project, in both modes.
- `performance/turn`: the notebook is read through the turn's state cache.

## Impact

- New `src-tauri/src/chat/grounding/project_notebook.rs` (+ `project_notebook/stored.rs`, tests): sections, ownership and merge, the consolidation prompt and parser, the extract, the prompt sections and their budget, what the chat uses; reading and writing the artifact.
- New `src-tauri/src/chat/turn/engine/notebook.rs`: the debounced background consolidation and its model; `engine.rs` schedules it after a card is saved; `system_prompt` adds the notebook; `engine/prompt.rs` gains the section.
- `grounding/chat_cards.rs`: the prompt section reports which cards it kept.
- `turn/state_cache.rs`: the project's notebook, cached by file stamps.
- `base/events.rs`: a `notebook` event so an open Caderno tab refreshes.
- `grounding/project_search.rs`: the notebook is one more source of `search_project` (R4.5's slot).
- `commands/notebook_commands.rs` (new): notebook commands and `chat_project_context`; `commands/knowledge_commands.rs`: deleting a project deletes its notebook.
- `webview/pages/app/pages/project-notebook.ts` (new), `core/project-page.ts` (default tab), `pages/project-home.ts` (`PANELS`), `core/context-in-use.ts` (new, the "A usar" model), `chat/chat-view.ts`, `chat/simple-mode.ts`, `core/api.ts`, styles, generated types and commands, strings.

## Out of scope

- Decisions (R4.4) and `search_project` (R4.5); the notebook does not cite messages yet (cards do).
- Locking sections by hand, and a diff to review before Cortex saves (report 08 §4.3 suggests both): ownership by edit makes the first unnecessary for now; the history with Restore covers the second.
- Publishing the notebook to the Hub (R10), and showing it in the Artefactos gallery: it is an internal type, shown in its project.
- Updating the notebook on a schedule or on archive; it follows card updates and "Atualizar agora".
- Data migrations: none (rule "Sem migrações").
