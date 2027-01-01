## Why

R13 follow-up. The app's own Git starts no program that only a repository's settings name. Some details of that rule are not right yet. An address in a repository can name any program `git-remote-<x>`. A repository's proxy for `git://`, or its program for the other side of a remote on this computer, can be used when the person names one too. A repository's plain `ssh` or `gpg` comes before the person's choice. Reading the settings has no limit, so a pipe or a disk that does not answer holds an action for ever. For a submodule's Git folder the settings of another repository are read.

## What Changes

- The person's own programs come before a repository's, also before one that Git could start anyway. A push takes the person's own filter for Git LFS as set up.
- An address reaches only `https`, `http`, `ssh`, `git` and a folder on this computer, unless the person's own settings allow another transport.
- Where Git would take a repository's program for the other side of a remote, that remote is refused, on this computer and over `ssh`. Where it would take a repository's proxy, `git://` is refused, which happens where the person has a proxy for some hosts only and the repository names one.
- Of the settings that reach the network or a secret (`http`, `credential`, `lfs`, the proxy of a remote), a repository's own count only when they are on a short list of harmless ones. Every other, also one the app does not know, is taken back to the person's or to none, or the connection is refused with a sentence that names the setting.
- Git LFS files go only to the host and port of the push and never by a less protected way, unless the person allows that address, and a project's `.lfsconfig` cannot say that a `git://` address is reached by plain `http`.
- A push of Git LFS files stops when Git cannot answer a question about where they go.
- What a repository's settings bring under a condition (`includeIf`) is read for the branch and the folders that Git then works with.
- Reading the settings has a limit for every Git command of the app: ten seconds with `timeout`, eleven without. After that the command is not run and the action says why. On Linux, `timeout` ends what reads them within that time also when the app ends first.
- For the Git folder of a submodule, the settings read are those of that repository.

## Capabilities

### Modified Capabilities

- `code/task-shell`: which programs the app's own Git may start.

## Impact

`cortex-machines::task_shell` (`programs.rs`, `linked.rs`), and in `chat/toolkit/code` how a commit, Git LFS, the isolated view and a new worktree start Git. No new dependency or setting, one new sentence for the person, and no program needed besides Git: without `timeout` only the app ends the reading.

Out of scope: settings that change between the reading and the end of Git, which the change `repositories-inside-a-folder` covers; how long Git itself may take after the settings were read; Git in the person's own terminal; and a reading that goes on when the app ends first on macOS and Windows, as the first version is for Linux only.
