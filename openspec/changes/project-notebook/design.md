# Design: project-notebook

## Context

`master` at `2823871f` (R4.1 `project-page` and R4.2 `chat-cards` merged, not archived):

- Each shared project chat keeps a `ChatCard` (topic, found, open, `updated_at`) in its conversation; the index carries it, and `index::project_cards(dir, project, except)` returns the project's shared chats with a card, in the sidebar's order, without opening any conversation file. `engine/cards.rs::refresh_card` updates it after a turn, spawned by `run_turn_on`; it asks `card_model` (the chat's own model when it runs here, else Rápido; `None` → extract) through `Host::connect_model`.
- `system_prompt` adds `sibling_cards` (OPTIONAL, `CARDS_BUDGET = 1_200` tokens measured by `cortex_kernel::prompt::tokens`).
- The artifact store (`cortex-store/src/artifacts.rs`, R2.11): `create`, `save` (a version only when the files differ), `load`, `list`, `manifests`, `envelope_at`, `files`, `file`, `delete`; sealed in `chat/artifact-store`. The envelope type `project-notebook` exists (internal group). The gallery lists only user types (`TypeGroup::User`).
- The turn state cache (`turn/state_cache.rs`) reads every manifest through `FileCache` keyed by file stamps (`canvases_for`), so a second turn reads no unchanged state file (`performance/turn`).
- The project page (`pages/project-home.ts`) fills a tab by its `PANELS` entry; `DEFAULT_PROJECT_TAB = 'chats'` (R4.1 D1 says R4.3 changes it).
- The R2.14 document editor (`canvas/document-editor.ts` + `editor/draft.ts`) edits Markdown in a sandboxed frame and is independent of the side panel.
- `ChatState::part::<T>()` keeps per-app state for a module without a process-wide static.

## Goals / Non-Goals

**Goals:** one notebook per project in the envelope, with history; consolidation from shared cards in the background, debounced, never in a turn's way; the person's edits never overwritten; the Caderno tab with view, Edit, History and "Atualizar agora", as the default tab; the notebook in every project chat's prompt within a measured budget shared with the cards; "A usar" in the chat header; no network call to anything the user did not set up.

**Non-Goals:** see the proposal's Out of scope.

## Decisions

### D1. The notebook is one `project-notebook` artifact; the project is its origin

Created on the first save (by consolidation or by the person) with `ArtifactStore::create`: type `ProjectNotebook`, title = the project's name, `provenance.origin.projectId` = the project id, the app's sealed store. Files of every version:

- `source/notebook.md` — the source (format `markdown`, `text/markdown`);
- `assets/notebook.json` — the record of D3 (`application/json`).

A version by Cortex has author `agent:cortex-notebook` (with `model:<reference>` when a model wrote it), one by the person `user:local`; each has a message ("Updated from 2 chats", "Edited", "Restored version 3"). The history is the envelope's `versions`; Restore saves an old version's files as a new version (append-only, as canvases do).

The notebook is found by its envelope: type `ProjectNotebook` and origin project. The turn reads it through the state cache's manifest scan (D7); commands and the background job through `ArtifactStore::list`. When two exist (two first saves racing on two devices) the oldest is the notebook. No id is stored in `Project`: the window saves whole `Project` values and would overwrite one written in the background.

It is not listed in the Artefactos gallery: it is an internal type and belongs to its project's page. Deleting a project deletes its notebook (`chat_delete_project`), as the person asked to delete the project.

*Rejected:* `chat/projects/<id>/notebook.md` + `notebook.history/` (report 08 §4.2) — report 09 §14 R4 asks the notebook to be born in the envelope, which also gives sealing, hashing and the uncapped history for free.

Layer: `grounding/project_notebook/stored.rs` (layer 1) over `storage` (layer 0).

### D2. Sections

A notebook is read as a preamble (text before the first `## ` line) and level-2 sections (`## Heading` + body up to the next `## `; `###` and below stay in the body). Headings compare trimmed and case-insensitively. Lines inside a fenced code block are never headings.

### D3. Who owns a section: the person's edits win

`assets/notebook.json`:

```json
{ "cortex": [{ "heading": "Alojamento", "fingerprint": "sha256:…" }],
  "dismissed": ["Orçamento"],
  "consolidatedAt": "2026-12-16T10:00:00Z" }
```

- A section is **Cortex's** when the record names its heading and the fingerprint of its body still matches; otherwise it is **the person's**. A section the person typed is not in the record; a Cortex section the person changed no longer matches. The preamble is always the person's.
- The fingerprint is the SHA-256 of the body's letters and digits, lower-cased: the editor's normalisation (bullets `*`→`-`, escapes, blank lines) does not make a section the person's, while changing any word does.
- A heading in `cortex` that is no longer in the notebook was **deleted by the person**: it moves to `dismissed` (at most 50, newest kept) and Cortex never writes that heading again.
- A save by the person writes the new Markdown with the head's record unchanged; ownership is then read from the text. A restore restores both files together.

**Merge** (`merge(current, record, proposals) -> (markdown, record)`, pure): sections stay in their order; a Cortex section with a proposal of the same heading gets the proposal's body; a proposal for a heading that is the person's or dismissed is dropped; a proposal for a new heading is appended. Nothing is ever removed. The new record lists the sections that are Cortex's after the merge, with fresh fingerprints for those written now.

The merge runs on the notebook as it is **when Cortex saves**, not when it started: if the person saved while the model was writing, their edit is already the head and is respected.

*Rejected:* per-section locks the person sets (report 08 §4.3) — an extra control that must be found and remembered; editing is the lock. A diff shown before saving — the background job has no one to show it to; History + Restore undoes any Cortex version.

### D4. Consolidation

`grounding::project_notebook::consolidate(current, cards, ask) -> Option<Proposals>`:

1. **Input cards**: the project's shared cards (`index::project_cards(dir, project, "")`, so a chat with sharing off, or any chat of a project with sharing off, is never read), keeping only those updated after `consolidatedAt` (all of them for "Atualizar agora"). None → nothing to do.
2. **Prompt**: the notebook's Cortex sections (may be rewritten), the person's sections (read only: "do not repeat or contradict them; they win"), the dismissed headings (never use), and the cards (chat title, topic, found, open). Reply: JSON `{"sections":[{"heading","body"}]}` with only the sections to add or rewrite. Suggested headings for a first notebook: goal, current state, decisions, next steps, open questions, in the chats' language. Caps: 12 sections, 1,500 characters a body, 80 a heading; a heading starting with `#` is cleaned.
3. **Parse** the first `{` to the last `}`; nothing usable → extract.
4. **Extract** (no model): one section per chat, headed by the chat's title, with the topic, a bullet per found item and a task-list item (`- [ ]`) per open question. Language-neutral, so it needs no translation.

`turn/engine/notebook.rs` (layer 2) runs it:

- `schedule(host, project)`: called after `refresh_card` saves a card. A per-project ticket in `ChatState::part::<NotebookJobs>()`; the task sleeps `QUIET = 30 s`, and only the latest ticket runs, so a burst of turns costs one consolidation.
- `run(host, project, Mode::Changed | Mode::All)`: takes the per-app consolidation lock (one at a time, so two jobs never write the notebook at once), reads the notebook and the cards, asks the model with a 90-second timeout, then re-reads the head, merges (D3) and saves one version when the Markdown changed (`Saved::Unchanged` otherwise). Emits `ChatEvent::Notebook { conversation_id, project_id }`.
- **Model** (`notebook_model`): when a card to fold came from a chat whose model runs on this computer (`profiles::runs_here`, read from the index row), that chat's model; else `profiles::resolve(dir, Profile::Fast)` (Rápido, or local with Privado on); `None` → extract, nothing sent. So text written by a local chat does not reach a cloud model through the notebook, and no service the user did not set up is contacted.
- "Atualizar agora" (`chat_refresh_project_notebook`) runs `Mode::All` at once and returns the new notebook; it is the only path a person waits on, and no turn does.

### D5. The notebook in the prompt, sharing the project budget with the cards

- A first version has no message (the store's `create` takes none); the tab calls it "Started".
- `NOTEBOOK_BUDGET = 1_500`, `PROJECT_BUDGET = 2_400` tokens (the context view's measure). The notebook section is the header plus whole sections in order while they fit; a section that does not fit is left out and counted ("(2 more sections of the notebook are not shown.)"); the preamble comes first.
- The cards get `min(CARDS_BUDGET, PROJECT_BUDGET − notebook tokens)`: 1,200 with an empty notebook (R4.2 unchanged), 900 with a full one. The notebook is the consolidated view; the newest cards add what it does not have yet.
- Section `project notebook`, priority USEFUL (above the cards' OPTIONAL, below the instructions), after `project` and before `project's other chats`. The header tells the model that the notebook is what is known so far and that the person's sections override chat summaries.
- `grounding::project_notebook::project_context(project, notebook, rows, model)` builds both sections **and** the "in use" record (D6) in one place, so the prompt and the header cannot disagree. A built-in local model (`local/…`) gets its short brief instead of the sections (as today), so for it only the instructions count as in use.

### D6. "A usar"

`ContextInUse { instructions: bool, notebook: Option<Timestamp>, chats: Vec<{id, title}>, chatsLeftOut: usize, sharing: ShareMode }`, from `project_context` (D5). `chat_project_context(projectId, conversationId)` computes it for the chat now (what its next turn uses), reading the index and the notebook, no sibling file.

Window: `core/context-in-use.ts` (pure, tested): `inUseItems(used)` → `['Instructions', 'Notebook', '2 chats']` (plural for the count), empty when nothing. The header of a project chat shows a button "Using:" followed by the items as chips joined by "+" (each translated alone, so no sentence is built from pieces). It opens a popover: the instructions (→ project page), the notebook with its date (→ Caderno tab), each chat used (→ opens it), how many did not fit, a note when sharing is off, and "Context details" (the existing context view). Reloaded when the chat changes (after each turn) and on a `notebook` event. It is drawn in both modes before the header's entries, not as a `simple-mode.ts` id (that table also drives a Code chat's ⋯ menu, which has no project line): R4's "Feito quando" puts it in every project chat.

### D7. The turn reads the notebook through the state cache

`TurnState::project_notebook(project)` scans `manifests()` with the cached envelopes (the same cache entries `canvases_for` uses, so nothing more is read) and loads the head's Markdown and record under the manifest's key and stamp. A second turn with no notebook change reads no file for it.

### D8. The Caderno tab (`pages/project-notebook.ts`, layer pages)

- **View**: a bar "Updated {daysAgo} by Cortex|by you" with "Update now", "History" and "Edit"; a muted line "Cortex keeps this notebook from the project's chats. Sections you write or change are yours: Cortex does not change them."; the Markdown through `ui/markdown.ts` (the only path for model text). Sections the person owns carry a small "Yours" mark (headings from `chat_project_notebook`'s `yours` list).
- **Edit**: `documentEditor` with a `DocumentDraft` (R2.14), Save / Cancel; Save → `chat_save_project_notebook` (one version, none when unchanged).
- **History**: the versions newest first (number, Cortex/you, date, message); choosing one shows it rendered with "Restore this version" and "Back".
- **Empty**: "No notebook yet" — Cortex writes it from what the project's chats decide and find, or the person starts it ("Write it", "Update now").
- **Update now**: disabled while running, toast "The notebook is up to date." when nothing changed.
- Refreshes on the `notebook` event for its project. `DEFAULT_PROJECT_TAB = 'notebook'`.

### D9. Commands (`commands/notebook_commands.rs`, layer 3)

`chat_project_notebook(projectId) -> NotebookView | null`, `chat_project_notebook_version(projectId, number) -> string`, `chat_save_project_notebook(projectId, markdown) -> NotebookView`, `chat_restore_project_notebook(projectId, number) -> NotebookView`, `chat_refresh_project_notebook(projectId) -> NotebookView | null`, `chat_project_context(projectId, conversationId) -> ContextInUse`. `NotebookView { markdown, versions: [{number, byCortex, at, message}], yours: [heading], updatedAt }`. Each validates the project id; thin wrappers. They have their own file, so their own permission: the knowledge permission stays under the plan's 50 commands. `chat_delete_project` (knowledge) deletes the notebook.

### D10. Project search finds the notebook (R4.5's slot)

`grounding/project_search.rs` left a slot for the notebook: `Origin::Notebook { section }` and one more ranked list in `search`. Each non-empty section is a document (its heading counts as part of it), ranked by keywords on its own list and fused with the chats and the library by reciprocal rank fusion, so each source weighs the same. The notebook is not embedded: it is short, and keywords on headings find it. Its cite tag is `[notebook: <heading>]` and its JSON `kind` is `notebook`. The notebook goes to every chat of the project whatever its sharing (D5), so a project whose chats do not share still finds it; the chats are left out as R4.5 decided.

## Layers

- `grounding/project_notebook.rs` + `project_notebook/stored.rs`: layer 1; use `storage` and `grounding::chat_cards`.
- `turn/engine/notebook.rs`: layer 2; uses grounding, models (profiles), storage.
- `commands/notebook_commands.rs` and `commands/knowledge_commands.rs`: layer 3.

## Approval and sandbox

Nothing runs a command or reads a file outside the app's data. The model summarises card text the person's chats already produced; it has no tools, its answer is parsed as data and merged as Markdown text, never executed, and reaches the page only through `ui/markdown.ts`. The notebook reaches prompts only of the same project's chats.

## Platforms

Linux, macOS and Windows alike: app data, the sealed store and model calls; no platform code.

## Risks

- A wrong notebook misleads every chat of the project. Mitigation: the person sees it on the default tab, can edit (their word wins) and restore any version; the prompt says the notebook is a summary.
- Cost: one Rápido call per project per quiet period with new cards, a few thousand characters in and out; with no model, nothing.
- A fact from a chat whose sharing is turned off later stays in the notebook until the person removes it (as with cards, R4.2): the switch stops future use.
