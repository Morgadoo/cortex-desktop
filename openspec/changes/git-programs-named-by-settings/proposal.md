## Why

R13 follow-up. The app's own Git starts no program that only a repository's settings name. Four details of that rule are not right yet: a repository's proxy can be used, or the person's own switched off, when both name one; a repository's plain `ssh` or `gpg` comes before the person's choice; reading the settings has no limit, so a pipe or a disk that does not answer holds an action for ever; and for a submodule's Git folder the settings of another repository are read.

## What Changes

- The person's own programs come before a repository's, also before one that Git could start anyway.
- A proxy for `git://` comes only from the person, and theirs goes on working in a repository that names one.
- Reading the settings takes ten seconds at most, for every Git command of the app. After that Git is not started and the action says why. What read them is ended, also when the app is gone by then.
- For the Git folder of a submodule, the settings read are those of that repository.

## Capabilities

### Modified Capabilities

- `code/task-shell`: which programs the app's own Git may start.

## Impact

`cortex-machines::task_shell` (`programs.rs`, `linked.rs`) and one call in `chat/toolkit/code/folder_git/inside.rs`. No new dependency, setting or interface text.

Out of scope: settings that change between the reading and the end of Git, which the change `repositories-inside-a-folder` covers; how long Git itself may take after the settings were read; and Git in the person's own terminal.
