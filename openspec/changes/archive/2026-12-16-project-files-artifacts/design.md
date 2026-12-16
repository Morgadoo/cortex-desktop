# Design: project-files-artifacts

## Context

See proposal.md for why. Current behaviour on `master` at `bee792af`:

- `pages/project-home.ts` mounts one panel per tab from `PANELS` (R4.1 design D4); the Files panel (`pages/project-panels.ts → filesPanel`) lists the project's library documents and has "Add files".
- `toolkit/gallery.rs → list` gives one `GalleryItem` per user-type artifact, with `projectId` read from `origin.projectId` only. `toolkit/canvas.rs → origin_of` never writes `projectId`, so no artifact names its project today; the chat's project (`ConversationSummary.project_id`) is the only link.
- `canvas/gallery.ts → GalleryPage` draws the Library's Artifacts tab: Create row, controls, cards with miniatures (`gallery-previews`), and the artifact panel beside it (`setPanelHost`).
- The store (`cortex-store::artifacts`) is sealed; every write goes through `create`, `create_with_original`, `save` and `record_export`, called from `toolkit/canvas.rs` (create, save), `toolkit/canvas/versions.rs` (restore, image, a person's import or template), `toolkit/document_export.rs` and `toolkit/presentation.rs` (exports).
- `toolkit/code/deliverables.rs` (R3.11) writes one file inside a worktree: `safe_relative` (text rules), `real_folders` (no links on the way), `write_inside` (no link at the file, `O_NOFOLLOW` on Unix).
- `chat/projects.json` is synced between devices (`storage/sync.rs`).

## Goals / Non-Goals

**Goals:** the project's artifacts in its Files tab with the gallery's cards; a per-computer plain-text copy, confined to the chosen folder, written on every change and stoppable; a `sources` field shown on the page; tests for each.

**Non-Goals:** see the proposal's Out of scope.

## Decisions

### D1. Which artifacts belong to a project (`toolkit/gallery.rs`, layer 1)

`project_of(envelope, chats)`: the envelope's own `projectId` (an artifact linked to the project), else `origin.projectId` (made in the project), else the project the origin chat is in now (`list_conversations`, read once per listing; covers artifacts made before this change). `GalleryItem.projectId` carries that result, so the window filters on one field. From now on `origin_of` writes the chat's project into `origin.projectId` at birth, as report 09 §9.1 says.

A chat later moved out of the project keeps its newer artifacts in the project (their origin says so) and takes its older ones along (they follow the chat). This is accepted: the origin is the record of where it was made.

### D2. The Files tab (`pages/project-files.ts`, layer: pages)

`filesPanel` moves from `project-panels.ts` to a new `pages/project-files.ts` (R4.1 D4: a package fills its tab in its own module), and has three sections, each with a heading:

1. **Artifacts** — a `GalleryPage` built with the project (R4.8's scope argument) and `{ embedded: true }`: no page header, no Create row (new artifacts are made in the project's chats), no footnote; its controls, cards, miniatures, list view, Export/More/Delete and the side panel are the gallery's. It keeps the items R4.8's `artifactProject` gives to the project: the item's `projectId` (D1), else its chat's project. One rule serves the Library's project scope and this tab. Empty: "No artifacts yet" and that what the project's chats make shows here. Above the cards, the **plain-text copy** row (D3).
2. **Reference files** — the current list and "Add files", unchanged.
3. **Sources** — D5.

Count (`COUNTS.files` and the panel's `setCount`): artifacts plus reference files. The count filters `chat_gallery` with the same `artifactProject`.

`GalleryPage(changed, project, options)`: R4.8 added `project`; this change adds an optional third argument `options: { embedded?: boolean; onCount?: (n) => void }`, and the Library keeps calling it without one. Only the embedded gallery hides its whole controls row while it is empty; the Library keeps R4.8's behaviour (only the Type select hides).

### D3. The plain-text copy (`toolkit/project_folder.rs`, layer 1)

**Setting.** `chat/project-folders.json`, a `SettingsFile` sealed like the rest: `{ "<projectId>": { "path": "<absolute>", "since": "<RFC 3339>" } }`. Per computer: the file is not in the sync list, because a path means nothing elsewhere. Deleting a project removes its entry.

**Choosing.** `chat_choose_project_folder(projectId)` opens the system folder picker in Rust (the window never sends a path), then `choose(config_dir, project_id, folder)`:
- refuses a folder that does not exist or is not a folder, one inside Cortex's data folder (its contents would be plain text beside the sealed store, and would sync), and one with a `.git` component (`Refusal::Git`; the repository's root is fine, its `.git` is not);
- stores the canonical path, then copies every artifact of the project (D1) and returns `{ path, copied, failed }`.
The window asks for confirmation **before** the picker opens (D4), so nothing is written without the user having read that the copy is plain text.

**Stopping.** `chat_stop_project_folder(projectId)` removes the entry. Nothing on disk is touched.

**Layout.** In the chosen folder, one folder per artifact named like a plain store's (`cortex_artifacts::title_slug` + `-` + the id's last 8 hex, or the 8 hex alone), fixed once made: a later title change keeps the existing folder, found by its suffix and its `artifact.json`'s id. Inside: `artifact.json` (the envelope, plain JSON), the head's files at their store paths (`source/…`, `assets/…`), and each recorded export at its path (`exports/document.docx`, `exports/slides.pdf`). The exports' bytes are read from the store's kept copy, checked against their hash (`ArtifactStore::export_bytes`, new).

