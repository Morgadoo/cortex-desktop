## Why

Roadmap phase **R8** ("Emagrecer"), package **R8.9** `single-version-mechanism`, from report 09 §6.7 and §14 ("Um só mecanismo de versões (apagar os outros dois)"). The scope of versão pessoal 1 (`docs/versao-pessoal-1.md`, blockers 6 and 7, work order step 3) puts it before V1.2 `data-migrations`, because it changes data on disk and the v1 fixes the formats.

Cortex keeps versions of what a person makes in two unrelated ways today:

- **The artifact store** (`chat/artifact-store`, R2.11): documents, sheets, apps, images, diagrams, code, the project notebook, the decision log and the task lists. Content-addressed blobs, an envelope with `schemaVersion`, sealed by default, no cap (decision C3).
- **`cortex-store::versions`** (`chat/versions/<kind>/<id>/<time>.json`): agents, workflows, script tools, the memory list, knowledge pages, instructions, agents' notebooks and scheduled tasks. Whole JSON copies, 30 per item, a separate "production" file, sealed only when the person turns encryption on, and no format version.

Report 09 counted a third, the version counter in `cortex-traces`; since R2.11 it holds no content for stored artifacts, only a count and a hash for skills and tools (see Out of scope).

Two mechanisms mean two limits (30 and none), two ways to restore, and the Biblioteca's memories and pages sealed differently from its documents. The second format has no format version, which V1.2 needs on every file it migrates.

## What Changes

- **One store.** The eight kinds kept by `cortex-store::versions` become artifacts of the store, of the internal types the envelope already has (`agent`, `workflow`, `tool`, `memory`, `knowledge-page`, `instruction`; an agent's notebook is a `memory` with subtype `agent-notebook`, a scheduled task a `workflow` with subtype `scheduled-task`). The gallery does not list internal types, so nothing new appears there.
- **One API.** `cortex-store::versions` keeps its functions (`keep`, `list`, `diff`, `production`, `set_production`) as a thin layer over `ArtifactStore`, so its callers do not change. The store gains "items": artifacts found by a name Cortex gives them (`agents/<id>`) through an index file at the store's root, `items.json`, with a `formatVersion` field. The index is derived: when it is missing or unreadable it is rebuilt from the manifests.
- **No cap.** These versions follow decision C3 like documents: every version is kept, deduplicated by hash. The 30-version cap goes.
- **Sealed by default.** They are sealed like every artifact (decision B5), whether or not encryption at rest is on.
- **Production is a version's `channel`.** A workflow's production version is the version whose envelope `channel` is `production` (report 09 §6.7), not a separate file.
- **The Biblioteca's "Versions".** The Versões dialog of memories and pages shows, for a normal person, each version's date and "Restore". The content and "Show changes" show only with "Mostrar opções avançadas". The editors of agents, workflows and tools keep their history as before. Dates come from the version (`at`), not from a file name.
- `chat/versions/` is no longer read or written. Data in it is left on disk; there are no migrations before v1.
- New and changed strings in five languages (pt with "tu").

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `artifacts/store`: the store keeps the versions of what Cortex keeps for itself (agents, workflows, tools, memories, pages, instructions, notebooks, scheduled tasks), found by name through a versioned index; a version can carry the production channel.

## Out of scope

- **Machine restore points (R6.13)** and **code checkpoints** stay as they are. They are copies of a container's disk and of a git worktree. Their natural store is the container engine's and git's, they are gigabytes rather than kilobytes, and they are restored by those tools (design D6).
- **A conversation's answer versions** (regenerated replies) are branches of a conversation, and a conversation is not an artifact (report 09 §6.7, "Conversas: Fora").
- **The `cortex-traces` registry** keeps its counter and short hash for skills and script tools: they measure use and are not a store of content. Making it read them from the manifest is a follow-up row in the plan.
- Data migrations: none before v1 (project rule). V1.2 `data-migrations` reads the format versions named in the design.
- The document panel's history and Undo, which already use the store, are unchanged.
