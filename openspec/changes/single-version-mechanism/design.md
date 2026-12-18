## Context

Where versions are kept today (survey of 18/12, master 553473d6):

| What | Where | How | Cap | Sealed |
|---|---|---|---|---|
| Documents, sheets, apps, images, diagrams, code (canvases) | `chat/artifact-store` | Envelope versions, content-addressed blobs | None (C3) | Always (B5) |
| Project notebook, decision log, task lists | `chat/artifact-store` | Same | None | Always |
| Agents, workflows, script tools, memories, knowledge pages, instructions, agents' notebooks, scheduled tasks | `chat/versions/<kind>/<id>/<time>.json` (`cortex-store::versions`) | Whole JSON per version; production in `<id>.production.json` | 30 | Only with the switch on |
| Skills and script tools' use | `traces.db` (`cortex-traces::registry`) | A counter and a 16-hex hash, no content | — | No |
| Code task worktrees | `refs/cortex/checkpoints/<task>/<n>` in the repo | git commits | 20 (setting) | — |
| Agent machines' disks (R6.13) | Container engine volumes | Disk copies | Setting | — |
| A conversation's regenerated answers | Inside the conversation | Branches | — | With the switch |

Only the third row is a second mechanism for the same thing: content Cortex keeps that a person wants back. The others version something else (see D6).

## Goals / Non-Goals

**Goals:** one store and one API for every version of content Cortex keeps, the Biblioteca's included; no cap; sealed by default; a format version on every new file; callers unchanged; the UI the same or simpler.

**Non-Goals:** migrating `chat/versions/` (no migrations before v1); git checkpoints, machine restore points and answer branches (D6); the registry's counter (follow-up).

## Decisions

### D1. Items: artifacts found by a name of Cortex's own

The kinds kept by `versions` are named by Cortex (`agents/<agent id>`, `memories/all`), not by an artifact id. The store gains **items** (`cortex-store/src/artifacts/items.rs`, layer: storage crate): an artifact whose source file is `source/items/<name>.json`, found through an index at the store's root, `items.json`:

```json
{ "formatVersion": 1, "items": { "agents/3f2a…": "0193…-uuidv7", "memories/all": "0193…" } }
```

The index is written like `opened.json`: atomically, and sealed in a sealed store. It is **derived**: when it is missing or cannot be read, it is rebuilt from the manifests whose source path is under `source/items/` (the oldest wins should two exist), so losing it loses nothing (report 09 §6.3, "O índice é derivado"). An index whose `formatVersion` is newer than the reader's is refused, never rebuilt over.

The value is kept as pretty-printed JSON (`application/json`, format `json`): the plain view of a plain store is readable, and two saves of the same value hash the same, because both are serialized from a `serde_json::Value` (sorted keys).

Alternatives: (a) find the artifact by scanning every manifest, as the project notebook does. Each save of a memory would then decrypt every manifest of the store; rejected for cost. (b) Put the name in `extensions`. The schema says Cortex does not interpret those; rejected.

