# Tasks: project-files-artifacts

## 1. Backend: which artifacts belong to a project

- [x] 1.1 `origin_of` writes the chat's project into `origin.projectId`; `gallery.rs → project_of` (envelope, origin, chat now) fills `GalleryItem.projectId` (design D1); the window filters with R4.8's `artifactProject` (D2). Tests in `gallery.rs`. Verify: `cargo test -p cortex --lib gallery`

## 2. Backend: the project's sources

- [x] 2.1 `cortex-store::store`: `ProjectSource`, `ProjectSourceKind`, `Project.sources` (design D5); round-trip test. Verify: `cargo test -p cortex-store sources`
- [x] 2.2 `chat_save_project` checks the sources (scheme, absolute folder, known library, lengths, count, duplicates) and keeps them; `chat_pick_source_folder`. Tests. Verify: `cargo test -p cortex --lib project_sources`

## 3. Backend: the plain-text copy

- [x] 3.1 `cortex-store::artifacts → export_bytes` (an export's kept copy, hash checked), tested
- [x] 3.2 `toolkit/project_folder.rs`: the per-computer setting, `choose` (refusals), `stop`, `copy_artifact` (layout, confinement through `code::write_confined`, split out of `write_inside`), `copy_project`; delete of a project forgets its entry (design D3)
- [x] 3.3 Call `copy_artifact` after every store write in the toolkit (canvas create/save, restore, image, a person's import or template, document and deck exports); `GalleryItem.copied`
- [x] 3.4 Commands `chat_project_folder`, `chat_choose_project_folder`, `chat_stop_project_folder`; regenerate `handlers.rs`, `commands.ts`, `ipc.ts`
- [x] 3.5 Tests `project_folder/tests.rs` (design D7): readable files, an edit updates, an export lands, a new title keeps the folder, `..`/link/`.git` refused, the data folder and a `.git` folder refused when chosen, off stops writing, files stay after off and after delete, only the project's artifacts. Verify: `cargo test -p cortex --lib project_folder`

## 4. The Files tab

- [x] 4.1 `canvas/gallery.ts`: `GalleryPage(changed, project, { embedded, onCount })` (design D2); `gallery-model.ts`: the delete question with a copy; tests
- [x] 4.2 `core/project-sources.ts` (pure: `parseLink`, a source's label and icon) with tests
- [x] 4.3 `pages/project-files.ts`: Artifacts (embedded gallery and the copy row, design D4), Reference files (moved from `project-panels.ts`), Sources (design D5); `project-home.ts` registers it and its count; a source test that `PANELS.files` comes from it
- [x] 4.4 Styles in `webview/styles/app/pages/project-page.css`, tokens only. Verify: `npm run check:tokens`

## 5. Translations

- [x] 5.1 Run `node scripts/ui-strings.mjs`; add the new strings to `src-tauri/i18n/{pt,es,fr,de,ar}.json` (European Portuguese with "tu"); counts through `plural()`. Verify: `npm run check:i18n`

## 6. Verification in the app

- [x] 6.1 On :99 with a fresh test profile and the mock keyring: a project with two artifacts (claude-haiku-5-5), the copy turned on to a scratch folder, `cat` the files, edit one and see the file change, turn off; sources added and removed; screenshots; artifacts deleted through the gallery; the instance stopped by pid
  - Done 2026-12-16: "Lista de compras" (Markdown) and "Fluxo de encomenda" (Mermaid) made by claude-haiku-5-5 in a "Loja nova" chat; both shown in Files with miniatures (count 2); the copy to a scratch folder wrote `source/document.md`, `source/diagram.mmd` and `artifact.json` readable with `cat`; an edit ("Café") reached the file; after Turn off a further edit ("Chá") did not; a delete left its folder; a link source added, saved and removed. After the rebase on R4.3 and R4.8, a template made in the Library scoped to the project showed in the Files tab (count 1). 3 artifacts made, 3 deleted through the gallery.

## 7. Checks

- [x] 7.1 Run CONTRIBUTING.md "Before you push" and `bash scripts/openspec.sh validate project-files-artifacts --strict`; all pass
  - Done 2026-12-16 after the rebase on 0e517cfe: typecheck, lint, build:webview, check:i18n, npm test (319 pass), cargo fmt --check, clippy -D warnings, cargo test --workspace (1240 pass), check-layers, check-statics, generate-commands --check, generate-types, measure-plan --check (no MISS: largest permission 48, public functions in chat 399), openspec validate --strict; the `projects` user journey passes its 13 steps.
