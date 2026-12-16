# Proposal: task-artifacts

## Why

Roadmap phase **R3 (Código)**, package R3.11. Source: report 09 §14 (row R3: "Entregáveis de uma tarefa (`origin.codeTaskId`). 'Copiar para o repositório'. Diagramas de arquitetura.") and §10 (the Código row: "Só é artefacto o que a tarefa produz fora da árvore de trabalho (`origin.codeTaskId`). Um artefacto pode ser copiado para o repositório por decisão da pessoa."). Plan row R3.11: a task's diagram shows in the gallery with its origin.

Today a document or diagram the assistant makes in a code task's chat is recorded as made in that chat only. The gallery cannot say which task or repository it belongs to, the task cannot list what it produced, and putting a diagram into the repository means exporting it to a folder and moving it by hand.

## What Changes

- **Origin**: an artifact created in a code task's chat records `origin.codeTaskId` and a new optional `origin.repoId` (the task's repository) in its envelope, beside `chatId`. The envelope schema v1, its Rust and TypeScript types and the envelope spec gain `repoId`; it is optional, so every existing manifest stays valid.
- **Gallery**: a card of a task's artifact says "Task X · repository"; a new Origin filter keeps the artifacts of one repository or one task. The filter shows only when some artifact came from a task.
- **Deliverables**: the Alterações panel of a task's chat gains "Deliverables (N)", the task's artifacts, each with Open and "Copy to repository".
- **Copy to repository**: writes the artifact's exportable file (Markdown for a document or presentation, the Mermaid source for a diagram, the file for code and images, CSV for a sheet, HTML for a one-file app) into the task's worktree at a path the person confirms (proposed `docs/<title>.<ext>`). Paths outside the worktree, absolute paths, `..`, any symbolic link on the way and anything under `.git` are refused; an existing file is replaced only after a second confirmation. The Alterações panel then shows the file as an uncommitted change. Available from the deliverables list and from the gallery card's menu.
- Strings in five languages; CSS on tokens.

## Capabilities

### New Capabilities

- `code/task-artifacts`: a task's deliverables (listing them from the task) and copying one into the task's worktree, with its path rules.

### Modified Capabilities

- `artifacts/envelope`: provenance names the code task's repository (`origin.repoId`).
- `artifacts/gallery`: a task's artifact shows its task and repository; the gallery filters by repository or task.

## Impact

- Schema: `docs/schemas/artifact-envelope-v1.schema.json` (`origin.repoId`); `crates/cortex-artifacts` (`Origin.repo_id`).
- Rust: `toolkit/canvas.rs` and `canvas/versions.rs` (the origin of a new artifact), `toolkit/gallery.rs` (task and repository on each item), new `toolkit/code/deliverables.rs` (list, exportable file, safe write), `commands/code_commands.rs`, `commands/exports_commands.rs` (shares the exportable file), `handlers.rs`, `permissions/commands.toml`, generated types.
- Webview: `canvas/gallery.ts`, `canvas/gallery-model.ts` (+ tests), `chat/changes.ts`, new `chat/deliverables.ts`, CSS.
- No network call; no model tool. Linux, macOS and Windows alike (Windows-forbidden names are refused on every system).

## Out of scope

- Copying an SVG or PNG drawing of a diagram: it needs the drawing on screen and stays in the artifact panel's Export menu; the repository gets the Mermaid source, which renders on the common git hosts.
- Multi-file apps (a ZIP has no place in a working tree) and other types without a single file; the menu entry is not offered for them.
- Keeping the copy in step with later versions of the artifact, or recording the copy in the envelope's `exports` (whose paths must stay inside the artifact folder).
- Deleting a task's artifacts when the task is deleted (R3.8's cleanup decides); they stay in the gallery with "a deleted task".
- Back-filling `codeTaskId` for artifacts made before this change. No migration: the app has no users yet.
