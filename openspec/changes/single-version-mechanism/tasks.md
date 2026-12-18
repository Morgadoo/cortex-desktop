# Tasks: single-version-mechanism

## 1. Items in the artifact store (D1, D4, D7)

- [x] 1.1 `cortex-store/src/artifacts/items.rs`: `Item`, the `items.json` index with `formatVersion`, rebuilt from the manifests when missing or unreadable, refused when newer; `keep_item`, `item`, `item_value`, `mark_item` and `set_channel`
- [x] 1.2 Tests: create and find, unchanged save adds nothing, index rebuilt, newer index refused, channel moves between versions, items sealed and not in the gallery's types

## 2. `versions` over the store (D2, D3, D4)

- [x] 2.1 `cortex-store/src/versions.rs`: kinds mapped to types and subtypes; `keep`, `list` (with `at`), `diff`, `production`, `set_production` over items; no cap; nothing under `chat/versions/`
- [x] 2.2 Tests: create, list and restore across the old users (agents, workflows, tools, memories, knowledge, instructions, notebooks, tasks), forty versions kept, production as a channel
- [x] 2.3 Tests that removed `chat/versions/` to lose the history remove the items' store instead
- [x] 2.4 `chat_versions` returns the newest 100

## 3. Interface (D5)

- [x] 3.1 `canvas/versions.ts`: dates from `at`; the Biblioteca's dialog shows date and Restore, with content and "Show changes" behind advanced options; "Saved {0}"
- [x] 3.2 `workflows.ts`: "Runs the version saved {0}"
- [x] 3.3 Strings in five languages; glossary check green

## 4. Documentation

- [x] 4.1 `docs/architecture.md`, `docs/feature-parity.md`: the store keeps these versions
- [x] 4.2 Plan: R8.9 done, follow-up row R8.9b for the registry's counter

## 5. Checks

- [ ] 5.1 App check on a fresh profile: edit a document twice, restore the first version; Biblioteca versions; screenshots
- [ ] 5.2 CONTRIBUTING "Before you push", `check-network.py`, `generate-types.sh --check` (LC_ALL=C), `openspec validate single-version-mechanism --strict`
