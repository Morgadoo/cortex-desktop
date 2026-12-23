## Context

`bash/isolation.rs` runs a code task's command in a rootless Podman container or under bubblewrap, and `bash/background.rs` does the same for background commands. Both start from the session's shell folder. The decision to ask is made before that, in `turn/tools.rs` and `turn/engine/runner/background.rs`.

## Decisions

### One answer to "where will it run"

`bash::place(scope, config_dir, input)` says `Isolated`, `Online` or `Computer`. The approval asks it first and the connector follows it: a command decided as isolated carries `isolated_only`, so it runs isolated or fails. A folder that holds the app's own data counts as not isolated, because a command there could change that data.

Only the arguments a tool offers reach that decision. The app adds others to a command (`script`, `isolated_only`), so a call from a model loses every argument that its tool does not list, once, before anything reads the call. `on_computer` goes the same way where it is not offered. What the person approves, what a hook reads and what runs are then the same text.

### Leaving the isolation is explicit

In a chat with a Code folder, `run` and `terminal_start` have a parameter, `on_computer`. Its description, the tool's description and a hint after a failure that isolation explains (no network, read-only Git, a program that is not there) tell the assistant when to use it. The person is asked first. A background command that asks for a network means the same, since its isolation has none.

Alternatives: guessing from the command's text whether it needs the network, which is wrong for scripts; running it again on this computer by itself after a failure, which would run it twice.

### Git is read-only

The repository's `.git` is mounted read-only, as in a task, because its settings and hooks run programs later, outside the isolation. `git status`, `diff` and `log` work. A commit runs on this computer, with the person's identity, signature and hooks. A task commits through its own copy of the repository, which only knows one branch; a person's folder needs all of Git.

A folder without a `.git` of its own gets an empty one, mounted read-only, so a repository there is also made on this computer: `git init` fails in the isolation and the result says to use `on_computer`. Git does not take the empty folder for a repository, and `git init` on this computer fills it. It goes when the last command that has it mounted has ended, and only while it is empty and the app made it. Each command holds a shared lock on it, so commands of another Cortex count too. The end of a sandbox is the end of its first process, which the kernel lets go only after every other process in it; the end of a container is its removal. A note in the app's cache says which ones the app made, so one left by a crash goes at the next start, after the containers that had it.

The app's own Git commands, and those that `gh` and `glab` run for the app, read only repositories that are a folder's own `.git` (`safe.bareRepository=explicit`) and start no hook or file monitor. On this computer `git` does not count as reading, because a repository's settings can name programs: it asks like other commands. In the isolation it runs without a card.

The file tools do not write inside `.git` either. With `on_computer`, every command asks, also one that only reads: that works in the isolation without it.

### One yes for the chat

"Always allow" on such a card keeps the grant `without_isolation` for that chat, listed in Settings and revoked there. "Continue" allows one command. The grant is separate from the one for isolated commands, so a yes to those never covers a command on this computer. It does not cover what asks every time, in any mode: a push, `sudo`, a change outside the folder, credentials. For that the rules of Automatic in a Code folder are read before the grant. In a code task, a background command on this computer still asks each time.

A yes to an isolated command is kept only as `task_commands`, never under the tool's name, so it ends when the folder is no longer isolated. Commands with a network and those of an agent that asks first have a grant of their own.

A background command on this computer meets the same check for untrusted content as `run`, and what it prints counts as shell output that the chat has read.

A routine with "Allow changes" runs isolated commands without asking. One on this computer asks like the routine's other questions. "Always allow" is kept in the run's chat and not for the routine. A routine starts a new chat for each run, so the yes lasts for that run and the next one asks again; one that continues a chat keeps that chat's yes. Where the routine does not wait for the person, the command is refused and the result says why. The same holds where nothing isolates commands.

### A clean list of variables

`bash/host.rs` clears the environment and gives a command the variables that local servers get (identity, language, proxy, display, folders) and a few that say where development tools are. All are listed by name. This covers `run`, background commands, hooks and the commands of a repository's `cortex.json`. Inside a disposable container the image's own variables stay, without the app's and without any whose name says it holds a credential.

The Terminal panel keeps the person's variables: they type those commands themselves and expect what their own terminal has.

A hook runs on this computer in every chat, and Settings say so next to where hooks are added, and that the assistant can change a project's file that a hook calls. Running hooks isolated in Code folders is a later change.

A program that the app starts for a command gets its standard input and output and no other open file of the app's.

### A person's folder keeps its labels

Podman can relabel a mounted folder for SELinux (`z`), which changes the folder for every other program. The app does that only to a task's worktree, which it made. For a person's folder the container runs with `label=disable`: without SELinux's confinement, and still with its own namespaces, no capabilities and only the listed mounts.

### The same system files for every isolated command

`sandbox/mounts.rs` makes the list for a run; `command_mounts` gives it to code tasks, chats and renderers. `bwrap_args` takes it as an argument. The list gains the settings that PHP, Maven, Ant, .NET, Mono and XML tools do not work without.

## Approval and sandbox

Automatic asks before a command on this computer, in a chat, in a Code folder and in a task without isolation. The other modes ask as they do now. A card for a command on this computer says so, also when it asks for another reason. It is answered in the app, where the person reads the command: the messenger's message says that it runs on their computer and has no buttons, and the Activity list opens the card.

## Risks

- A program that reads a system file outside the list does not find it. The list is one constant.
- A project whose tests need the network or the home folder asks once per chat.
- Projects that build into their folder with Cargo find the result in the shared cache, as in tasks. The first command that names Cargo or Make says where, and each such background command does.
- While a command runs in a folder without a repository, an empty `.git` is there. `git clone <url> .` needs an empty folder, so an isolated one fails: Git clones into a new folder inside it, or on this computer.
- A folder whose path has `:` or `,` cannot be mounted. Its commands say so and how to run on this computer.
- A hook that relied on a variable of the app's environment no longer finds it. It can set the variable in its own command.
