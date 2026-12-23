## Why

R3, code tasks (report 08 §5.2, restore points; §5.3, review and commit). The app runs Git over folders that commands are changing at the same time: it makes a restore point while a background command writes, or shows the changes while tests run. What Git reads and writes there should be described by one short sentence: the files of that repository, and nothing else of the computer.

## What Changes

- On Linux, the Git commands of the app that open files of a folder (state, differences, new files, staging, writing files back, the fast-forward of a merge) run under bubblewrap in a view of their own: the repository's files, the system's programs, and the repository's Git folder for Git alone. There is no network and nothing of the app's environment.
- What opens no file of the folder (history, branches, fetch, push) stays the person's own Git, with their keys and credentials. A commit is one of these: it takes what was staged, signed with the person's keys, and looks at no file. So is sending the Git LFS files of a push, which takes the content from the Git folder and the project's `.lfsconfig` as it is staged or committed.
- Restore points, going back, reverting, the Changes panel, the commit button, merging on this computer and removing a worktree work as before in every layout: a main checkout, a linked worktree, submodules, sparse checkouts, and repositories that borrow objects from others.
- A filter of the person's own settings runs in the same view. One that needs more than the repository's files (a key in the home folder, the network) fails before anything is stored or written, and the message has the one command with which the person lets Git use the whole computer for that repository: a setting of their own Git, `cortex.unconfined`, which a repository cannot set for itself.
- What a new task gets from the checkout (its dependencies, and the files `.worktreeinclude` and `cortex.json` name) is copied from the folder that was looked at, each part held open meanwhile.
- Where bubblewrap does not work, Git runs as it does now, and a folder whose commands run in a container says so once.
- When a turn gets no restore point, the chat says so, why, and what to do.

## Capabilities

### New Capabilities

- `code/folder-git`: what the app's own Git sees of a folder and of the computer.

### Modified Capabilities

- `code/checkpoints`: the chat says when a turn has no restore point.

## Impact

The new `chat/toolkit/code/folder_git.rs`, the modules of `chat/toolkit/code/` that call Git, `chat/toolkit/sandbox/mounts.rs` (a view without `/proc`), and `cortex-machines::task_shell`, which lets a caller give settings it has listed; for the copies, `environment/seed.rs` and `environment/include.rs`. No new dependency and no new option in the interface. A restore point takes some milliseconds more; `design.md` has the numbers.

Out of scope: the Git that commands and the agent run themselves, which has its own isolation; macOS and Windows, which have no bubblewrap and keep running Git as now; showing less than the whole repository when the chat's folder is one of its subfolders.
