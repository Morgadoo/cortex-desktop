## Why

Follow-up of `git-programs-named-by-settings`. Before a push the app names the address that Git reads `origin` from, and Git can push to another one, or to several. In the isolated view, Git is told every way a repository says it is stored, also ones that lead to another folder, and it is asked to check signatures without the person's own program for it.

## What Changes

- The question before a push names every address that Git pushes to, without user names and passwords: for the first push of a task, for each later one, for the pull request of a chat without a task, and for the remote branch that a clean-up deletes.
- The addresses are read again right before sending. When they are not the ones the person agreed to, nothing is sent and the question comes again with those of now.
- When the Git LFS files of the push go to another address than Git LFS makes of a push address, the question names it on a line of its own.
- A push by a command of the assistant is not part of this: it asks for approval with the text of the command.
- A group of remotes named `origin` is refused, as Git takes it before the remote and does not say so.
- In the isolated view, a repository's `extensions` count only when Cortex knows them and they stay in its Git folder. Others are refused with a sentence that names the setting.
- A repository cannot take back the person's wish to check signatures. A merge that is to check them is refused in the isolated view, with the way to let that repository use the person's own program.
- The app asks bubblewrap once whether it takes the settings file that Git gets, and uses the plain Git where it does not.

## Capabilities

### Modified Capabilities

- `code/tasks`: what the question before a push names, and when it comes again.
- `code/folder-git`: which settings of a repository are refused in the view.

## Impact

`chat/toolkit/code` (`task_pr.rs`, `pull_requests.rs`, `integration.rs`, `folder_git/inside.rs`), `chat/toolkit/sandbox`, four commands that take the addresses, and the dialogs in `task-pr.ts` and `changes.ts`. No new dependency, command or setting.

Which servers Git LFS files may go to without a yes stays as `git-programs-named-by-settings` says. Here the question also names their address, and a rewriting that cannot be told is refused.
