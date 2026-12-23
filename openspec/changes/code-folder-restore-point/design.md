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

Measured on this design's development computer (btrfs on an encrypted disk, warm cache, load
average 15 to 27 from other work, so the times are on the high side). The folders are public source
code and packages, except the last, which is 100 generated files of 5 MB standing in for photos.
"Walk" lists every file with its size and time. "Plain" and "sealed" hash each file, keep one copy
per content and, sealed, encrypt it (ChaCha20-Poly1305, whole file). "Shared blocks" is a
copy-on-write clone (btrfs; XFS and APFS have the same, ext4 and NTFS do not). All include flushing
to disk.

| Folder | Size | Walk | Plain | Sealed | Shared blocks |
|---|---|---|---|---|---|
| 100 files | 1 MB | under 0.01 s | 0.05 s | 0.3 s | 0.06 s |
| 10,000 files | 243 MB | 0.09 s | 4.5 s | 3.1 s | 1.4 s |
| 100,000 files | 2.2 GB | 0.9 s | 38 s | 44 s | 11 s |
| 100 large files | 500 MB | under 0.01 s | 0.8 s | 1.7 s | 0.03 s |

A cold cache will be slower. The times come from a stand-alone script, not the app's code, and must
be measured again with it (task 1.5).

## Decisions

### D1. Where the copies live

`<settings folder>/chat/restore-points/<folder id>/` holds `objects/` (one file per distinct
content) and `points/<n>.json`, one record per request. The folder id comes from the folder's real
path. Nothing is written in the person's folder, `.git` included.

A record holds the chat, the request, the depth (D2), and for each path it covers what it **found**
and what it **left**: absent, or kind, size, time of change, file number, permissions and, where a
copy was kept, the object's name. A move is recorded as a move (from, to, size, time, file number)
and keeps no content.

The copies must never go anywhere else or be read by anyone else. Each line is a requirement with a
test:

- Not in the daily backups (`cortex_store::backup::daily` copies only conversations and the JSON
  files directly in `chat/`, so the points stay in a subfolder), nor in `data-backups/`
  (`data_folder::migrate`: no step may list the folder in `touches`).
- Not in an export or a sync. Both name what they take; neither names this folder.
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
A content already kept is not copied again. A file counts as unchanged when size, time of change and
file number are the same.

When the request ends, and again when the last command it left running ends, Cortex records what it
left.

### D3. Limits

A whole picture is made when the folder has at most 20,000 files and 2 GB, and no file over 256 MB.
On the figures above that is under about 10 s the first time and under 0.3 s afterwards. All points
together take at most 5 GB and never leave less than 2 GB free on the disk. These are defaults and
advanced settings; task 1.5 measures them. Counting stops at the first limit passed.

**What Git ignores.** Everything is tried first. Only when a folder that is a Git repository is over
the limits are its ignored **folders** left out (such as `node_modules` or `target`), never a single
ignored file such as `.env`. Git is asked through the app's hardened invocation
(`toolkit/code/folder_git`), which runs nothing the repository names. The record lists the folders
left out, and the person is told them. Such a partial point can be used to go back, but it does not
make a delete run without a card. Without Git, or still over the limits, there is no whole picture.

The 256 MB per file also bounds a single saved copy, because sealing works on a whole file in
memory. A move needs no copy and has no size limit.

While a picture takes more than a second, the chat says "Saving a restore point". Stopping the reply
stops it and keeps nothing of it.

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

A change made by the person while a request with a whole picture was running cannot be told from the
assistant's. The dialog lists every path, so it can be unticked.

A move is one line ("new name → old name"), following chains of renames. It is preselected only when
the file at the new name is as it was left and the old name is free; an occupied name is never
overwritten unless picked. Names that swap are moved through temporary names.

Created by those requests and unchanged since: removed, with the folders they made if left empty.

If the app closed before recording what a request left, every path that differs is listed as
possibly the person's and nothing is preselected. Where a request had no whole picture and a command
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
  all new contents beside their places first and only then moves them; if writing fails, nothing has
  changed.
- Only the executable and write permissions are restored. Owners and extended attributes are not.

### D7. Data at rest

Objects and records are written through `cortex_store::at_rest`, so they are sealed when "Encrypt
data on this computer" is on, file names included, and converted with the rest when the switch
changes. Object names are then keyed hashes, so they do not tell what a file contains. While the
data is locked no point can be read or made (D4). Shared blocks cannot be used for sealed copies;
with the switch off they may be used where the disk has them (a later optimisation).

A temporary chat's points are removed when it closes. A confidential chat keeps points like any
other.

### D8. When points go away, and seeing them

- The newest 20 requests of a chat in a folder are kept, none older than 30 days, and the oldest go
  first when the 5 GB are reached. The points of a running request are never removed.
- Deleting a chat or a project removes its points. Objects no record refers to are removed with
  them.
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
