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

For every other kind of file, with encryption on:

| Files | What was there when it is turned on | What something else puts there later |
|---|---|---|
| Chats, memories, projects, notes of projects and the rest of `chat/` | Encrypted | Left as it is and not used until the person decides; named in Settings |
| `packages/list.gz`, `packages/state.json` | Encrypted | The same. The package caches are outside the folder |
| `sync.json`, `sync-state.json` | Encrypted | The same |
| `sync-kept/` | Encrypted; what comes from artifacts also with encryption off | The same |
| `artifact-store/`, `audit/` | Encrypted, also with encryption off | The same |
| `workbench/` (other than the two above), `restore-points/`, `audit/temporary/`, `wikipedia-wait.json`, `activity-days.incomplete`, `repos/ports.lock` | Encrypted | Encrypted at the next start, without asking |
| `live-runs/` | Stays as it is; a run is deleted a day after it ends. New lines are encrypted one by one | Not looked at |
| `sandbox/`, `sandbox-runs/`, `agent-runs/`, `skills/`, `encryption.json`, `activity-days.lock`, and empty lock files | Plain | Plain |
| `evals/`, `models/` (outside `chat/`) | Stays as it is; what Cortex saves from then on is encrypted | Not looked at |
| `data-backups/` and the folder set aside before v1 | Stays as it was copied | Not looked at |
| `settings.json`, `accounts/`, the index of a notes folder (`notes-v1-….json`) | Plain | Plain |

Settings names the kinds that stay plain and can say something of the person. A file that cannot be encrypted is named there with the reason, also one of those that are never asked about. Such a one does not keep the conversion open, because files from elsewhere would then be encrypted without asking. What waits and what failed are listed by name, because each disk has an order of its own.

The trace database has names, times, tokens and costs. The one text of the person in it was the reason given with a rating. With encryption on that is kept in the chat only: the reasons that are there already are cleared at the start and when encryption is turned on, also those whose chat is gone. Nothing reads them from the database. The ratings and the numbers stay. When a chat or a message is deleted, the reasons of that chat are cleared from the database, with encryption on or off.

Clearing writes the database anew the first time (`VACUUM`; `application_id` says it was done), because an earlier version left withdrawn text in it. From then on `secure_delete` overwrites what is removed, and the log is emptied. A database that is busy or damaged is tried again at the next start. While the folder is locked nothing is cleared, because the database can still be encrypted then.

What stays plain is not evidence of a key either, so a link that a program made there no longer locks the profile.

### D2. What was encrypted comes back

The first start with the key opens the encrypted files in those places and then records `programsOpened` in `encryption.json`. It runs with encryption on or off. Looking at how 20,000 files start took about 1 s with nothing in memory, so a start with that mark looks only at `traces.db`: an earlier version that is used again encrypts it with the others. If it is encrypted, missing or cannot be read, the start looks at everything. Turning encryption on or off does too. The mark is withdrawn before the first file changes, so work that is cut short goes on at the next start. Each file is written beside the old one and takes its place in one step, so a start that is cut short goes on at the next one. One that fails is said on standard error and tried again.

- A file that is not encrypted is newer and is left alone.
- A new file that a crash left beside another (`.rest-….tmp`) is removed when the start looks at everything, which it does after a start that was cut short.
- A database of SQLite and its logs (`-wal`, `-journal`) are one unit, because SQLite destroys one that is open without the other: it writes an open log over an encrypted database, and deletes an encrypted log. The new files of all of them are written first; if one fails, all stay encrypted. Then they take their places, the database last. If one of them cannot, the encrypted logs are put back.
- From before the first new file until the open database takes its place, the encrypted database is read-only, also when its log is open already. SQLite then changes neither it nor its log, so a program that runs after a start that was cut short loses nothing. The open database can be written, now or at a later start. While its unit cannot be opened, it stays read-only.
- Windows has no such protection. If Cortex ends between two of the files, or one of them cannot be opened, a program that uses the database before a start finishes the work can lose the database or what was only in its log.
- The index (`-shm`) holds nothing of its own. SQLite makes it anew over an encrypted or damaged one, so it holds nothing back. One that SQLite made while the database was read-only is read-only too, and can be written again just before the open database takes its place.
- The new files are the only copy, so they are on the disk before they take their places. Linux waits for all of them at once, after each 64 MB. macOS and Windows can only wait for one file at a time, which takes minutes for the home of an agent, so there only databases and their logs are forced.
- If the database is plain and its log is not, a program made the database anew: the old log stays encrypted, because SQLite would write it over the new database. SQLite passes over an encrypted one.
- Encrypting took away the mark that lets a file run. It is given back to files that start as a program or a script does.

### D3. A folder that is not ready

`Prepared::is_ready` says whether the app may open or change a file in the folder. The key is read only then. A folder from before v1 goes back to its place when the new one cannot be made, marked and given its notice. The dialog names the folder and the cause, in the language of the system when the one of the window cannot be read.

## Layers

`cortex-store::at_rest::plain`, `cortex-store::data_folder` (store); `cortex-traces`; `data_folder.rs`, `app.rs` (application).

## Limits

- The sign-ins in the browser profiles of agents and the files in their homes can be read by who copies the folder.
- What a program did after its files were encrypted cannot be undone: a browser that made a new profile keeps the new files, and SQLite deletes the log of a database that it cannot read. The changes that were only in that log are lost.
- A program that starts in another way than those D2 knows does not get its mark back, nor does one that was opened by turning encryption off in an earlier version. Installing it again does.
- With encryption off, the reasons given in a temporary chat stay in the trace database after the chat is gone, and so do those of a deleted chat when the database was busy. Those that an earlier version left for deleted chats stay until encryption is turned on.
- `traces.db` can look fine while other files are encrypted: a home or browser profile was put back alone from an encrypted backup, or an earlier version was closed midway or stopped at a file it could not read. Those stay encrypted. Turning encryption off and on again opens them. No single file shows this, because the earlier version follows the order of the disk, and looking at all of them takes about 1 s.
- If a program makes the index (`-shm`) of a database just between the change of its permission and the swap, the index stays read-only: everything can be read and nothing is lost, but the program cannot write to the database. Deleting the `-shm` file with the program closed solves it.
- A program that already has an encrypted database open when the first start opens it again, and asks its first question just then, can damage a database that has a rollback journal. It takes an agent's program that runs while Cortex starts, and a database whose earlier work was cut short.
- While the folder is locked and an earlier version encrypted the statistics, opening a page that reads them can lose what was only in their log.
- What happens while another program holds the statistics closed is not recorded. Recording goes on when it lets them go.
- On Windows, a database can be damaged when a start is cut short between it and its log and a program uses it before the next start (D2).
- On macOS and Windows a power cut during that start can leave an empty file in the place of one that is not a database.
- On Linux, a folder of agents that is mounted from another disk is not forced to that disk before its files take their places.
- A file that could not be opened again is said only on standard error, and is tried again at the next start.
- A new file of the trace database that a crash left is not removed, because it is outside the folders of other programs. With encryption on it is encrypted.
- One damaged encrypted file still stops "Export all data", as before.
- If the new folder cannot be made and the old one cannot go back either, or the app ends just after the old folder is renamed, the next start is a first start without a notice. The old folder stays beside it.
- The dialog for a folder that cannot be renamed does not say that moving it by hand also works.
- A file in an agent's home that is changed for a link just while it is opened would be followed. The agent would have to run during the start.
- On macOS and Windows a dialog before the data is open can be in English.
