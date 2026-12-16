# Tasks: task-artifacts

## 1. Origin (`docs/schemas`, `cortex-artifacts`, `toolkit/canvas.rs`)

- [x] 1.1 Schema: `origin.repoId` (`localId`) with its description; `Origin.repo_id` in `cortex-artifacts` (design D1)
- [x] 1.2 `canvas::origin_of` used by `write_code` and `create_image`: `chatId`, plus `codeTaskId` and `repoId` for a task's chat (design D2)

## 2. Backend (`toolkit/gallery.rs`, `toolkit/canvas.rs`, new `toolkit/code/deliverables.rs`, commands)

- [x] 2.1 `GalleryItem.task: Option<TaskOrigin>`, filled from the repositories and tasks once per listing (design D3)
- [x] 2.2 `canvas::repo_file` (the exportable file) and its use in `chat_export_canvas`; the proposed path (design D5)
- [x] 2.3 `deliverables.rs`: `deliverables`, `safe_relative`, `copy_to_worktree` with `CopyOutcome` and `Refusal` (design D6)
- [x] 2.4 Commands `chat_task_deliverables`, `chat_deliverable_path`, `chat_copy_artifact_to_repo`; handlers, permissions, generated types and command list (design D8)

## 3. Webview (`canvas/gallery-model.ts`, `canvas/gallery.ts`, `chat/changes.ts`, new `chat/deliverables.ts`)

- [x] 3.1 `sourceLabel` for a task's artifact; `originChoices`; `filterGallery` by origin (design D3)
- [x] 3.2 The gallery's Origin filter and the card's "Copy to repository" (design D3, D7)
- [x] 3.3 "Deliverables (N)" in the Alterações panel, the copy dialog (path, replace confirmation, refusals), and opening the panel on the copied file (design D4, D7)
- [x] 3.4 CSS on tokens, in `order.txt` if a new file

## 4. Tests

- [x] 4.1 Rust: an artifact created in a task's chat records `codeTaskId` and `repoId` and validates; one in a plain chat does not
- [x] 4.2 Rust: the gallery item carries the task, its title and repository, and "a deleted task" when the task is gone; deliverables keep only the task's artifacts
- [x] 4.3 Rust: the copy writes inside the worktree only: `..`, absolute paths, a symlinked folder, a symlinked file and `.git` (any case) are each refused and write nothing; an existing file returns `Exists` until replacing is asked; an archived task is refused
- [x] 4.4 Rust: the copied file shows as an untracked change in the task's `changes`, and the main checkout is unchanged
- [x] 4.5 TypeScript: `sourceLabel` for task artifacts, `originChoices`, and `filterGallery` by task and by repository

## 5. Strings and documents

- [x] 5.1 Run `node scripts/ui-strings.mjs`; translate the new strings into pt (European, "tu"), es, fr, de, ar; `npm run check:i18n` passes
- [x] 5.2 Mark R3.11 in `docs/plano-de-implementacao.md` when done

## 6. Verification in the app

- [x] 6.1 On :99 with a fresh test HOME and a throwaway repository: in a task chat ask claude-haiku-5-5 for a Mermaid diagram; see it in the gallery with "Task X · repo" and the Origin filter; copy it into the repository; see it in Alterações; delete the artifacts made through the gallery; screenshots (done on Linux in Portuguese, with an in-memory Secret Service on a private session bus because the artifact store needs a keychain: the card read "Tarefa Login refactor · shop-api", the Origin filter listed shop-api and the task, `../outside.mmd` and `.git/hooks/pre-commit` were refused, `docs/login-architecture.mmd` was copied and the gallery opened Alterações on it as untracked, a second copy asked before replacing, the main checkout stayed clean. The screenshots showed the Deliverables button crowding the panel title, a narrow deliverables menu and the Origin filter left on an empty gallery: all fixed)

## 7. Checks

- [x] 7.1 Run the checks in CONTRIBUTING.md "Before you push" and `bash scripts/openspec.sh validate task-artifacts --strict`; all pass
