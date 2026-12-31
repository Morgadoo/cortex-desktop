## Context

Git has no switch for "start no program that the repository names". The app lists the settings with where each comes from, and tells each run, after the repository's settings, what each one that names a program is instead. All of this is in `cortex-machines`, layer L1, and changes nothing in how commands are approved or isolated.

## Decisions

- **The person's value first.** A repository's `ssh -i key` or `gpg` counts only where the person has no program of their own. `gpg.program` and `gpg.openpgp.program` are two names of one setting for Git, which takes the last of either, so the person's under one name also comes before a repository's under the other. For passwords, `SSH_ASKPASS` of the person's environment counts where only the repository has a setting.
- **Git LFS.** What the app's Git was told is what counts: an empty filter means that only the repository names one. A push asks for that and does not look at where the value comes from.
- **A fixed list of transports.** `protocol.allow` is `never` and the five usual ones are said by name. The person's own `protocol` settings and `GIT_ALLOW_PROTOCOL` stay as they are, so another helper works after `git config --global protocol.<name>.allow always`. A repository can refuse a usual transport but not allow another.
- **Where Git takes the first value, refuse.** For `core.gitProxy`, `remote.<name>.uploadpack` and `remote.<name>.receivepack` nothing can be said after the repository's. If the repository's could be the one that Git takes, `git://` is refused, or that one remote: it is told a transport that does not exist. This holds on this computer and over `ssh`, where the program would run on the other side with the person's key. `uploadpack` counts for every command, as any can fetch a missing object, and `receivepack` only for a push. Git's own names for them are no reason to refuse. A person who needs another place sets it in their own settings, which come first. If the person has no proxy, `GIT_PROXY_COMMAND` is empty, which connects without one. Giving Git a file in place of the person's global settings kept their proxy too, but any caller could replace it and what other programs wrote there was lost.
- **Conditions.** `includeIf` goes by the branch, the Git folder and the folder of the files. A commit and Git LFS get an empty folder in place of the files, so that is said before the settings are read. A new worktree is made without files, and Git in it, which reads its own settings, writes them. What decides about the files of Git LFS (whether it is set up, their server, rewritten addresses) is asked with the same folders as the sending, and compared with where the push goes, which works in the checkout. The name and email of a commit are those that count in the checkout, so a person's condition on their own folder goes on working. In the isolated view the Git folder is at another place, so Git there gets none of the repository's own files of settings, only how the repository is stored and the settings that the app read.
- **Ten seconds.** On Linux the reading runs under `timeout`, so nothing is left after ten seconds when the app ends first. The app itself waits one second more and then ends it, which is what counts without `timeout`. The system can also end a process with the app, but asking for that copies the app's memory tables at each start of Git: 12 to 22 ms more with 500 MB in use. The question whether a repository has a commit yet uses the settings that were read already. When they take too long, Git is started for a folder that cannot exist, reads nothing and fails with the reason.
- **The same repository.** A Git folder of a submodule has its own way to make the command, in place of adding `--git-dir` to one that was told from another repository.

## Risks

- Signing (`commit.gpgSign`, `user.signingKey`) and the other settings of a commit are those for the empty folder: a person's condition on the folder of the files (`worktree`) does not count there, one on the Git folder (`gitdir`) does.
- In the isolated view a repository's own settings count only when they are among those that the app passes on. Others, such as `core.splitIndex`, have no effect there.
- The person's own list of ignored files (`core.excludesFile`) is read with the Git folder only, to know which private files stay out of a task. One that they name under a condition on the folder of the files (`worktree`) is not seen there, one under `gitdir` is. That is not new.
- A remote is refused for the repository's program also where its address is `https`, where Git would not use it.
- The proxy and the list of transports are looked up in the app's environment. A caller that gives one command others, or `-c` after the app's settings, comes before them. The one that does fetches from a folder of the app's own.
- For where Git LFS sends its files, only the person's global and system settings count, not one that came with the app's environment.
- The settings can change after they were read. That is not new.
- A person who uses another helper has to allow it once. `ftp` addresses are refused too.
- A person's proxy for some hosts does not work in a repository that names one itself.
- A variable for the proxy counts when the app has it, not when a caller gives it to one command. No caller does.
- An action that runs Git several times has that time for each of them.
- Without `timeout`, or on macOS and Windows, a reading that never ends goes on when the app ends first.
- Git itself has no limit in this change, only the reading before it.
