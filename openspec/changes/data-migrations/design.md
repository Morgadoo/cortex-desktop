## Context

Versão pessoal 1 (v1) is the first version whose data later versions must read. Until now the rule was "no migrations": formats changed freely and packages replaced data instead of converting it (CONTRIBUTING rule 9, decision F2). The beta `v0.6.0-beta.3` is a test build with no upgrade path, and the owner's own profile, written by debug builds, is in the same folder a release uses (`io.github.morgadoo.cortex-desktop` under the platform's config folder).

The data folder holds about sixty files and folders (`docs/data-formats.md`), most of them under `chat/` and sealed with the at-rest key when the person turns encryption on; the artifact store is always sealed. The key is read from the keychain at start (`at_rest::unlock_at_start`), before anything else reads the folder.

## Goals / Non-Goals

**Goals:** every saved format has a version that start can read; one tested way to change a format (a migration step with a backup and a restore); newer data is never written to; a folder from before v1 is set aside, never deleted, and the person is told in one sentence with a way to open it.

**Non-Goals:** real migrations (none is needed yet); converting the beta's data (F2); moving the local data folder (models, worktrees, the window's storage, logs); downgrades.

## Decisions

### D1. One manifest at the root, `data-format.json`, holds a version per format

```json
{ "formatVersion": 1, "writtenBy": "1.0.0", "formats": { "settings": 1, "conversations": 2, … } }
```

A format is one area of the folder with one owner (the rows of `docs/architecture.md` "Where data lives"): `settings`, `connections`, `conversations`, `library`, `automation`, `toolkit`, `models`, `integrations`, `activity`, `artifactStore`, `machines`, `encryption`. It is a closed set: `cortex_store::data_folder::Format`, an enum.

Why a manifest rather than a field in each file:
- most files are sealed, so a version inside them cannot be read before the key is in hand, and a start that cannot read a version cannot refuse it;
- there are about sixty files written by about forty types: a field in each would touch every type for no gain, since a migration step changes one area at a time anyway;
- one atomic file is also the reliable v1 marker D4 needs.

Files that already carry a version keep it, and the manifest's value for their format is the same number: chats (`schema`, 2), `artifact.json` (`schemaVersion`, 1), `items.json` (`formatVersion`, 1), page reads (`v`, 1), the Decisor's log (`v`, 1). The trace database gets SQLite's `PRAGMA user_version = 1`, and `cortex-traces` stops using a database whose `user_version` is newer (statistics are then off; nothing is written to it). The manifest is plain JSON, written through a temporary file, never sealed.

A format missing from the manifest is one this folder never had (a format added by a later version): it is recorded at its current version, with no step. A key the app does not know, or a `formatVersion` above 1, means a newer app wrote the folder: refused (D3).

Considered: one version for the whole folder. Rejected: a change to one area would force a "migration" of all of them, and a backup of the whole folder (gigabytes of artifacts) for a change to `settings.json`.

### D2. Migrations: in order, with a backup, restored on failure

`cortex_store::data_folder` (storage crate, below `chat/`) has:

