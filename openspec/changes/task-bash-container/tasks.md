# Tasks: task-bash-container

## 1. Command builders in `cortex-machines`

- [x] 1.1 `task_shell.rs`: `TaskShell` spec, `podman_args`, `bwrap_args`, `check_mount_path`, `check_image`, `DEFAULT_IMAGE`, the environment (D3–D7)
- [x] 1.2 `ensure_image` over a `Runner` trait (exists, else pull); tests of both command lines and the image step with a fake runner

## 2. The Shell connector

- [x] 2.1 Share the Podman prefix (`workbench.rs`) and the bubblewrap probe (`sandbox.rs`) as `pub(crate)`
- [x] 2.2 `bash/isolation.rs`: pick the backend, write the 0600 env file, run, remove the container on timeout, one-time notices; `bash.rs` routes code-task calls through it with the worktree as the only shell root; tool description
- [x] 2.3 Tests: a code task's shell roots; real runs under bubblewrap (outside write fails, `$HOME` hidden, inside write works); a real run against the host's rootless Podman, skipped where it cannot be reached

## 3. Settings

- [x] 3.1 `TaskSettings`: `shell_network` (enum) and `shell_image`, validated; schema entries (advanced); generated types
- [x] 3.2 Rows in `permissions.ts`; `node scripts/ui-strings.mjs`; translations in pt ("tu"), es, fr, de, ar; `npm run check:i18n`

## 4. Security review

- [x] 4.1 Review the diff (mount escapes, symlinks, `..`, privileges, capabilities, environment); fix findings; write them in design.md

## 5. Build tools by default

- [x] 5.1 `choose_image`: the named image, else the workbench's when built, else the plain one; tests with a fake runner
- [x] 5.2 One-time notice for the plain image and a hint on exit 127; unit tests and a real Podman run; the setting's text and translations

## 6. Checks

- [x] 6.1 App check on a private Xvfb: in a code task, a command writing to `~/x` fails and one writing in the worktree works; screenshots; remove test containers
- [x] 6.2 System change log in `~/Documentos/_Logs/system-changes/`
- [x] 6.3 The checks of CONTRIBUTING.md "Before you push", `generate-types.sh --check` (LC_ALL=C) and `bash scripts/openspec.sh validate task-bash-container --strict`
