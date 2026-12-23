## 1. Where a command runs

- [x] 1.1 Probe every way a command can start and write the answer as a test.
- [x] 1.2 Run the commands of a chat in a Code folder isolated: `run`, `run_code` and background commands.
- [x] 1.3 Add `on_computer`, its descriptions and the hint after a failure that isolation explains.
- [x] 1.4 Keep the file tools out of `.git`.
- [x] 1.5 Give code tasks and renderers the shared list of system files.

- [x] 1.6 Drop from a model's call every argument that its tool does not offer, before anything reads the call.
- [x] 1.7 Give a folder without a repository an empty `.git`, mounted read-only, and make the app's own Git read only a folder's `.git`.
- [x] 1.8 Say why a folder cannot be isolated and where Cargo builds. Relabel only folders the app made.
- [x] 1.9 Take the empty `.git` away when the last command that has it has ended, or at the next start after a crash.

## 2. Variables

- [x] 2.1 Give commands on this computer a clean list, also the commands of `cortex.json` and hooks.
- [x] 2.2 Start commands without the app's other open files.

## 3. Asking

- [x] 3.1 Ask in Automatic before a command on this computer, once per chat where it may be kept.
- [x] 3.2 Say on the card that it runs on this computer, in the five translations.

- [x] 3.3 Keep "Always allow" under what the card says, and ask each time for what leaves the folder.
- [x] 3.4 Ask for `git` on this computer, and check background commands for untrusted content.
- [x] 3.5 Let a routine ask for this computer.
- [x] 3.6 Say it on every card, whatever the main reason is, and on the first card of an agent that asks first.
- [x] 3.7 Approve commands on this computer in the app, not from the messenger.

## 4. Checks

- [x] 4.1 A journey step in the app: a command that stays in the folder, and one on this computer behind its card.
- [x] 4.2 Run the checks in CONTRIBUTING.md under "Before you push".
