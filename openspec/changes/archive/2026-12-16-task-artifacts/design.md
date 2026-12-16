# Design: task-artifacts

## Context

On `master` at `99b515f` (R2.11–R2.15, R3.1, R3.2, R3.5 to R3.7 merged):

- Artifacts live in the store (`cortex-store::artifacts`, re-exported as `chat::artifacts`); canvases are its artifacts (`toolkit/canvas.rs`). A new canvas or image is created in `canvas::write_code` and `canvas::create_image` (`canvas/versions.rs`) with `origin: { chatId }` only.
- The envelope schema v1 already has `origin.codeTaskId` (`localId`) and the Rust `Origin` has `code_task_id`; nothing writes it. `origin` is closed (`additionalProperties: false`, `deny_unknown_fields`).
- A conversation carries `code_task_id`; a task (`toolkit/code/tasks.rs`) has `repo_id`, `title`, `worktree`, `state` and its chats; repositories have `id`, `name`, `path`.
- The gallery (`toolkit/gallery.rs` → `GalleryItem`, `canvas/gallery.ts`, `canvas/gallery-model.ts`) says where an artifact came from with `sourceLabel` and filters by type, words and date.
- Exporting a canvas to a file is `commands/exports_commands.rs → chat_export_canvas`: the stored file for diagrams, code and images; Markdown, CSV/XLSX, HTML or ZIP for the others, chosen in a save dialog.
- The Alterações panel is `chat/changes.ts → openChanges`; `chat_code_changes` returns the chat's active task.

## Goals / Non-Goals

**Goals:** record the task and repository on new artifacts; show and filter them in the gallery; list a task's deliverables; copy one into the worktree safely and show it in Alterações.

**Non-Goals:** see the proposal's Out of scope.

## Decisions

### D1. `origin.repoId`, an optional `localId`

The schema's `origin` gains `repoId` (`$ref: localId`), described as "the code task's repository"; `Origin` gains `repo_id: Option<LocalId>` with the same serde attributes as its siblings, so ts-rs gives `repoId?: LocalId`. Ids, not names, as the other origin fields: names change and live in the app's own files; the gallery resolves them when it lists (D3). Optional, so every manifest written before stays valid; the examples are not changed (they are complete for their own case, and a document example with both a project and a task would be misleading). `docs/reports/09` keeps its sketch; the schema and the envelope spec are the reference.

### D2. The origin of a new artifact comes from its chat

