## Context

Git has no switch for "start no program that the repository names". The app lists the settings with where each comes from, and tells each run, after the repository's settings, what each one that names a program is instead. All of this is in `cortex-machines`, layer L1, and changes nothing in how commands are approved or isolated.

## Decisions

- **The person's value first.** A repository's `ssh -i key` or `gpg` counts only where the person has no program of their own. `gpg.program` and `gpg.openpgp.program` are two names of one setting for Git, which takes the last of either, so the person's under one name also comes before a repository's under the other. For passwords, `SSH_ASKPASS` of the person's environment counts where only the repository has a setting.
- **Git LFS.** What the app's Git was told is what counts: an empty filter means that only the repository names one. A push asks for that and does not look at where the value comes from.
- **A fixed list of transports.** `protocol.allow` is `never` and the five usual ones are said by name. The person's own `protocol` settings and `GIT_ALLOW_PROTOCOL` stay as they are, so another helper works after `git config --global protocol.<name>.allow always`. A repository can refuse a usual transport but not allow another.
- **Where Git takes the first value, refuse.** For `core.gitProxy`, `remote.<name>.uploadpack` and `remote.<name>.receivepack` nothing can be said after the repository's. If the repository's could be the one that Git takes, `git://` or a remote on this computer is refused. If the person has no proxy, `GIT_PROXY_COMMAND` is empty, which connects without one. Giving Git a file in place of the person's global settings kept their proxy too, but any caller could replace it and what other programs wrote there was lost.
- **Ten seconds.** The app ends the reading. On Linux it runs under `timeout`, so nothing is left after ten seconds when the app ends first. Without `timeout` it runs as it is. The system can also end a process with the app, but asking for that copies the app's memory tables at each start of Git: 12 to 22 ms more with 500 MB in use. The question whether a repository has a commit yet uses the settings that were read already. When they take too long, Git is started for a folder that cannot exist, reads nothing and fails with the reason.
- **The same repository.** A Git folder of a submodule has its own way to make the command, in place of adding `--git-dir` to one that was told from another repository.

## Risks

- The settings can change after they were read. That is not new.
- A person who uses another helper has to allow it once. `ftp` addresses are refused too.
- A person's proxy for some hosts does not work in a repository that names one itself.
- A variable for the proxy counts when the app has it, not when a caller gives it to one command. No caller does.
- An action that runs Git several times has ten seconds for each of them.
- Without `timeout`, or on macOS and Windows, a reading that never ends goes on when the app ends first.
- Git itself has no limit in this change, only the reading before it.
