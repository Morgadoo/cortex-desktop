## Decisions

### D1. Which files stay plain

Each entry of the earlier list was looked at by itself.

| Path under `chat/` | Who reads it | Now |
|---|---|---|
| `acp-bin/` | The system runs these programs | Plain |
| `agent-envs/` | Python, Node, shells, in the home of each agent | Plain |
| `browser-profiles/` | The browser | Plain |
| `machines/` | Podman, and the socket of each machine | Plain |
| `traces.db`, `-wal`, `-shm`, `-journal` | SQLite | Plain |
| `workbench/Containerfile`, `workbench/build.log` | Podman | Plain |
| The rest of `workbench/` | Podman, during one run; it can hold secrets of a run that was cut short | Encrypted |
| `restore-points/`, `audit/temporary/` | Cortex | Encrypted, as before |
| `wikipedia-wait.json`, `activity-days.incomplete`, `repos/ports.lock` | Cortex | Encrypted; the first was read as plain, so a wait was forgotten |

The trace database has names, times, tokens and costs. The one text of the person in it was the reason given with a rating. With encryption on that is kept in the chat only.

What stays plain is not evidence of a key either, so a link that a program made there no longer locks the profile.

### D2. What was encrypted comes back

The first start with the key opens the encrypted files in those places and then records `programsOpened` in `encryption.json`. It runs with encryption on or off. Each file is written beside the old one and takes its place in one step, so a start that is cut short goes on at the next one. One that fails is said on standard error and tried again.

- A file that is not encrypted is newer and is left alone.
- A log or index of SQLite (`-wal`, `-shm`, `-journal`) is opened before its database. If the database is plain and its log is not, a program made the database anew: the old log stays encrypted, because SQLite would write it over the new database. SQLite passes over an encrypted one.
- Encrypting took away the mark that lets a file run. It is given back to files that start as a program or a script does.

### D3. A folder that is not ready

`Prepared::is_ready` says whether the app may open or change a file in the folder. The key is read only then. A folder from before v1 goes back to its place when the new one cannot be made, marked and given its notice. The dialog names the folder and the cause, in the language of the system when the one of the window cannot be read.

## Layers

`cortex-store::at_rest::plain`, `cortex-store::data_folder` (store); `data_folder.rs`, `app.rs` (application).

## Limits

- The sign-ins in the browser profiles of agents and the files in their homes can be read by who copies the folder.
- What a program did after its files were encrypted cannot be undone: a browser that made a new profile keeps the new files, and SQLite deletes the log of a database that it cannot read. The changes that were only in that log are lost.
- A program that starts in another way than those D2 knows does not get its mark back, nor does one that was opened by turning encryption off in an earlier version. Installing it again does.
- Reasons given with ratings before stay in the trace database.
- On macOS and Windows a dialog before the data is open can be in English.
