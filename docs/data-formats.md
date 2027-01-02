# Data formats

What Cortex keeps on disk, and the version of each format. From versão pessoal 1 (v1), a stored
format changes only with a migration step (CONTRIBUTING rule 9). The mechanism is
`cortex_store::data_folder` (V1.2 `data-migrations`; design in
`openspec/changes/data-migrations/design.md`).

## The manifest: `data-format.json`

At the root of the data folder (see the README for each platform's path), plain JSON, never
sealed:

```json
{
  "formatVersion": 1,
  "writtenBy": "1.0.0",
  "formats": { "settings": 1, "connections": 1, "conversations": 2, "library": 2, "automation": 1,
               "toolkit": 1, "models": 1, "integrations": 1, "activity": 1, "artifactStore": 1,
               "machines": 1, "encryption": 1, "liveRuns": 1,
               "packages": 1 }
}
```

| Key | Meaning |
|---|---|
| `formatVersion` | The manifest's own layout. Above 1: written by a newer app, refused |
| `writtenBy` | The app version that made the folder or last migrated it |
| `formats` | One version per format (below). A format missing is recorded at its current version with no step; an unknown key is refused |

It is also the **v1 marker**: v1 writes it on its first start in an empty folder, and no build
before v1 did. A folder with files and no manifest was made before v1.

## At start

Before anything else reads the folder (`src-tauri/src/data_folder.rs`, called first in
`app::before_any_window`):

1. **Empty folder** (no files, or only `.DS_Store`, `Thumbs.db`, `desktop.ini`): the manifest is
   written with every format at its current version.
2. **No manifest, files present** (before v1, such as the beta `v0.6.0-beta.3`): a release build
   renames the folder to `<folder>-antes-da-v1-<YYYY-MM-DD>` beside it (`-2`, `-3`… when taken),
   starts with an empty folder, and leaves `data-notice.json` for the window: one dialog with
   **Open the old folder** and **Continue**. Nothing is deleted. A debug build never moves it; it
   logs what a release would do. `CORTEX_PRE_V1=move` sets it aside, `CORTEX_PRE_V1=adopt` writes
   the manifest and keeps the data as v1.
3. **A version above this app's**, an unknown format, or a manifest that cannot be read: one
   dialog ("Cortex can't open your data"), then quit. Nothing writes to the folder.
   An old folder that cannot be renamed, or a folder where the manifest cannot be written, ends
   the start in the same way, with what to do. An old folder goes back to its place.
4. The at-rest key is unlocked, only when the folder passed the steps above.
5. **A version below the current one:** the migration steps run in order (D2). Before the first,
   what they touch and the manifest are copied to `data-backups/<YYYY-MM-DD-HHMMSS>/` with
   `backup.json`; the two newest backups are kept. If a step fails, everything is put back from
   the backup and a dialog says so; the app does not start on the data.

## Adding a migration step

When a change alters a stored format after v1:

1. Raise the format's version in `Format::current` (and the file's own version, if it has one).
2. Add a `Migration { format, from, touches, run }` to `data_folder::migrate::steps`, where
   `touches` lists every path the step may change, relative to the data folder.
3. Test it on a folder at the old version: the result, and that a failure puts it back.

A step may read and write sealed files: it runs with the key in hand. It must not need the
network, a window or a model.

## Formats

The data folder (`~/.config/io.github.morgadoo.cortex-desktop` on Linux,
`~/Library/Application Support/…` on macOS, `%APPDATA%\…` on Windows). "Own version" is a
version inside the files themselves, which must equal the manifest's.

On Linux each start makes this folder and the one of local data (`~/.local/share/io.github.morgadoo.cortex-desktop`)
open to their owner only (0700). A folder that is a link, or of another account, is left as it is, and the log says so.

