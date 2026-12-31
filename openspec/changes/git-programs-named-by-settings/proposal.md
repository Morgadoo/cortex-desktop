## Why

R13 follow-up. The app's own Git starts no program that only a repository's settings name. Some details of that rule are not right yet. An address in a repository can name any program `git-remote-<x>`. A repository's proxy for `git://`, or its program for the other side of a remote on this computer, can be used when the person names one too. A repository's plain `ssh` or `gpg` comes before the person's choice. Reading the settings has no limit, so a pipe or a disk that does not answer holds an action for ever. For a submodule's Git folder the settings of another repository are read.

## What Changes

- The person's own programs come before a repository's, also before one that Git could start anyway. A push takes the person's own filter for Git LFS as set up.
- An address reaches only `https`, `http`, `ssh`, `git` and a folder on this computer, unless the person's own settings allow another transport.
- Where Git would take a repository's proxy or its program for the other side, that transport is refused. A `git://` address is therefore refused where the person has a proxy for some hosts only and the repository names one.
- Reading the settings takes ten seconds at most, for every Git command of the app. After that Git is not started and the action says why. On Linux, `timeout` ends what reads them within that time also when the app ends first.
- For the Git folder of a submodule, the settings read are those of that repository.

## Capabilities

### Modified Capabilities

- `code/task-shell`: which programs the app's own Git may start.

## Impact

`cortex-machines::task_shell` (`programs.rs`, `linked.rs`), and one place each in `folder_git/inside.rs` and `lfs.rs` of `chat/toolkit/code`. No new dependency, setting or interface text, and no program needed besides Git: without `timeout` only the app ends the reading.

Out of scope: settings that change between the reading and the end of Git, which the change `repositories-inside-a-folder` covers; how long Git itself may take after the settings were read; Git in the person's own terminal; and a reading that goes on when the app ends first on macOS and Windows, as the first version is for Linux only.