Types (all internal, so the gallery and the project folder's plain copy do not list them):

| Kind | Type | Subtype |
|---|---|---|
| `agents` | `agent` | — |
| `workflows` | `workflow` | — |
| `tasks` | `workflow` | `scheduled-task` |
| `tools` | `tool` | — |
| `memories` | `memory` | — |
| `notebooks` (an agent's) | `memory` | `agent-notebook` |
| `knowledge` | `knowledge-page` | — |
| `instructions` | `instruction` | — |

### D2. `versions` is a thin layer with the same functions

`keep(previous, next)` saves `previous` (no version when it is already the head) and then `next`, under the index's lock, so the head is always the item as last saved and an item changed outside Cortex still has its old state kept. `list` returns every version but the head, newest first, each with `at` (when it was saved) and its value; a version that cannot be read is skipped, as before. `diff` and the kinds' `restore` (`automation/history.rs`) are unchanged. Callers in `automation/`, `grounding/` and `toolkit/` do not change.

The version id becomes the version's UUIDv7 instead of a time stamp, so `Version` gains `at`; the UI reads dates from it.

### D3. No cap

Decision C3 ("Sem limite, com conteúdo deduplicado") covers every artifact. A memory list saved a thousand times costs a thousand small gzip blobs, and the same list saved twice costs one. The list the History dialog asks for (`chat_versions`) is cut to the newest 100, so the dialog stays light; the store keeps them all and `list` (used by the script tools' checks) reads them all.

### D4. Production is a channel on a version

A workflow's production version is the version whose envelope `channel` is `production` (report 09 §6.7). Marking finds the newest version with the same content hash; a value that is not a version yet (a workflow never saved over) is saved first. Clearing removes the channel from every version. `Production.at` is when that version was saved, and the workflow page says "Runs the version saved {date}". Setting a channel rewrites the manifest without adding a version; the envelope's "versions only grow" rule is about adding versions and holds.

### D5. The Biblioteca's "Versions" dialog

Memories and pages open a dialog titled "Versions". A normal person sees each version's date ("Saved 18 Dec, 10:42") and "Restore". The content and "Show changes" appear only with "Mostrar opções avançadas" (`showAdvanced`). The JSON of a memory list is not something a non-technical person reads. The editors of agents, workflows and tools are already advanced pages: their History keeps its content, "Show changes" and "Load this version", with the date from `at` ("Saved …" instead of "Replaced …").

No new setting: the choice between the simple and the full dialog is the existing advanced switch.

### D6. What stays outside the store

- **Code checkpoints** are commits of a worktree, restored file by file by git. Copying worktrees into blobs would duplicate the repository and lose git's diff and hunk restore.
- **Machine restore points (R6.13, decision C10)** are copies of a container's disk, gigabytes and restored by the container engine.
- **A conversation's regenerated answers** are branches of a conversation, which is not an artifact (report 09 §6.7).
- **`traces.db`** counts versions for the lifecycle's score; it holds no content. Reading the count from the manifest is a follow-up row (R8.9b in the plan).

### D7. Format versions for V1.2 `data-migrations`

V1.2 needs a format version on every file it migrates. In the store:

| File | Field | Value |
|---|---|---|
| `chat/artifact-store/artifacts/<year>/<id>/artifact.json` | `schemaVersion` (and `$schema`) | `1` (`urn:cortex:schema:artifact-envelope:1`) |
| `chat/artifact-store/items.json` | `formatVersion` | `1` (`cortex_store::artifacts::ITEMS_FORMAT_VERSION`) |
| `chat/artifact-store/blobs/…` | none: a blob is named by its hash, and a version tree's blob is versioned by the manifest that points to it | — |

`chat/versions/` is no longer written; V1.2 can treat it as a pre-v1 folder to set aside.

### Layers and platforms

`items.rs` and `versions.rs` are in the storage crate `cortex-store` (below `chat/`). `knowledge_commands.rs` stays a thin command. No new process-wide static (the index is read per call, under a file lock). Paths are joined with the platform's separator through the store's `under` helper; nothing is platform-specific, so Linux, macOS and Windows behave the same.

### Approval and sandboxing

Nothing runs commands or lets a model act in a new way. A model's tools that save memories, pages, notebooks or tools save through the same functions as before. The script tools' check that a restored version was signed by the app is unchanged, and the history is now sealed in every case, so it is harder to forge from outside.

## Risks / Trade-offs

- **[A sealed store needs the key]** With the keychain unreadable, saving an agent or a memory fails as saving a document already does, instead of writing a plain copy. → The same "locked" error the documents show. Acceptable: a plain copy of a sealed history would be the leak B5 forbids.
- **[Manifest size]** An item saved thousands of times has a manifest of thousands of versions (about 250 bytes each), rewritten on each save. → Kilobytes to a few megabytes after years; if it matters, compaction is a store change, not a format change.
- **[Old history not read]** Versions in `chat/versions/` are not shown. → No users before v1 (project rule); the files are left on disk.
