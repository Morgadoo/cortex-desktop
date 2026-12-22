## Context

`bash/isolation.rs` runs a code task's command in a rootless Podman container or under bubblewrap, and `bash/background.rs` does the same for background commands. Both start from the session's shell folder. The decision to ask is made before that, in `turn/tools.rs` and `turn/engine/runner/background.rs`.

## Decisions

### One answer to "where will it run"

`bash::place(scope, config_dir, input)` says `Isolated`, `Online` or `Computer`. The approval asks it first and the connector follows it: a command decided as isolated carries `isolated_only`, so it runs isolated or fails. A folder that holds the app's own data counts as not isolated, because a command there could change that data.

### Leaving the isolation is explicit

In a chat with a Code folder, `run` and `terminal_start` have a parameter, `on_computer`. Its description, the tool's description and a hint after a failure that isolation explains (no network, read-only Git, a program that is not there) tell the assistant when to use it. The person is asked first. A background command that asks for a network means the same, since its isolation has none.

Alternatives: guessing from the command's text whether it needs the network, which is wrong for scripts; running it again on this computer by itself after a failure, which would run it twice.

### Git is read-only

The repository's `.git` is mounted read-only, as in a task, because its settings and hooks run programs later, outside the isolation. `git status`, `diff` and `log` work. A commit runs on this computer, with the person's identity, signature and hooks. A task commits through its own copy of the repository, which only knows one branch; a person's folder needs all of Git.

The file tools do not write inside `.git` either. With `on_computer`, every command asks, also one that only reads: that works in the isolation without it.

### One yes for the chat

"Always allow" on such a card keeps the grant `without_isolation` for that chat, listed in Settings and revoked there. "Continue" allows one command. The grant is separate from the one for isolated commands, so a yes to those never covers a command on this computer. It does not cover what asks every time: a push, `sudo`, a change outside the folder, credentials. In a code task, a background command on this computer still asks each time.

A routine with "Allow changes" keeps what it promises: its commands run without asking, isolated unless they ask for this computer. Its background commands on this computer are refused, as in a task.

### A clean list of variables

`bash/host.rs` clears the environment and gives a command the variables that local servers get (identity, language, proxy, display, folders) and a few that say where development tools are. All are listed by name. This covers `run`, background commands and the commands of a repository's `cortex.json`. Inside a disposable container the image's own variables stay, without the app's and without any whose name says it holds a credential.

The Terminal panel and hooks keep the person's variables: they type or write those commands themselves and expect what their own terminal has.

### The same system files for every isolated command

`sandbox/mounts.rs` makes the list for a run; `command_mounts` gives it to code tasks, chats and renderers. `bwrap_args` takes it as an argument. The list gains the settings that PHP, Maven, Ant, .NET, Mono and XML tools do not work without.

## Approval and sandbox

Automatic asks before a command on this computer, in a chat, in a Code folder and in a task without isolation. The other modes ask as they do now.

## Risks

- A program that reads a system file outside the list does not find it. The list is one constant.
- A project whose tests need the network or the home folder asks once per chat.
- Projects that build into their folder with Cargo find the result in the shared cache, as in tasks.
