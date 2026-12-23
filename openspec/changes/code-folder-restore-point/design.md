## Context

Paths are relative to `src-tauri/`. A restore point today is a commit under
`refs/cortex/checkpoints/` of a task's worktree (`src/chat/toolkit/code/checkpoints.rs`). It leaves
out what Git ignores and never touches the main checkout. `turn/engine/restore_point.rs` makes one
before a turn's first edit. `decide()` already takes, as a fact, whether a delete can be put back.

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

A cold cache will be slower. The sealed figure is from a stand-alone script, not the app's code, and
must be measured again with it (task 1.4).

## Decisions

### D1. Where the copies live

`<settings folder>/chat/restore-points/<folder id>/` holds `objects/` (one file per distinct
content) and `points/<n>.json` (paths, kinds, sizes, times, permissions, object names). The folder id
comes from the folder's real path. Nothing is written in the person's folder, `.git` included. If
the person's folder contains Cortex's own data, that part is left out of the point and stays refused
to tools, as today.

Rejected: Git objects in the folder's own `.git` (writes inside the person's folder, needs Git, and
cannot seal). A separate Git repository in Cortex's data folder (needs Git installed, follows the
folder's ignore rules and filters, and cannot seal its objects).

### D2. Whole picture or only what changes

| | Only what is about to change | Whole picture |
|---|---|---|
| First request | the size of the files touched | the figures above |
| Later requests | the same | a walk, plus the files that differ |
| Folder too big | works for any folder | no point |
| Cannot undo | anything a command or program writes, since its paths are not known before it runs | files left out by the limits or unreadable; what was changed and changed back between two points |

Only the file tool names its paths in advance. So:

- The request can only change files through the file tool: save each file before the tool writes,
  renames or deletes it (and note the files it creates). Any folder size.
- A command or code may run with the folder writable: take the whole picture before the first change.
  A content already kept is not copied again, so later requests cost a walk and the changed files.
  A file counts as unchanged when size, time of change and file number are the same.

If a command is first asked for after the request already used the file tool, the picture is taken
then, with the saved earlier copies standing for the files already changed.

### D3. Limits

A whole picture is made when the folder has at most 20,000 files and 2 GB, and no file over 256 MB.
On the figures above that is under about 10 s the first time and under 0.3 s afterwards. The three
numbers are advanced settings. Counting stops at the first limit passed, so a huge folder costs a
fraction of a second to refuse. Everything in the folder counts and is saved, what Git ignores too:
a plain folder has no reliable list of what does not matter.

All points together take at most 5 GB, and never leave less than 2 GB free on the disk.

While a picture takes more than a second, the chat says "Saving a restore point". Stopping the reply
stops it and keeps nothing of it.

### D4. When no point can be made

A point counts only when everything it should cover was saved. Otherwise there is none, and the chat
says which limit or file, in one sentence:

- "This folder is too big for a restore point (over 20,000 files or 2 GB). Cortex asks before each
  change."
- "There is not enough free space for a restore point. Cortex asks before each change."
- "Cortex could not read <file>, so this request has no restore point."

Cortex then behaves as today. In a Code folder a delete asks every time. In a chat's folder, which
today cannot be changed at all, every change asks. No new rule: the missing point is a `raised`
reason ("no restore point"), which already turns Run into Ask, and for deletes it is the fact
`decide()` already reads.

Sockets, pipes and devices are not saved and are listed with the point; they do not cancel it.

### D5. Going back

Each request's point records the folder before. When the request ends, Cortex records how the files
it covers were left (walk and hashes of what differs). Going back compares, for each path, before,
left and now:

- now as it was left: restore it to before;
- now different from how it was left: the person or another program changed it since. It is listed,
  kept as it is unless the person picks it;
- created by the request and unchanged since: removed;
- changes made by someone else while the request was running cannot be told apart from the
  assistant's. The list shows every path, so they can be unticked.

If the app closed before recording how a request left things, every path that differs is listed as
possibly the person's and nothing is preselected.

