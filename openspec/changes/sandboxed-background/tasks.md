# Tasks: sandboxed-background

## 1. Background commands in the task's sandbox (D1–D3)

- [x] 1.1 `bash/background.rs`: a task's background command under bubblewrap (worktree writable, no home, no network, task environment and ports)
- [x] 1.2 `Terminals::start_process`: start a prepared process like any background command
- [x] 1.3 `engine/runner/background.rs`: the start gate moved from `runner.rs`; in a task, the sandbox unless the setting says this computer or bubblewrap is missing; grants as the task's `run` (D2)
- [x] 1.4 `TaskSettings::background` and the advanced setting "Background commands in code tasks" (schema, Settings row)
- [x] 1.5 Tests: a background command in a task cannot write outside its worktree and can inside; without a sandbox (or on this computer) it asks as before

## 2. A code task's `run` with the Shell off (D4)

- [x] 2.1 `Connector::on_in`; the registry's scoped manifest and dispatch honour it; the Shell is on in a task's scope where a sandbox runs
- [x] 2.2 With the Shell off, a task's `run` is `isolated_only`
- [x] 2.3 Tests: with the Shell off, a task is offered `run` and runs it sandboxed; a chat outside a task is not offered it

## 3. Grants (D5, D6) and the badge (D7)

- [x] 3.1 "Always allow" on a sandboxed background command keeps a grant in the task's chat; `Why::once_only` and no button on a card that asks every time
- [x] 3.2 `grantLabel` and Settings → Privacy shows plain names
- [x] 3.3 The failed badge says "Failed"; the Terminal panel's status says "Running", "Was stopped" or "Exit code N" in the user's language
- [x] 3.4 Translations in pt, es, fr, de, ar; glossary clean
- [x] 3.5 Tests: "Always allow" persists in the task's scope only; the grant labels

## 4. App check, plan and checks

- [x] 4.1 In the app: a code task's dev server in the background cannot write outside the worktree and works inside; screenshots
- [x] 4.2 Plan: R3.18 done; follow-up for the dev server's port
- [x] 4.3 CONTRIBUTING "Before you push", `scripts/check-network.py`, `LC_ALL=C generate-types.sh --check`, `openspec validate sandboxed-background --strict`
