## Context

Git has no switch for "start no program that the repository names". The app lists the settings with where each comes from, and tells each run, after the repository's settings, what each one that names a program is instead. All of this is in `cortex-machines`, layer L1, and changes nothing in how commands are approved or isolated.

## Decisions

- **The person's value first.** A repository's `ssh -i key` or `gpg` counts only where the person has no program of their own. `gpg.program` and `gpg.openpgp.program` are two names of one setting for Git, which takes the last of either, so the person's under one name also comes before a repository's under the other.
- **Proxy.** Git goes to the first `core.gitProxy` that fits the host, so nothing told after the settings can take a repository's back. Where a repository names one and the person has none, `GIT_PROXY_COMMAND` is empty, which switches it off. Where the person has rules, Git gets a private file as its global settings: it includes the person's own files, then has their rules and one for every other host that uses no proxy. Global settings come before the repository's, so its rules are never reached. A proxy in the person's environment comes before all rules and is left as it is.
- **Ten seconds.** On Linux `timeout` ends the listing by itself, so nothing is left when the app ends first. Elsewhere the app ends it. Commands that only read names have their settings listed too: one more start of Git for them, about two milliseconds.
- **The same repository.** A Git folder of a submodule has its own way to make the command, in place of adding `--git-dir` to one that was told from another repository.

## Risks

- The settings can change after they were read. That is not new.
- Where both name a proxy, `gh` and `glab` get that private file as the person's global settings too. What they would write to those settings then goes to the file and not to the person's.
- Git itself has no limit in this change, only the reading before it.
- Windows and macOS: the limit holds while the app runs. The tests with a pipe run on Linux.
