## Context

Paths are relative to `src-tauri/`. What the code does today:

- A restore point is a commit under `refs/cortex/checkpoints/` of a task's worktree
  (`src/chat/toolkit/code/checkpoints.rs`). It leaves out what Git ignores and never touches the
  main checkout. `src/chat/turn/engine/restore_point.rs` makes one before a turn's first step that
  may write. Code tasks keep this; nothing here replaces it.
- `src/chat/turn/tools/facts.rs` reports a delete as one that can be put back only where that point
  was saved. `decide()` (`crates/cortex-kernel/src/approval/decide.rs`, see the change
  `automatic-scope`) lets such a delete run.
- The file connector (`src/tools/connectors/filesystem.rs`) has `fs_search`, `fs_read`, `fs_write`
  and `fs_edit`. It cannot move or delete.
- `crates/cortex-kernel/src/read_only.rs` says whether a command only reads: an allowlist over a
  strict parse. `src/chat/turn/tools/task_commands.rs` `reads_only` uses `reads_only` for an
  isolated command and `reads_only_here` for one on this computer.
- `run_code` runs in its own workspace, except in a code task and in a Code folder in Automatic,
  where `engine/runner.rs` `code_as_command` makes it a Shell command in the folder.
- A folder added to a chat is a root with `write: false` (`src/chat/turn/scope.rs`).

### Figures

Measured with the store's own code (`toolkit/folder_points/`) built with the release settings, on
this design's development computer: btrfs on a fast internal encrypted disk, one run at a time, load
average 14 to 16 from other work. **Each cell is one run**, so the numbers say how long, not exactly
how long. The first three folders are public source code and packages; the last is 100 generated
files of 5 MB standing in for photos. The first picture includes flushing to disk. "Cold" means that
the files' contents were dropped from memory, but not what the system keeps about the folders, so
the first picture after a restart is slower.

| Folder | Size | First picture, plain | First picture, sealed | Next picture |
|---|---|---|---|---|
| 100 files | 2 MB | 0.03 to 0.05 s | 0.04 s | 0.01 s |
| 10,000 files | 273 MB | 1.1 to 1.2 s | 2.0 s | 0.1 s |
| 100,000 files | 2.8 GB | 16 s, cold 28 s | 23 s, cold 30 s | 0.9 to 1.2 s |
| 100 large files | 500 MB | 0.3 s | 1.4 to 1.6 s | under 0.01 s |

Checking that a key opens every sealed copy, as `at_rest` does at each start today, took 0.9 s for
10,000 files and 22 to 24 s for 100,000 (see D7).

Hard disks, USB disks and network folders are **not measured**. Nothing here may depend on a fast
disk: a picture can be stopped, and the person can go on without it (D3).

## Decisions

### D1. Where the copies live

`<settings folder>/chat/restore-points/<folder id>/` holds `objects/` (one file per distinct
content, in pieces of 4 MB) and `points/<n>/`, one record per request, written in steps while the
request runs and made one file when it ends. The folder id comes from the folder's real path. Nothing
is written in the person's folder, `.git` included, except while they go back, and then only the
files of D5 and D6.

A copy is on the disk before a record names it: copies are written, the disk is flushed once, the
record is written beside its place and renamed, and the disk is flushed again before the folder
changes. A copy that is missing or cut short all the same (another program, a damaged disk) makes the
record unusable: going back says so and changes nothing, never putting back part of a file, and the
next picture keeps that file again.

A record holds the chat, the request, the depth (D2), and for each path it covers what it **found**
and what it **left**: absent, or kind, size, time of change, file number, permissions and, where a
copy was kept, the object's name. A move is recorded as a move (from, to, size, time, file number)
and keeps no content.

The copies must never go anywhere else or be read by anyone else. Each line is a requirement with a
test:

- Not in the daily backups (`cortex_store::backup::daily` copies only conversations and the JSON
  files directly in `chat/`, so the points stay in a subfolder), nor in `data-backups/`
  (`data_folder::migrate`: no step may list the folder in `touches`).
- Not in a sync, which names what it takes, nor in "Export everything", which copies the chat folder and
  leaves this one out: an export is not sealed.
- Not copied into an evaluation's profile: add `chat/restore-points` to `NOT_COPIED` in
  `automation/evals/trial.rs`.
- Never readable by the model's tools or by an isolated program. The file connector already refuses
  Cortex's data folder, and isolated commands do not have it. A folder that contains the data folder
  gets no isolation today (`bash/isolation.rs` `for_folder`): there, no point is taken over the data
  folder's part, and commands ask as they do now.
- Folders created with access for the person's account only (0700, files 0600 on Unix).

