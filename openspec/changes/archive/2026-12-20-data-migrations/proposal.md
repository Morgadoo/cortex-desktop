## Why

Package **V1.2** `data-migrations` of the plan's [Versão pessoal 1](../../../docs/plano-de-implementacao.md#versão-pessoal-1) section (phase between R8 and the first public release), from `docs/versao-pessoal-1.md` blockers 6 and 7 and work-order step 4, decision F2 in `docs/reports/DECISOES.md`, and risks 3 and 4 of the plan.

Versão pessoal 1 is the first version whose data is carried into later versions. Today only chats (`schema`), artifacts (`schemaVersion`), the store's `items.json` (`formatVersion`), page reads (`v`) and the Decisor's log carry a format version. Nothing at start reads them before the rest of the app does, there is no way to run a migration step, and a data folder left by the beta `v0.6.0-beta.3` (a test build, F2) would be opened by v1 as if it were its own.

## What Changes

- **A format version for every saved file and database.** A plain manifest at the root of the data folder, `data-format.json`, records the version of each format (settings, connections, chats, Biblioteca, automation, tools, models, integrations, activity, artifact store, machines, encryption) and is the v1 marker. Files that carry their own version keep it, and the trace database gains SQLite's `user_version`. The inventory is written in `docs/data-formats.md`.
- **One migration framework** in `cortex-store`, run at start before anything else reads the folder: read each format's version, apply the migration steps in order, refuse a newer version with a clear message and never write to it. Before a step runs, the files it touches are copied to a dated backup folder (the last two are kept); if a step fails, the backup is put back and the person is told. No real migration exists yet; the tests run a fake v0 → v1 step.
- **A data folder from before v1** (one without the manifest, such as the beta's) is moved aside to `<folder>-antes-da-v1-<date>`, never deleted; the app starts clean and shows one notice in plain words with a button that opens the old folder. Debug builds never move it: they log what a release build would do and how to choose (`CORTEX_PRE_V1=move` or `adopt`).
- **The artifact envelope v1 reviewed** one last time before it freezes (blocker 7); the result is in the design.
- New strings in five languages.

## Capabilities

### New Capabilities

- `settings/data-folder`: the data folder's format versions, migrations with backup and restore, refusing newer data, and setting aside a folder from before v1.

### Modified Capabilities

None.

## Out of scope

- **Real migrations.** None is needed: v1 is the first migrated version. The first real step comes with the first format change after v1.
- **Migrating the beta's data.** F2: the beta is a test build; its folder is kept aside, not converted.
- **The local data folder** (models, worktrees, the window's own storage and logs) is not moved: it holds downloads and caches, not formats Cortex writes for the person, and moving gigabytes of models would cost a download.
- **The keychain** is not touched: secrets are not files, and the old folder stays readable with the same key.
- **Downgrades.** An older version refuses newer data; it does not convert it back.
- **The release channel** (`updater`): nothing is published before v1 (F2).
