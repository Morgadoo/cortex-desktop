## Context

Every Git command of the app starts in `cortex_machines::task_shell` (`worktree_git`, `host_git_at`), which also says which programs Git may start: its own and those of the person's settings. `chat/toolkit/code/worktrees.rs` runs most of them. Git opens the files of a folder by name, many times in one run, and a command of a task or of a chat can change the folder meanwhile.

## Decisions

- **The command decides, in one place.** `folder_git.rs` (layer 1, `toolkit/`) looks at the Git command: `add`, `status`, `checkout-index`, `check-ignore`, `merge`, a `diff` that compares files, and `ls-files --others` run in the view; the rest are the plain Git. Callers ask for "Git in this folder" and need not know.
- **The view is the repository's folder.** The files are read-only except for the two commands that write them. The Git folder is taken out of them and put under a name made for the run, in a folder that cannot be listed. In it, only what the command writes is writable, and never the settings and hooks. The system's part is the same list as a run's (`sandbox/mounts.rs`), without `/proc`.
- **The settings go in by name.** The person's settings file is not shown. Those that say how files are read, written and compared are passed in the environment; those that can hold an address or a password are not. What the plain Git is told about programs comes last, so the same programs start in both.
- **A commit needs no view.** Git would only compare the files with what is staged. It is given an empty folder in their place, so it opens none, and it can sign with the person's keys and agent.
- **A filter does its part or the command fails.** Git stores a file as it is when a filter that is not `required` fails. In the view every filter of the person whose program is installed is required, and files are first written to scratch space when a filter could fail, so no file changes by half.
- **One way out, and it is the person's.** `cortex.unconfined` counts only from the person's own or the computer's settings, for one repository by its path. The alternatives were an option in the interface, which very few people need, and falling back by itself, which would leave the choice to the repository.
- **What cannot be in the view is refused by name.** A repository whose files or parts of the Git folder are elsewhere gets an error with the same way out.
- **Submodules** have Git folders of their own, which are not shown. The one thing Git asks of them, the commit they are at, is given in an empty stand-in. `git add` would look into them, so they are left out of it and that commit is stored by itself (`staging.rs`).
- **A worktree is removed by the app**, with each folder held open, after the checks that `git worktree remove` makes.

`git worktree add`, `read-tree -u` in a new worktree and copying ignored files into it stay the plain Git: the folder is new and no command runs there yet.

## Approval and sandbox

No approval changes, and no model starts these commands. The view has no network, no capability, no other namespace inside, and ends with the app.

## Cost

A command in the view takes about 10 ms more: starting the view is most of it, and finding the repository and its settings the rest. Git alone gets a shorter list of the system's parts than a filter does, since looking for those of `/opt` took several ms by itself. Commands that open no file are not affected.

Measured in turns on a laptop that was building other things at the same time, with an optimised build, as medians in ms:

| Files | Restore point, plain | In the view | Going back, plain | In the view | Changes panel, plain | In the view |
| --- | --- | --- | --- | --- | --- | --- |
| 20 | 15 | 35 | 15 | 25 | 24 | 76 |
| 2 000 | 45 | 64 | 17 | 25 | 64 | 111 |
| 20 000 | 241 | 254 | 36 | 49 | 403 | 455 |

A turn makes one restore point, so it starts about 20 ms later.

New files in the Changes panel are compared 50 to a run instead of one, so a folder with many new files shows its changes sooner than before: with 200 of them, in 545 ms instead of 1127.

## Risks

- A setting that changes how Git reads files and is not on the list has no effect in the view. The tests compare the results of both for each layout; the list is one constant.
- A filter that relies on failing quietly now stops the command, with the way out in the message.
- The view is of the whole repository. In a chat whose folder is a subfolder, Git still sees the files next to it, as it must to show the state.