One limit must be said plainly: a command the person allowed to run on this computer **without**
isolation can read whatever the person can, Cortex's data included, as it can the chats today. Then
only sealing protects the copies.

Files a chat may not read (`reach.hidden`) are saved like the others, because a command could delete
them. Their names are never put in anything that reaches the model: not in a list of points it can
see, not in a note saved in the chat, not in a tool's answer.

Rejected: Git objects in the folder's own `.git` (writes inside the person's folder, needs Git,
cannot seal). A separate Git repository in Cortex's data folder (needs Git installed, follows the
folder's ignore rules and filters, cannot seal its objects).

### D2. Two depths, and when each is taken

| | Each file, before the file tool changes it | Whole picture |
|---|---|---|
| Cost | the size of the files changed; a move costs nothing | first time the figures above; later a walk plus what differs |
| Folder size | any | within the limits (D3) |
| Cannot undo | what a command or program writes, since its paths are not known before it runs | files left out or unreadable; what was changed and changed back within a request |

**File tool.** `fs_write`, `fs_edit`, and two new operations save before they act:

- `fs_move`: a list of `{from, to}` files, so that 500 renames are one call. It never overwrites; a
  target that exists refuses that pair. Missing folders of a target are made. Both ends must be
  writable, outside `.git` and not hidden. Effect: `Change`.
- `fs_delete`: a list of files. Effect: `Delete`, reported as one that can be put back only when
  each file's copy was saved.

They are offered only where the folder is writable. They work on files, not on whole folders.

**Commands and programs.** The whole picture is taken before the first of these in a request:

- a Shell command, in the foreground or left running, that the reader above does not know to only
  read (`reads_only` when isolated, `reads_only_here` on this computer). `ls`, `cat`, `grep` take
  nothing;
- `run_code`, only where it is the folder's command (`code_as_command`) or the folder is otherwise
  mounted writable for it. A run that has only its own workspace takes nothing;
- a turn of an external agent that writes the folder itself.

A request that only reads takes no picture and waits for nothing. If the file tool already changed
files in the request, the picture is taken then and the copies saved earlier stand for those files.
A content already kept is not copied again. A file counts as unchanged when its size, its file number
and both times that the file system keeps (of its contents, and of anything about it) are the same.
Where only those differ, the contents are compared, so that a file is not listed for nothing.

When the reply ends, Cortex records what the request left. A command left running, such as a server,
may change files for hours after that, while the person works in the same folder, and nothing tells
the two apart. So those later changes are not in the record: going back lists such a file as changed
since and does not preselect it.

### D3. Limits

A whole picture is made when the folder has at most 20,000 files and 2 GB, and no file over 256 MB.
Worked out from the figures above, and **not measured**, a folder at the limits takes 5 to 10 s the
first time and about 0.2 s afterwards, on a disk like that one. All points together take at most 5 GB
and never leave less than 2 GB free on the disk. These are defaults and advanced settings. Counting
stops at the first limit passed. The number of files is not higher because each later request pays
for it too: the record of 100,000 files has 28 MB, that of 10,000 has 4 MB.

**What Git ignores.** Everything is tried first. Only when a folder that is a Git repository is over
the limits are its ignored **folders** left out (such as `node_modules` or `target`), never a single
ignored file such as `.env`. Git is asked through the app's hardened invocation
(`toolkit/code/folder_git`), which runs nothing the repository names. The record lists the folders
left out, and the person is told them. Such a partial point can be used to go back, but it does not
make a delete run without a card. Without Git, or still over the limits, there is no whole picture.

A move needs no copy and has no size limit.

While a picture takes more than a second, the chat says "Saving a restore point". Stopping the reply
stops it and keeps nothing of it. When it takes more than a few seconds the person can choose "Go on
without it": the request then has no picture, as in D4.

### D4. When something cannot be saved

A whole picture counts only when everything it should cover was saved. Sockets, pipes and devices
are listed with the point and do not cancel it.

**The file tool** goes on without asking in a folder of any size, because it saves each file it
changes. It asks only for a change it cannot save:

- the file to be deleted or overwritten is over 256 MB or cannot be read: that change asks, and
  the card says it cannot be undone;
- there is no room left (disk or the 5 GB, and nothing older can be removed): one card covers the
  rest of that request, so a long job does not bring a card per file.

**Commands and programs** when there is no whole picture:

- In a chat's folder, each one that is not known to only read asks, once per command, and the yes is
  not kept.
- In a Code folder nothing changes from today: commands follow the rules they follow now, and a
  delete asks.