- `Migration { format, from, touches, run }`: one step from `from` to `from + 1` of one format; `touches` names the paths (relative to the folder) the step may change. The list of steps is empty in v1.
- `migrate(dir, manifest, plan, now)`: for each format below its current version, the steps from its version to the current one, in order (formats in the enum's order). A missing step is a bug and is reported as a failure before anything is touched.

Before the first step, every path the steps touch and the manifest are copied to `data-backups/<YYYY-MM-DD-HHMMSS>/`, with `backup.json` naming the versions before. If a step fails, every touched path is put back from that copy (paths that did not exist are removed) and the manifest is restored; the person sees a dialog saying their data was put back as it was and that nothing was lost (`Failed`). On success the manifest gets the new versions and `writtenBy`, and only the two newest backups are kept.

Migrations run after the at-rest key is unlocked, so a step can read sealed files, and before the app's own start (`chat::commands::setup`, background services, the window). Moving aside and refusing run before unlocking, since they read nothing sealed.

A failed migration blocks the start: running v1 code on data of the older format is the corruption the backup is there to prevent. The dialog tells the person to install the version they used before.

### D3. Newer data is refused, and nothing is written to the folder

When a format's version is above what this app knows (or the manifest is unreadable or has an unknown format), start shows one native dialog, "Cortex can't open your data", says the data was saved by a newer version and left untouched, and quits. Nothing runs that could write: the trial sweep, the script-tool signing key, the window and the background services are all skipped. The text is translated through `ui_text` in the language the window last used. The command-line modes (`-p`, `chat`, `eval`, `config`) do not run either; the sentence is also printed on standard error.

An unreadable manifest is refused rather than treated as "before v1": treating it as before v1 would move a v1 folder aside because of one damaged file.

### D4. A folder from before v1

Detection: the folder exists and holds at least one file (ignoring `.DS_Store`, `Thumbs.db`, `desktop.ini` and empty folders), but no `data-format.json`. v1 writes the manifest on its first start in an empty folder, so every folder v1 made has one; no build before v1 wrote it.

In a **release build** the folder is renamed to `<folder>-antes-da-v1-<YYYY-MM-DD>` beside it (`-2`, `-3`… if that exists). Nothing is deleted. A new folder is made with the manifest and `data-notice.json`, which the window reads at start: one dialog in plain words, "Cortex started fresh", saying the data from a test version was kept in a separate folder and nothing was deleted, with **Open the old folder** and **Continue**. Continue deletes the notice; the old folder stays. Because the window's own storage lives in the local data folder and is not moved, the window also clears "welcome done", so the person gets the welcome again in an empty app.

The keychain is not touched: the old folder's sealed files stay readable with the same key (`unlock_at_start` reuses the key it finds).

If the rename fails (on Windows, a file held open by another program), the folder is left as it is, the start goes on without a manifest, and the next start tries again; the failure is logged.

**Debug builds never move the folder.** The owner's profile is written by debug builds and will look "before v1" when v1 ships. A debug build logs one line saying what a release would do and how to choose, and goes on with the folder as it is:

- `CORTEX_PRE_V1=move`: set it aside as a release build does (used for the app check);
- `CORTEX_PRE_V1=adopt`: write the manifest and keep the data, which then counts as v1 (the owner's choice for his own profile);
- unset or anything else: leave it, unmarked (no migration runs on an unmarked folder).

This follows the owner's rule that a behaviour in doubt gets a default and a setting: the release has one safe behaviour, and the choice is for the developer, who reads the log. An environment variable, not a setting in `settings.json`, because settings live in the very folder in question.

The e2e profiles (`e2e/user-journeys/run.sh`) write a manifest, so they are v1 folders in any build.

### D5. Where the code lives

| Module | Layer | What |
|---|---|---|
| `cortex-store/src/data_folder.rs` | storage crate | formats, manifest, `inspect`, `prepare` (empty, before v1, newer), notice file |
| `cortex-store/src/data_folder/migrate.rs` | storage crate | backup, steps, restore, pruning |
| `src-tauri/src/data_folder.rs` | app root, beside `reset.rs` | start (`before_any_window` and `setup`), the dialogs, `CORTEX_PRE_V1`, three thin commands for the notice |
| `cortex-traces/src/lib.rs` | traces crate | `user_version` |
| `webview/pages/app/shell/data-notice.ts` | shell | the notice dialog |

The three commands (`data_folder_notice`, `dismiss_data_folder_notice`, `open_old_data_folder`) take no path from the page: the folder to open is the one in the notice file. No process-wide static: the start's result is passed from `before_any_window` to `setup` as a value (`Startup`). The log is not up before Tauri, so what start found is printed on standard error at once and written to the log by `setup` (found in the app check: a log call before the log plugin is lost).

### D6. The artifact envelope v1, reviewed before it freezes (blocker 7, risk 3)

Each field of `docs/schemas/artifact-envelope-v1.schema.json` was read against its use in the code on 18/12:

| Field | Finding | Decision |
|---|---|---|
| `$schema` + `schemaVersion` | Redundant, but the URN lets editors validate without a fetch, and `schemaVersion` is what D1 reads | Keep |
| `versions[].created` vs `createdAt` / `modifiedAt` / `agentRun.startedAt` | The one inconsistent name: a version's own moment is `created`, the artifact's are `…At` | Keep. A rename touches the schema, both examples, the fixtures and about 30 uses in Rust and TypeScript, some in files other packages are changing now, for no change a person sees. Written down so that a v2 can fix it with its migration |
| `versioning` (`store`/`git`), `provenance.derivedFrom`, `retention`, `license`, `permissions`, `visibility: organization` | Not used yet by the personal app | Keep. Every struct refuses unknown fields, so a field added later is a v2 with a migration; an unused optional field costs nothing on disk and keeps the hub and organization tiers (R9–R12) inside v1 |
| `extensions` | Where the hub's fields go (`hub:`), still open in R9.2 | Keep |
| `exports`, `render`, `capabilities.grantedForVersion` | Used | Keep |
| `deny_unknown_fields` on every struct | Makes a newer envelope an error instead of data lost on rewrite | Keep, and state the rule: any new field in `artifact.json` is `schemaVersion` 2, with a migration step for the `artifactStore` format |

No field is renamed or dropped: nothing in v1 is wrong enough to be worth a change now, and none of the cheap ones would be seen by a person. The rule above is added to `docs/data-formats.md`.

### Platforms

Paths are joined with the platform's separator; the folder is `~/.config/…` (Linux), `~/Library/Application Support/…` (macOS) and `%APPDATA%\…` (Windows), as `reporting::early_config_dir` finds it. Renaming a folder is atomic on all three when the target is beside it. On Windows a rename fails while another program holds a file open; D4 says what happens then. The dialog and "open the folder" use the same code on all three (`tauri-plugin-dialog`, `open`).

### Approval and sandboxing

Nothing runs commands or lets a model act. The only new file actions are the app's own, at start, inside its own data folder and beside it. Opening the old folder hands a path the app chose to the system's file manager, on the person's click.

## Risks / Trade-offs

- **[A beta user loses their chats from view]** → They are not deleted: the notice says where they are and opens the folder. F2 said the beta's data does not carry over, and the beta's notes say so.
- **[The owner's profile]** → Debug builds never move it; `CORTEX_PRE_V1=adopt` makes it a v1 folder when he chooses.
- **[A manifest that does not match the files]** (someone deletes `data-format.json`) → the folder is treated as before v1 and moved aside, not deleted; the notice opens it.
- **[A second instance at the same time]** The check runs before the single-instance plugin. A second launch reads the manifest only; it moves or migrates nothing that the first instance has already done, because the first wrote the manifest.
- **[Backups take space]** Only what a step touches is copied, and two backups are kept.
- **[Migrations block start on failure]** → Safer than running new code on old data; the dialog says how to keep working.

## Migration Plan

This change adds the framework and no migration. When v1 is published, `openspec/config.yaml`'s rule "Do not plan data or settings migrations" is removed (V1.4), and from then on a proposal that changes a stored format plans its step here.