`canvas.rs` gets `origin_of(config_dir, conversation_id) -> Result<Origin, ChatError>`: `chatId` as today and, when the conversation (`store::load_conversation`) has a `code_task_id` whose task still exists (`code::load_task`), `codeTaskId` and `repoId`. A conversation that cannot be read gives `chatId` only (the canvas must still be made). Both create paths (`write_code`'s `None` arm and `create_image`) use it. Subagent chats already inherit `code_task_id` from their parent, so their artifacts count for the task too. Existing artifacts keep their origin on later versions: the store keeps provenance on `save`.

### D3. The gallery item carries its task, resolved once per listing

`GalleryItem` gains `task: Option<TaskOrigin>`:

```rust
pub struct TaskOrigin {
    pub id: String,
    pub repo_id: Option<String>,
    pub title: Option<String>,     // None: the task no longer exists
    pub repo_name: Option<String>, // None: the repository is no longer listed
    pub chat_id: Option<String>,   // the task's own chat, while the task is active
    pub worktree: Option<String>,  // while active: where a copy goes, and the panel's title
    pub copyable: bool,            // active task and a type with one file (D5)
}
```

`gallery::list` reads repositories and tasks once (`code::list_repos`, `code::list_tasks`) and fills each item from maps. A task's `repo_id` wins over the manifest's when they differ (the manifest may predate `repoId`).

`gallery-model.ts`: `sourceLabel` says `Task {0} · {1}` (or `Task {0}` without a repository, `From a deleted task · {0}`, `From a deleted task`) whenever `item.task` is set; otherwise the chat/project text as today. A new `originChoices(items)` lists repositories (by name) and their tasks (by title) that have artifacts, and `filterGallery` takes `origin: 'all' | 'repo:<id>' | 'task:<id>'`. The page draws a `<select>` with one `<optgroup>` per repository ("All of {0}" first, then its tasks); it is shown only when `originChoices` is not empty. Sentences are whole (`plural`/`{0}` slots), so translations hold.

### D4. Deliverables: one command, drawn in the Alterações panel

`code_commands.rs → chat_task_deliverables(conversation_id) -> Vec<GalleryItem>`: the gallery list kept to items whose `task.id` is the conversation's `code_task_id` (an empty list for a chat without one). In `chat/changes.ts`, when the panel knows the chat's task, a "Deliverables" button with the count shows on the line under the header, beside the pull request bar (in the header itself it crowded the panel's title out at 1440 px); it opens a popover (`chat/deliverables.ts`) with one row per artifact (type icon, title, Open, "Copy to repository" when `copyable`). Open closes the panel and opens the artifact in the chat's side panel (`openArtifact`), as the panel is a modal over the chat.

### D5. The exportable file, shared with Export

`canvas.rs → repo_file(config_dir, id) -> Result<Option<(String /*extension*/, Vec<u8>)>, ChatError>`: the current version as the one file Export writes by default — the stored file for `diagram`, `code`, `image` (their own extension: `.mmd`, `.py`, `.png`…); `.md` for `document` and `slides`; `.csv` of the first sheet for `sheet`; `.html` for a one-file `app`; `None` for a multi-file app. `chat_export_canvas` uses it for the diagram/code/image branch, so both write the same bytes. The proposed path is `docs/<slug>.<ext>`, the slug being the app's shared `support::names::slug` of the title (lower-case ASCII letters and digits joined by `-`, at most 60 characters; `artifact` when empty). The person can change it before copying. `copyable` (D3) is `repo_file` being possible for the type, decided from the type and, for apps, the content, without reading the blobs for other types.

### D6. The write: `toolkit/code/deliverables.rs` (layer 1, `toolkit/`)

`copy_to_worktree(config_dir, artifact_id, path, replace) -> Result<CopyOutcome, ChatError>`:

1. The artifact's envelope (`canvas::load` checks the id); its `origin.codeTaskId` → `code::load_task`; refused when absent or not `Active`. The worktree is the task's `worktree`, canonicalized, and must be a directory.
2. `safe_relative(path) -> Result<Vec<String>, Refusal>`: trimmed; refused when empty; absolute (`/`, `\`, a drive `C:` or a UNC prefix); a segment that is empty, `.` or `..`; a segment equal to `.git` ignoring ASCII case; a character Windows forbids (`<>:"|?*`, control characters, `\` is a separator); a segment ending in `.` or space; a Windows reserved name (`CON`, `NUL`, `COM1`…). The same rules on every system, so a path accepted on Linux is valid on Windows too.
3. Folders, one part at a time from the worktree: `symlink_metadata` — a directory goes on; a symbolic link (or a Windows junction, which `symlink_metadata` reports as a link) or a file is refused; a missing one is made with `create_dir` (not `_all`), so a link swapped in between two steps is seen at the next step.
4. The file: `symlink_metadata` — a link or a folder is refused; an existing file with `replace == false` returns `Exists` and writes nothing. The write opens with `create_new` when the file is absent (fails on anything appearing there, link included) or, to replace, with `O_NOFOLLOW` on Unix (`std::os::unix::fs::OpenOptionsExt`) and a fresh `symlink_metadata` check on Windows, then `write_all`.

```rust
pub enum CopyOutcome {
    Copied { path: String },  // forward slashes, relative to the worktree
    Exists { path: String },  // nothing written: the page asks before replacing
    Refused { reason: Refusal },
}
pub enum Refusal { Invalid, Outside, Link, Git, Folder, NoFile, TaskGone }
```

A refusal is a value, not an error string, so the page says it in the person's language. I/O failures stay errors. Nothing is logged but the relative path.

**Approval and sandbox.** Only a button the person presses calls `chat_copy_artifact_to_repo`; no model tool copies, and the command is not in any tool list. It writes one file, inside the worktree of the task the artifact came from, which is a folder in the app's own data the person already gave the task (R3.1, R1.4's session scope); it never touches the main checkout, `.git`, or anything reached through a link. No git command runs: the file stays uncommitted for the person to review and commit.

### D7. Showing the result

`openChanges(conversationId, folder, onRemoved?, select?)`: a `select` path opens the panel on Uncommitted with that file's row chosen. From the deliverables popover the panel reloads with `select`; from the gallery card, `openChanges(task.chatId, task.worktree, undefined, path)` opens over the gallery. A toast says "Copied to {0}." either way.

### D8. Layers and commands

`deliverables.rs` is in `toolkit/code/` (layer 1) and uses `toolkit/canvas.rs` and `toolkit/gallery.rs` (same layer) and `chat::artifacts`; commands stay thin in `commands/code_commands.rs`; both commands are listed in `handlers.rs` and `permissions/commands.toml` like the other `chat_code_*` commands. Generated types: `TaskOrigin`, `CopyOutcome`, `Refusal`, the changed `Origin` and `GalleryItem`.

## Risks / Trade-offs

- **The task changes repository** never happens (a task's repository is fixed), so `repoId` cannot go stale; a removed repository only loses its name in the gallery.
- **Reading every task per gallery listing**: one directory read per repository, as the Código list does; cheap next to reading every manifest.
- **A race between the checks and the write** on Windows (no `O_NOFOLLOW`): the window is the time between `symlink_metadata` and `open`, inside the user's own worktree, by the user's action; accepted.
- **Mermaid source, not SVG**: GitHub and GitLab render `.mmd` in Markdown fences only; the person can still export SVG from the panel. Recorded in Out of scope.