The chat says why, in one sentence, without naming hidden files: "This folder is too big for a
restore point of commands (over 20,000 files or 2 GB)", "There is not enough free space for a restore
point", or "Cortex could not read <file>".

No new rule in `decide()`. A missing point reaches it as a `raised` reason ("no restore point"),
which already turns Run into Ask, and for a delete as the fact it already reads. A delete can be put
back when its copies were saved (file tool) or the request has a complete whole picture (command,
named paths); `facts.rs` says so for these folders as it does for a task today. The other conditions
of rule 5 and 8 of `decide()` stay: without isolation the chat's one question still comes.

The approval modes keep their meaning; "asks" above is about Automatic.

### D5. Going back

The person picks "before request k" of a chat. That undoes request k **and every later request of
the same chat**, using the chain of what each found and left.

For each path any of them changed, the target is what the earliest of them found. The path is
preselected only when every change since then is explained by those requests: it is now as the
latest of them left it, and between two of them it was found as the earlier one left it. Otherwise:

- another chat's record explains the difference: listed with that chat's name, not preselected;
- no record explains it: it was the person or another program, listed as changed since, not
  preselected;
- two chats' requests ran at the same time and both cover the path: it cannot be told whose change
  it is, so it is listed with the other chat's name, not preselected.

Each path of the list says what was seen there (size, time and number of the file), and a pick gives
it back. If any picked path is not as it was seen, nothing is put back and the list is made again. A
file saved while Cortex goes back stays as the person saved it, but for the small moment in D6 on a
disk that cannot swap.

A change made by the person while a request with a whole picture was running cannot be told from the
assistant's. The dialog lists every path, so it can be unticked.

A move is one line ("new name → old name"), following chains of renames. It is preselected only when
the file at the new name is as it was left and the old name is free; an occupied name is never
overwritten unless picked. Names that swap are swapped in one step, where the disk can (D6);
elsewhere they are reported as not put back.

Created by those requests and unchanged since: removed, with the folders they made if left empty.

If the app closed before recording what a request left, every path that differs is listed as
possibly the person's and nothing is preselected. Going back is the exception: before the first file
takes its place, what each path is to become is recorded, with the marks of the new files. After a
crash every path is then recognised as it was found or as it was to be left, each file is whole under
one of its names, and going back again finishes it. Where a request had no whole picture and a command
ran, the dialog says that what commands did in it is not put back. Folders left out of a partial
point are named.

