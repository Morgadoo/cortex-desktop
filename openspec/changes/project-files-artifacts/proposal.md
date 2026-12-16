# Proposal: project-files-artifacts

## Why

Roadmap phase **R4 (Projetos)**, package R4.6. Sources: report 09 §14 R4 ("Separador Ficheiros do projeto com os artefactos … 'Guardar os artefactos numa pasta à minha escolha' (e git)"), §9.1 (the Files tab has two groups, "Artefactos" made here and "Ficheiros de referência" brought in; an artifact made in a project's chat belongs to the project), §9.2 (Projeto → Ficheiros shows that project's artifacts), §6.3 (the store is sealed when encryption is on, so the readable folder becomes a choice, and it is what lets a project live in a git repository); report 10 §6.2 R4 ("Campo `fontes` no projeto") and §4.2 ("Projeto → Fontes do projeto"). Plan row R4.6: "A pasta escolhida lê-se fora do Cortex; teste do modo em claro". Depends on R4.1 (`project-page`, design D4 says how to fill the Files tab) and R2.11 (`artifact-store`, sealed at rest by decision B5).

Today the project page's Files tab lists only the project's reference files. What the project's chats made (documents, decks, sheets, diagrams, apps) is only in Library → Artifacts, mixed with everything else. The store is encrypted at rest, so nobody can read a project's documents outside Cortex or keep them in git. A project has no place to say which folders, libraries and links it draws on, which R9 (Hub pessoal) needs as "Fontes do projeto".

## What Changes

- **The Files tab shows the project's artifacts** beside its reference files: the artifacts made in the project's chats and those that name the project, with the gallery's own cards and miniatures (the gallery is reused, scoped to the project, not copied). An artifact opens in the panel beside them. The tab's count is artifacts plus reference files.
- **New artifacts record their project at birth**: an artifact made in a chat that is in a project names that project in its origin (`origin.projectId`, already in envelope v1 but never written until now).
- **"Save in a folder of my choice" (Guardar numa pasta à minha escolha)**: on this computer, a project can keep a plain-text copy of its artifacts in a folder the user picks: each artifact in its own readable folder (`<title>-<8 hex of the id>/`) with its current files as they are (Markdown, Mermaid, CSV, HTML, images…), its exports (R2.15's DOCX and PDF, a deck's PDF) and its manifest. The copy is written when the folder is chosen, and again whenever an artifact of the project is created, changed, restored or exported. The store itself stays encrypted.
  - Turning it on is explicit: the user picks the folder, then confirms a dialog that says the copy is not encrypted and anyone with access to the folder can read it. The tab says while it is on where the copy goes and that it is plain text, with **Turn off** and **Change folder**.
  - Writing is confined: every path is checked as text (no `..`, no absolute path, nothing in `.git`, no name Windows forbids), each folder on the way is looked at without following symbolic links, and a link at a file is refused. A folder inside Cortex's own data folder or inside a `.git` folder is refused when chosen.
  - **Files are never deleted by Cortex**: turning the copy off, changing the folder, deleting an artifact or deleting the project leave the copied files where they are, and the interface says so (the gallery's delete question says the copy stays). The copy goes one way: a file edited outside Cortex is replaced the next time its artifact changes, which the tab also says.
  - The setting is kept per computer (`chat/project-folders.json`, sealed like the rest of the data, not synced): a folder path means nothing on another computer.
- **A `sources` field on the project** (the reports' `fontes`): the folders, libraries and links the project draws on, each with its kind, target, an optional name and when it was added. Shown in the Files tab under "Sources", where the user adds (folder by the picker, a library from a list, a link by its address) and removes them. Chats do not read them; the tab says so. R9 turns them into the Hub's source records.
- New strings in five languages (European Portuguese with "tu"); styles on the design tokens only.

## Capabilities

### New Capabilities

- `projects/project-files`: what the project page's Files tab shows (artifacts, reference files, sources), the plain-text folder copy (when it is written, where, its path rules, turning it off, what happens to files on delete), and the project's `sources` field.

### Modified Capabilities

None. `artifacts/gallery` keeps its requirements; it gains a project scope used by the Files tab, described in the new capability. `artifacts/envelope` already defines `origin.projectId`.

## Impact

- Rust: new `src-tauri/src/chat/toolkit/project_folder.rs` (layer 1, toolkit) with tests; `toolkit/gallery.rs` (the resolved project and whether a plain copy is kept); `toolkit/canvas.rs` (`origin_of` names the chat's project; the save paths call the copy), `toolkit/canvas/versions.rs`, `toolkit/document_export.rs`, `toolkit/presentation.rs` (call the copy after a write); `toolkit/code/deliverables.rs` (its path checks reused); `cortex-store`: `store.rs` (`Project.sources`, `ProjectSource`), `artifacts.rs` (`export_bytes` reads an export's kept copy); `commands/knowledge_commands.rs` (`chat_save_project` checks sources; new commands for the folder and the source picker); generated `handlers.rs`, `commands.ts`, `ipc.ts`.
- Webview: `canvas/gallery.ts` (an embedded, project-scoped gallery), `canvas/gallery-model.ts` (the project filter and the delete question with a copy), new `pages/project-files.ts` (the Files tab) and `core/project-sources.ts` (pure: link and source rules) with tests; `pages/project-home.ts` and `pages/project-panels.ts` (the Files entry moves out); `styles/app/pages/project-page.css`.
- `src-tauri/i18n/{pt,es,fr,de,ar}.json` and `catalog.json`.
- No network call. Nothing leaves the computer: the copy goes to a local folder the user picks. Linux, macOS and Windows alike (the path rules are the same everywhere; `O_NOFOLLOW` is Unix-only, and on Windows the look without following links before opening does the work, as in R3.11).

## Out of scope

- Moving or linking an existing artifact to a project from the gallery ("Mover para um projeto"); this change lists the ones whose envelope already names the project.
- Reading the copy back (two-way sync), versioning by git (`"versioning": "git"`), or the plain store mode of report 09 §6.4 (the store moving into the folder).
- Chats reading the project's `sources`, validation and trust levels of sources, the Hub's source records (R9).
- The Library's "all / this project" scope (R4.8, its own change).
- No data or settings migration (project rule): older artifacts without `origin.projectId` are found by their chat's project.
