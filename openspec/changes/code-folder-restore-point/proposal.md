## Why

Phase R13, plan row R13.8a3, split from R13.8a (review of 19/12, section 5, points 14 and 15).

Only a code task can be put back: its restore points are Git commits of its own worktree. A Code
folder that is not a task has none, so a delete there asks every time and a mistaken edit stays. A
folder added to a chat is read only, because nothing could undo what was changed in it. A person who
asks a chat to "rename these 500 photos" gets an explanation instead of the work.

## What Changes

1. Cortex keeps restore points of a folder that is not a task's worktree: a Code folder, or a folder
   added to a chat. The copies are in Cortex's data folder, never in the person's folder.
2. The file tool gains moving and deleting files. Each change it makes is saved first, in a folder
   of any size; a move is recorded as a move, with no copy.
3. Before the first command or program that is not known to only read, Cortex takes a picture of the
   whole folder, within limits.
4. Going back to a point undoes that request and the later ones of the same chat, shows what it will
   do first, leaves what the person or another chat changed unless picked, and can itself be undone.
5. A chat can then be allowed to change files in its folder, by one card through the existing
   `request_capability`. In a folder over the limits the file tool still works without cards; only a
   command or a program asks. The folder's box says "Can change" and takes the permission back.
   This part is built after the restore points.
6. The plan row R13.8a3 now covers a chat's folder and the card.

## Capabilities

### New Capabilities
- `folder-restore-points`: saving and putting back a folder that is not a task's worktree, and
  letting a chat change its folder once that is possible.

### Modified Capabilities
None.

## Impact

`turn/engine/restore_point.rs`, `turn/tools/facts.rs`, a new module in the chat engine's toolkit,
the file connector (two operations), the restore point list the Code panel already has, the folder
box of a chat, Settings (Privacy & permissions). New files under the settings folder, sealed as the
switch says. No new dependency, no network destination, no new rule in `decide()`.

## Out of scope

- Code tasks, which keep their Git restore points.
- Anything outside the folder, and anything that left the computer.
- What the tools of connected services and of servers added by hand change. They keep their own
  cards.
- Moving or deleting whole folders with the file tool.
- Backup: points are short-lived and are deleted with their chat.
- macOS and Windows specifics beyond what the design names (development is Linux only for now).