| Format | Files | Owner | Version | Own version |
|---|---|---|---|---|
| `settings` | `settings.json`, `accounts/<id>/settings.json`, `diagnostics.json`, `reset-pending`, `chat/dictation.json`, `chat/browser.json` | `settings.rs`, `reporting.rs`, `reset.rs`, `dictation.rs`, `inapp_browser.rs` | 1 | — |
| `connections` | `accounts/<id>/mcp_servers.json`, `connector_state.json`, `mcp_tools/`, `proton_mail.json` | `tools/` | 1 | — |
| `conversations` | `chat/conversations/`, `index/`, `backups/`, `trash/`, `projects.json`, `project-folders.json`, `instructions.json`, `sync.json`, `sync-state.json`, `sync-kept/`, `message-box/history.json` (the last 300 messages typed, each with the chats it was sent in; a folder of its own, so that the daily copies do not take it; not synced) | `cortex-store::store`, `storage/`, `grounding/typed.rs` | 2 | each conversation's `schema` (2; older ones are upgraded when read) |
| `library` | `chat/memories.json`, `knowledge.json`, `canvases/confidential-memories.json`, `canvases/confidential-knowledge.json`, `canvases/confidential-chats.json`, `libraries/`, `embeddings.json`, `search.json`, `extraction.json`, `calendars.json`, `calendar-copies.json`, `feeds.json`, `wikipedia-wait.json`, `ui-language.json`, `ui-translations/` | `grounding/`, `ui/` | 2 | Memory revisions in `previous`; missing sources become `unknown`. |
| `automation` | `chat/agents.json`, `agents/`, `tasks.json`, `workflows.json`, `skills.json`, `learning.json`, `lifecycle.json`, `code-tasks.json`, `agent-routing.json`, `repos/`, `skills/` (root) | `automation/`, `toolkit/code/` | 1 | — |
| `toolkit` | `chat/sandbox/`, `sandbox-runs/` (what a run that goes on put there; the names as hashes), `sandbox.json`, `script-tools/`, `tools/`, `openapi/`, `workbench*`, `computer.json`, `agent-envs/`, `hooks.json`, `tool-outputs/`, `vault.json`, `audio.json` | `toolkit/`, `turn/`, `storage/vault.rs`, `multimedia/` | 1 | — |
| `models` | `chat/providers.json`, `privacy.json`, `acp-agents.json`, `decisor-log.json`; `models/device.json`, `models/decisor-vectors.json` | `models/` | 1 | `decisor-log.json`: `v` (1) |
| `integrations` | `chat/slack.json`, `discord.json`, `telegram.json`, `api-server.json`, `shares/` | `integrations/` | 1 | — |
| `activity` | `chat/audit/`, `page-reads/`, `recent-files.json`, `traces.db` | `storage/`, `cortex-traces` | 1 | page reads: `v` per line (1); `traces.db`: SQLite `user_version` (1); `application_id` is 1 once text that earlier versions left in it was removed |
| `artifactStore` | `chat/artifact-store/` | `cortex-store::artifacts` | 1 | `artifact.json`: `schemaVersion` (1); `items.json`: `formatVersion` (1); `app-data.json` (what a mini app stored with `localStorage`, beside its manifest, not synced): `formatVersion` (1) |
| `machines` | `machines/containers.json`, `chat/agent-runs/` | `cortex-machines`, `automation/` | 1 | — |
| `encryption` | `chat/encryption.json` | `cortex-store::at_rest` | 1 | `enabled`, and `finished` once every file is encrypted; without it the next start goes on encrypting; `programsOpened` once the files of other programs that an earlier version encrypted are open again; then a start looks at them only if `traces.db` is encrypted, missing or cannot be read |
| `liveRuns` | `chat/live-runs/` | `automation/live_runs/` | 1 | `run.json`: `formatVersion` (1); `events.jsonl`, `control.jsonl`: `v` per line (1). Both logs seal each line separately (`at_rest::seal_line`). Only the window appends commands, with increasing `seq`; the executor records the result. Turning encryption on or off skips the folder; its runs last a day ([`execucoes-partilhadas.md`](execucoes-partilhadas.md) §2) |
| `packages` | `chat/packages/state.json` (the switch of package protection, the versions a person allowed in one project, each with its checksums, and when the list was last updated), `list.gz` (the list of reported packages, when newer than the app's own) | `toolkit/packages/` | 1 | `state.json`: `formatVersion` (1); `list.gz`: the second word of its first line (1), then the date of its newest record. A list that cannot be read is not used: the app's own is. The packages of a repository are read from its lockfiles each time and not kept |

A skill is on unless something says otherwise. `chat/skills.json` holds what the person chose on
this computer and is not synced; it wins. Without a choice there, `enabled: false` in the front
matter of the skill's `SKILL.md`, which is synced, makes it start off. The skill that an import set
aside carries that line, so it starts off on every computer, and turning it on counts on that one. A
Cortex from before this line ignores it.

A routine in `chat/tasks.json` may have `savedByPerson`, true while its instructions are as the person
saved them in the editor. A file without it does not say, which counts as not saved there, so it needs
no step. Cortex from before this line ignores it.

A tool in `chat/script-tools/` may have `unchecked`: earlier tests that no signature vouches for. A file
without it has none, so it needs no step.

`chat/canvases/confidential-memories.json` and `confidential-knowledge.json` hold the memories and
the knowledge pages that are confidential, each as a list of the same records as `memories.json`
(its `items`) and `knowledge.json`. They are encrypted and synced as those are. An entry is in one
of the two places; one that is in both, after a stop between two writes, counts as confidential. A
record has `classification` (`null` is Internal; one that is not known counts as confidential) and
`byChat`, true while a chat it came from is confidential or was when it was last there. A page names
those chats among its `sources`, as `<chat id="…"/>`. The files are
in this folder because an earlier Cortex syncs it and takes nothing from them: there the person does
not see these entries, and they are not lost. The copy of each day, `chat/backups/<date>/state/`, has both
under the same names.

`chat/canvases/confidential-chats.json` has the ids of confidential chats that were deleted, as
`[{"id": "…"}]`, and nothing else of them. What came from one of these in a project's notebook,
decisions or tasks stays confidential once the chat is gone; while the chat exists, the file is not
asked about it. It is encrypted, synced, joined and copied each day as the two above. An earlier
Cortex syncs it and does not use it.

In a project's notebook, `origins` in `assets/notebook.json` has the chats that a section came from, by
its heading in small letters, where `cortex` does not say: the person changed the section, or took
text from another one. In a task list, `chats` has the chats beside `source` that changed a task, or
that its decision came from. An earlier Cortex ignores both and drops them when it saves.

In `chat/project-notes/*.migrated.json`, the pages of a notebook in a connected folder, `chats` has the chats
that changed a page with the notes tools: its section then comes from them too. A file from before has
none. An earlier Cortex ignores it and drops it when it publishes the notebook again.

In a conversation, `toolsRead.earlier` has the ids of what messages referred to that were deleted or
replaced since: they count for the memories, pages, sections, decisions and tasks that came from it. A Cortex from before ignores it and
drops it when it saves the conversation.

`chat/sync.json` has how much the last sync did as counts, `lastTotals`. A file from before has a
sentence in English instead, `lastReport`: it opens, and the window shows the time alone until the next
sync. No step is needed.

It also has `lastDamaged`, the damaged files that were not sent, and `lastMended`, where those are whose
place a good copy took. An earlier Cortex ignores both.

The question before an imported skill takes a name waits in memory for an hour at most, and not over
a restart. A replacement that fails is undone; one cut short by the end of Cortex is not, and the
earlier skill is then in `skills/<name>-old/`.

Also in the data folder, and not formats of their own:

| Path | What | Why it has no version |
|---|---|---|
| `data-format.json` | the manifest | it is the versions |
| `data-notice.json` | the notice the window shows once | read once and deleted |
| `.activity-gap.json` | two times, a number and a reason: what the activity log could not record and has not yet said, never what was done; plain, as the reason may be that there is no key | read, or counted as unknown when it cannot be; deleted once the log says it (a `gap` entry, which versions before it report as damaged) |
| `no-tray-notice-seen` | an empty mark: on a computer with no tray icon, closing the window was explained | its presence is all it says |
| `data-backups/` | copies made before a migration | copies of other formats, with their versions in `backup.json` |
| `chat/restore-points/` | copies of the files of a chat's own folder, for going back in it, and records of what each request changed (`toolkit/folder_points/`) | kept 30 days at most; a record that cannot be read is removed |
| `cache/` (trial copies of the data), `chat/previews/`, `chat/favicons/`, `chat/quarantine/` | caches | rebuilt when lost or unreadable |
| `chat/canvases/` (but for the three files named `confidential-*`), `chat/versions/` | written before R2.11 and R8.9; no longer read | left on disk by earlier builds |

### Outside the data folder

| Where | What | Version |
|---|---|---|
| The OS keychain, service `io.github.morgadoo.cortex-desktop` (on Windows, DPAPI files under `%LOCALAPPDATA%\…\secrets`) | provider keys, connector credentials (the email password with the servers and username it was given for, after `cortex-email-v2:`), the at-rest key | Not files Cortex lays out: one secret per name. The names are the format (rule 9). The old folder set aside before v1 stays readable, because the same at-rest key is kept |
| The local data folder (`~/.local/share/…`, `%LOCALAPPDATA%\…`, `~/Library/Application Support/…`) | local models, code tasks' worktrees, logs | Downloads, git checkouts and logs: not moved with the data folder and not migrated |
| The window's local storage (in the local data folder) | per-device conveniences: theme, language, "welcome done", panel widths (`core/prefs.ts`, keys `cortex.*`) | None: each value is checked when read and falls back to its default (`choice`, `flag`) |

## The artifact envelope v1

`docs/schemas/artifact-envelope-v1.schema.json`, reviewed before v1 (design D6 of
`data-migrations`): no field renamed or dropped. Before the first public release R6.20a adds
the optional `provenance.runOutputs` below (CONTRIBUTING rule 9). Earlier development builds
reject manifests containing it. Every struct refuses unknown fields, so **after release any
new field in `artifact.json` is `schemaVersion` 2**, with a migration step for the
`artifactStore` format. The one known inconsistency, a version's `created` beside the
artifact's `createdAt`, is left for that v2.

`runOutputs` is an append-only array, uncapped like `versions`. Omitted means no evidence;
never infer a binding from the birth record `origin.agentRun`. Each entry has a `versionId`
(an existing UUIDv7 in this manifest) and an `invocation`. This stores `agentRun` (including
`taskId`, trigger, timestamps and the agent's name at the time, 1–200 characters), `chatId`,
the starting `model` reference (1–512 characters), `effort` (`fast`, `low`, `think`, `deep`)
and `place` (`computer`, `machine`, `worktree`). Local IDs have 1–128 ASCII letters, digits,
dots, underscores or hyphens. A run ID occurs once per artifact; several runs can name the
same version. No prompt, credentials, tool arguments or file paths belong in this record.

`list_run_outputs` resolves `(agent, task, run)` locally, optionally requiring an exact
`expected` pair `[artifactId, versionId]`. `recorded` returns the invocation, safe labels and
kinds, with the single `run-report` first. Missing reports, conflicting execution details and
absent requested pairs return `unavailable`. A private conversation or report returns `private`
and nothing else; other private files are left out of the list. This is metadata, not permission
to read the blobs; opening still checks the artifact's access rules.

`list_agent_run_outputs` accepts at most twelve chat IDs and reads the local manifests once for
all of them, without contents or previews. It returns the complete, consistent invocations of
chats that are not private, and never ordinary chat artifacts. The window joins them by the full
identity `(agent, task, chat, run)`, not by run ID alone, activity ID, current settings or title.

The canvas wire type includes each stored version's persistent ID when it is available. Older
responses may omit it; the window treats an omitted ID as unknown and never substitutes the
current head or another version for a recorded link.
