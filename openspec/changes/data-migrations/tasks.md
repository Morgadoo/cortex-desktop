# Tasks: data-migrations

## 1. Format versions (D1)

- [x] 1.1 `cortex-store/src/data_folder.rs`: `Format`, `Manifest` (`data-format.json`), `inspect` (empty, before v1, current, older, newer)
- [x] 1.2 `cortex-traces`: `PRAGMA user_version = 1`; a newer database is not used
- [x] 1.3 `docs/data-formats.md`: every saved format, its files, owner and version; `docs/architecture.md` and CONTRIBUTING rule 9 point to it
- [x] 1.4 Tests: version detection per format, an unknown format and an unreadable manifest refused, a missing format added, the trace database's version

## 2. Migrations (D2, D3)

- [x] 2.1 `cortex-store/src/data_folder/migrate.rs`: steps in order, backup to `data-backups/<stamp>/`, restore on failure, keep the last two
- [x] 2.2 Tests: a fake v0 → v1 step with its backup, a failing step restored, a missing step, two backups kept, a newer version refused and the folder unchanged

## 3. A folder from before v1 (D4)

- [x] 3.1 `prepare`: set aside to `<folder>-antes-da-v1-<date>` (release), keep or adopt (debug, `CORTEX_PRE_V1`); the notice file
- [x] 3.2 `src-tauri/src/data_folder.rs`: start before anything reads the folder, migrations after unlocking, the blocking dialogs, three thin commands
- [x] 3.3 `webview/pages/app/shell/data-notice.ts`: the notice with "Open the old folder" and "Continue"; the welcome again
- [x] 3.4 `e2e/user-journeys/run.sh`: test profiles carry a manifest
- [x] 3.5 Tests: moved aside with every file intact in release mode, never deleted, a debug build not moving it, adopt, the notice read and dismissed

## 4. Envelope v1 review (D6)

- [x] 4.1 Review every field; the result in the design and `docs/data-formats.md`

## 5. Strings and checks

- [x] 5.1 Strings in five languages, glossary-clean
- [x] 5.2 App check on a fresh profile made to look pre-v1, on its own display: the notice shows, the old folder intact; screenshots
- [x] 5.3 Plan: V1.2 done
- [ ] 5.4 CONTRIBUTING "Before you push", `check-network.py`, `generate-types.sh --check` (LC_ALL=C), `openspec validate data-migrations --strict`