Before anything happens the dialog says what will happen ("500 files get their old names, 2 new
files are removed, 1 file you changed since stays as it is"). Going back first saves the current
state of the listed paths and is recorded like a request of the chat, so it can be undone. It is
refused while **any** chat has a reply or a command left running in that folder, or in one that
contains it or is inside it.

### D6. Links, open files, no space

- A symbolic link is saved as a link, never followed, and restored as a link.
- Hard links: restoring replaces the file by a new one, which parts it from its other names. The
  dialog says so for files that have more than one.
- Reading and writing go through `support::folder::Folder`, so a link swapped in place cannot lead
  outside.
- A file that changes while it is being read is read once more; if it changes again it is one that
  cannot be saved (D4).
- A file open in another program is replaced on Linux and macOS, and that program may write its old
  copy back later; on Windows the replacement fails and the file is reported, the others go on.
- No space: space is checked before. A copy interrupted by a full disk is removed. Going back writes
  all new contents beside their places first, under random names starting with `.cortex-`, and only
  then moves them; if writing fails, they are removed and nothing has changed.
- Each replacement compares what is there with what was saved. Whether the disk can exchange two files
  in one step (`renameat2`) is tried with two empty files before the first move, once per disk. Where
  it can, the new file and the old one change places, and what came out is compared: a file changed at
  that very moment is given its place back. Where it cannot (some network folders, FUSE and external
  disks), the comparison is made just before the replacement, and a change made between the two is
  lost.
- The random names are written down before the first is used. The next start, or the next use of the
  folder, removes only files with one of those names that are a new file or one whose copy is kept. A
  folder that is not there then (an external disk) keeps its record and its clean-up for when it is
  back, and none of its files counts as removed.
- Only the executable and write permissions are restored. Owners and extended attributes are not.

### D7. Data at rest

Objects and records are written through `cortex_store::at_rest`, so they are sealed when "Encrypt
data on this computer" is on, file names included, and converted with the rest when the switch
changes. Object names are keyed hashes, so they do not tell what a file contains. The key is random,
made with the first copy and kept beside the copies, sealed like them; so turning the switch renames
nothing. While the
data is locked no point can be read or made (D4). Shared blocks cannot be used for sealed copies;
with the switch off they may be used where the disk has them (a later optimisation).

The contents (`objects/`) are treated apart, because there may be gigabytes of them:

- the start opens a few of them and not all, and does not look for one left in the clear unless a
  conversion was cut short. They still count wherever the question is whether something here is sealed,
  so no other key is made while only they are left, and one that opens none of them is refused. A
  damaged copy does not lock the data that opens;
- the switch converts them one at a time, taking the lock that every save waits for once per file. A
  mark on disk makes a conversion that was cut short go on at the next start, in the background, in
  the direction the switch has by then. Reading, saving and going back work in the mixed state;
- until the last one is done, Settings says "Still encrypting restore points" with what is left, and
  not that everything is encrypted.

A temporary chat's points are removed when it closes. A confidential chat keeps points like any
other.

### D8. When points go away, and seeing them

- The newest 20 requests of a chat in a folder are kept, none older than 30 days, and the oldest go
  first when the 5 GB are reached. The points of a running request are never removed.
- Deleting a chat removes its points, also when the chat goes to the trash. Objects no record refers
  to are removed with them. Deleting a project keeps its chats, so it keeps their points too. Each
  start removes the points of chats that are gone.
- The folder box of a chat and the Code panel list the points with date, request and size, with
  "Go back" and "Delete". Settings → Privacy & permissions shows the total and "Delete all restore
  points".

### D9. The card on top (built after D1 to D8)

A chat that wants to change files in its folder calls `request_capability`; the effect is
`Authority`, which has its own card: "To do this, Cortex needs to change files in <folder>. Allow in
this chat / No". Under it, by what counting the folder finds:

- within the limits: "You can undo what each request changes."
- over them: "Cortex can undo what it changes itself. Because the folder is big, it asks before it
  runs a command there."

A yes keeps a grant for that chat and that real folder, read again at each call (`automatic-scope`,
D5). The added root becomes writable in `turn/scope.rs` and in the command sandbox. The folder's box
says "Can change" instead of "Read only"; choosing it returns to read only from the next call.
`decide()` is unchanged. The model cannot write the grant.

After the security review of 30/12/2026:

- **A repository inside the folder.** The sandbox keeps only the folder's own `.git` read-only. One
  deeper could be moved with the folder it is in, so mounting it read-only is not enough, and a hook
  written there runs at the person's next commit, outside the sandbox. With one inside, bare or not,
  each command asks and says why. Code folders keep their rules; the same gap there is not closed
  by this change.
- **Not saved means asked, in every mode.** The card promises it, so a kept yes for commands does not
  count for a command in an added folder that could not be saved.
- **The network setting of code tasks** does not count for an added folder.
- **A routine or messenger working in the chat** does not use the grant, and cannot ask for it.
- **Taken back**, a foreground command stops too, as the background ones do.
- **A delete runs without a card only for what is saved now.** A file that the record has, and that
  something else changed since, is not: the delete asks. After a picture of the whole folder a later
  change cannot be told from one that the request's own commands made, so it does not ask then; what
  the request found is kept, but not what the person wrote in between.
- **A code task's restore point** counts for the files of its worktree, not for those of an added
  folder.
- **Where the disk gives a file no number** (Windows), a moved file is copied first, since size and
  time could be another file's.
- **A choice about writing files** (an agent's "ask first", a tool switched off) is also about moving
  and deleting them. The card names the first five files and counts the others.
- **Nobody is asked** about a folder in or around any of Cortex's own, `~/Library` on macOS or
  `AppData` on Windows.

### D10. In two parts

The store, saving and going back can reach `master` before the screens of group 3. Until then a
delete asks as it does today, and nothing in the app says that a change in such a folder can be
undone. `fs_move` and `fs_delete` come with the card (group 4).

## Approval and sandbox

Parts D1 to D8 give no tool or command access to anything new, except that the file tool can move and
delete where it could already write. D9 makes one folder writable, after a yes on a card, to the
chat that asked, with commands still isolated (`folder-chat-isolation`). The model cannot make or
delete a point, or go back.

## Layers

The store and the comparison go in `src/chat/toolkit/folder_points/` (layer toolkit), the hook in
`turn/engine/restore_point.rs` (turn), the two operations in the file connector, the commands in
`commands/`, declared `pub(crate)`.

## Risks / Trade-offs

- A person may trust "undo" beyond what it does. The dialog and the card name the folder, and say
  what is not put back.
- The first command in a mid-sized folder waits some seconds. It is shown.
- Copies of the person's files now exist in Cortex's data folder, unsealed when the switch is off.
  The list, the total size and "Delete all" make that visible.
- Size, time and file number can miss a change that preserves all three. It is rare and the same
  trade Git makes.
