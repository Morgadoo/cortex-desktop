## Why

Roadmap phase **R3** (Código), package R3.21 `app-dogfood-fixes-1`, from the first time Cortex was developed through the app itself (19/12): a separate profile, the repository added in Código, three real tasks run by GPT-6.3 Astra in "Automático", each in its own worktree, reviewed and committed in the Changes panel. The three tasks wrote these fixes; the notes are in `.git/claude-tools/dogfood-app-findings.md`.

Using it showed: the New task dialog said "An external agent works in the task…" with Cortex chosen; creating a task in a large repository took about ten seconds with the dialog already closed and nothing on screen; after "Commit all" the panel just emptied, with no sign of what was committed or what to do next; the commit message box was so narrow its placeholder was cut. The implementation plan also had the V1.1 and V1.2 rows twice.

## What Changes

- **The Run by hint follows the choice.** With Cortex: "Cortex works in the task in its own sandbox, with your approval mode."; with an external agent, the existing text. It changes as the choice changes, in New task and in Who runs this task?.
- **Creating a task shows progress.** The dialog stays open, its button reads "Preparing task…" with the activity loader and is disabled, until the task exists; Escape and the backdrop do not close it meanwhile. An error closes it as before.
- **A commit leaves a receipt.** The Changes panel shows "Committed <hash>: <message>" and, when the task has no pull request yet, a "View branch" button.
- **The commit message box fills its column**, with the button below.
- **Plan housekeeping:** the duplicate V1.1 and V1.2 rows are removed.

## Capabilities

### Modified Capabilities

- `code/tasks`: creating a task shows progress; a commit leaves a receipt; the Run by hint matches the runner.

## Impact

`webview/pages/app/chat/{task-agent,code-tasks,changes,code-status}.ts`, `webview/pages/app/ui/overlay.ts` (a modal that can refuse to close while busy), one stylesheet, 2 strings in the 5 languages, web tests and the Code journey's checks.