**When it is written.** `copy_artifact(config_dir, &envelope)` runs after each store write in the toolkit (create, save, restore, a person's import or template, image, export), when the artifact's project (D1) has a folder on this computer. It never fails the save that called it: a failure is logged (`log::warn`, no content, no path of the user's files beyond the artifact id) and counted when the user turns the copy on. Internal types are never copied.

**Confinement.** Every file goes through `code::write_confined(root, rel, bytes, replace = true)` (R3.11's `write_inside` without its log line, which names a task's worktree) with `root` the canonical chosen folder, checked again before each copy (still a folder, not a link): `safe_relative` refuses `..`, absolute paths, `.git` and names Windows forbids; `real_folders` makes each folder without following a link and refuses a link or a file in the way; a link at the file is refused, and on Unix the file is opened with `O_NOFOLLOW`. A refused file is skipped and logged; the others are written.

**Files are not deleted.** Turning off, changing the folder, deleting an artifact or deleting the project leave what was copied. A file the head no longer has (an app that dropped a file) is left too. Reasons: the folder is the user's, may be a git repository where a deletion is a change they did not ask for, and a file edited outside could be lost. The gallery's delete question gets a second sentence when the artifact has a copy (`GalleryItem.copied`): "Its plain-text copy in the project's folder stays; delete it there if you no longer want it."

**One way.** Cortex writes, never reads the folder. A file edited outside is replaced the next time its artifact changes; the tab's row says so.

### D4. The copy row in the Files tab

- Off: a muted line "Keep a plain-text copy of these artifacts in a folder of your choice, to read them outside Cortex or keep them in git." and a secondary button **Save in a folder of my choice**. It opens `confirmDialog('Save a plain-text copy?', …)` saying: the copy is not encrypted, anyone who can open the folder can read it; Cortex updates it whenever an artifact changes; it never deletes files there. Confirm → picker → the result toast ("12 artifacts copied to …" with `plural`, or how many failed).
- On: a note (`role="note"`, the `lock-open`-like `unlock` icon) "A plain-text copy of these artifacts is kept in {0}. It is not encrypted. Files edited there are replaced when the artifact changes." with **Change folder** and **Turn off**. Turn off confirms: "Stop the plain-text copy? The files already in {0} stay there."

The row is shown to every user (not behind advanced options): it is the R4 promise of report 09 §14 and the only way to read a project's work outside Cortex; it is off until chosen.

### D5. `sources` on the project (`cortex-store::store`, layer: crates; UI in `pages/project-files.ts`)

Report 10 names a project's `fontes` (§6.2 R4) and shows them as "Fontes do projeto" (§4.2), records that R9 turns into Hub sources (§4.3: a source has a canonical address, a kind, a publisher…). R4 prepares the list only:

```rust
pub struct ProjectSource {
    pub kind: ProjectSourceKind,   // folder | library | link
    pub target: String,            // an absolute path, a library id, an http(s) URL
    #[serde(default)] pub name: String,   // what the user calls it; empty shows the target
    pub added: DateTime<Utc>,
}
pub struct Project { …, #[serde(default)] pub sources: Vec<ProjectSource> }
```

Code names are English (`sources`); the interface says Fontes / Sources. `chat_save_project` checks them (at most 100; a link is `http://` or `https://` with a host; a folder path is absolute; a library id names an existing library; targets at most 2 000 characters; no duplicate kind+target) and refuses the save with a sentence otherwise. The Sources section lists them (icon by kind, name or target, the target muted when a name is set, Remove), and **Add** opens a menu: *A folder…* (`chat_pick_source_folder`, the picker in Rust, returns the path), *A library…* (a menu of the user's libraries not yet listed), *A link…* (an inline field; Enter adds, Escape cancels; the window checks the address with `core/project-sources.ts → parseLink` before sending). A link opens in the browser through the existing external-link path; a library opens Library → Files. The intro says: "The folders, libraries and links this project draws on, kept with the project. Chats do not read them; they read the reference files above."

### D6. Approval and sandboxing

No model tool reaches any of this: the copy runs after the store's own writes, and the folder is chosen only by the user's click, a confirmation and the system picker. Writing is confined as in D3. Nothing runs commands. No network call.

### D7. Tests

- Rust, `project_folder/tests.rs`: turning on copies the project's artifacts (and not another project's) as readable files (`source/document.md` reads the Markdown); a save updates the file; an export lands in `exports/`; a title change keeps the folder; `..`, a link on the way and `.git` are refused (`write_inside` via the module, and `choose` refusing a `.git` folder and the data folder); after stopping, a save writes nothing; the files stay after stop and after the artifact is deleted.
- Rust, `gallery.rs`: `project_of` order (envelope, origin, chat); `origin_of` names the chat's project.
- Rust, `cortex-store`: `sources` round-trips through `save_projects`/`load_projects`; a project without the field reads as none.
- Rust, `knowledge_commands`: source checks (link scheme, relative folder, unknown library).
- TypeScript: `gallery-model.test.ts` (`inProject`, the delete question with a copy), `core/project-sources.test.ts` (`parseLink`, labels), and a source check that `PANELS.files` comes from `project-files.ts`.

## Risks / Trade-offs

- **Plain text leaves the encryption.** Mitigated by the explicit confirmation, the note while on, and the setting being per computer. It is the feature (report 09 §6.3).
- **Stale files.** Deleted artifacts leave their folder; the user deletes it. Chosen over deleting user files.
- **Concurrent saves** of the same artifact write the same file one after the other; the last write is the newest head, because each copy reads the envelope it was given after its own save. A crash mid-write leaves a partial file that the next change replaces.
- **Cost.** A copy rewrites the artifact's files on each change (one artifact, a few KB typically); turning on copies the whole project once.
