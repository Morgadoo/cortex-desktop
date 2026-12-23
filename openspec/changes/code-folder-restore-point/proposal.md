## Why

Phase R13, plan row R13.8a3, split from R13.8a (review of 19/12, section 5, points 14 and 15).

Only a code task can be put back: its restore points are Git commits of its own worktree. A Code
folder that is not a task has none, so a delete there asks every time and a mistaken edit stays. A
folder added to a chat is read only, because nothing could undo what was changed in it. A person who
asks a chat to "rename these files and fix the dates" gets an explanation instead of the work.

## What Changes

1. Cortex keeps restore points of a folder that is not a task's worktree: a Code folder, or a folder
   added to a chat. The copies are in Cortex's data folder, never in the person's folder, and need no
   Git.
2. Before the first change of each request, Cortex saves what going back needs. When a command or a
   program may run, that is a whole picture of the folder, within limits. When only the file tool can
   write, it is each file just before the tool changes it.
3. Going back shows what it will do first, leaves what changed since unless the person chooses
   otherwise, and can itself be undone.
4. A request that has no restore point says so, and Cortex asks as it does today.
5. A chat can then be allowed to change files in its folder. One card, through the existing
   `request_capability`, gives the permission to that chat and that folder; the folder's box says
   "Can change" and takes it back. This part is built after the restore point.

## Capabilities

### New Capabilities
- `folder-restore-points`: saving and putting back a folder that is not a Git worktree, and letting
  a chat change its folder once that is possible.

### Modified Capabilities
None.

## Impact

`turn/engine/restore_point.rs`, a new module in the chat engine's toolkit, the restore point list the
Code panel already has, the folder box of a chat, Settings (Privacy & permissions). Data at rest: new
files under the settings folder, sealed as the switch says. No new dependency, no network
destination, no new rule in `decide()`.

## Out of scope

- Code tasks, which keep their Git restore points.
- Anything outside the folder, and anything that left the computer.
- Backup: points are short-lived, are not exported or synced, and are deleted with their chat.
- macOS and Windows specifics beyond what is named in the design (development is Linux only for now).