Before anything happens a dialog says what will happen: "3 files go back, 2 new files are removed,
1 deleted file returns. 1 file you changed since stays as it is." Cortex first makes a point of the
current state of the listed paths, so going back can be undone. It is refused while a reply or a
command left running by the chat is using the folder.

### D6. Links, open files, no space

- A symbolic link is saved as a link, never followed, and restored as a link. What it points at is
  not saved through it; commands cannot write outside the folder anyway.
- Hard links: restoring replaces the file by a new one, which parts it from its other names. The
  dialog says so for files that have more than one.
- Reading and writing go through `support::folder::Folder`, so a link swapped in place cannot lead
  outside.
- A file that changes while it is being read is read once more; if it changes again there is no
  point (D4).
- A file open in another program is replaced on Linux and macOS, and that program may write its old
  copy back later; on Windows the replacement fails and the file is reported, the others go on.
- No space: space is checked before. A point interrupted by a full disk is removed. Going back
  writes all new contents beside their places first and only then moves them; if writing fails,
  nothing has changed.
- Only the executable and write permissions are restored. Owners and extended attributes are not.

### D7. Data at rest

Objects and point files are written through `cortex_store::at_rest`, so they are sealed when
"Encrypt data on this computer" is on, names of files included, and converted with the rest when the
switch changes. Object names are then keyed hashes, so they do not tell what a file contains. While
the data is locked no point can be read or made (D4). Sealing works on a whole file in memory, hence
the 256 MB limit. Shared blocks cannot be used for sealed copies; with the switch off they may be
used where the disk has them (later optimisation, not in this change).

A temporary chat's points are removed when it closes. A confidential chat keeps points like any
other: they never leave the computer.

### D8. When points go away, and seeing them

- The newest 20 points of a folder in a chat are kept (the number the Code setting already has), none
  older than 30 days, and the oldest go first when the 5 GB are reached. The newest point of a
  request still running is never removed.
- Deleting a chat or project removes its points. Objects no point refers
  to are removed with them.
- The folder box of a chat and the Code panel list the points with date, request and size, with
  "Go back" and "Delete". Settings → Privacy & permissions shows the total and "Delete all restore
  points".

### D9. The card on top (built after D1 to D8)

A chat that wants to change files in its folder calls `request_capability`; the effect is
`Authority`, which has its own card: "To do this, Cortex needs to change files in <folder>. Allow in
this chat / No". The card adds "You can undo what each request changes", or, when the folder is over
the limits, "This folder is too big for a restore point, so Cortex asks before each change".

A yes keeps a grant for that chat and that real folder, read again at each call (automatic-scope,
D5). The added root becomes writable in `turn/scope.rs` and in the command sandbox. The folder's box
says "Can change" instead of "Read only"; choosing it returns to read only from the next call.
`decide()` is unchanged.

## Approval and sandbox

No command gains access by part 1. Part 2 makes one folder writable, after a yes on a card, to the
chat that asked, with commands still isolated (folder-chat-isolation). The model cannot write a
grant, make or delete a point, or go back: those are the app's and the person's.

## Layers

The store and the comparison go in `src/chat/toolkit/folder_points/` (layer toolkit), the hook in
`turn/engine/restore_point.rs` (turn), the commands in `commands/`, `pub(crate)`.

## Risks / Trade-offs

- A person may trust "undo" beyond what it does. The dialog and the card name the folder, and the
  notes say that what was sent or changed elsewhere stays.
- The first request in a mid-sized folder waits some seconds. It is shown, and can be turned off with
  the folder's limit settings, which brings back the questions.
- Copies of the person's files now exist in Cortex's data folder, unsealed when the switch is off.
  The list, the total size and "Delete all" make that visible.
- Size, time and file number can miss a change that preserves all three. It is rare and the same
  trade Git makes.

## Open questions

- Are 20,000 files and 2 GB the right limits for the people this is for? A photo folder passes the
  size limit long before the count.
- Should a Code folder that is a Git repository leave out what Git ignores, to cover larger projects
  at the price of not restoring those files? This design says no.
