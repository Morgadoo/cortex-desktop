# code/checkpoints Specification

## Purpose

Restore points for a code task, kept as git refs, so the user can go back to an earlier state of the task's worktree or revert a single file or hunk.

## Requirements

### Requirement: A restore point captures a task's worktree without touching its branch
A restore point SHALL be a commit object capturing every file of the code task's worktree that git does not ignore, untracked files included, kept under `refs/cortex/checkpoints/<task_id>/<n>`. Making a point SHALL NOT change the worktree's files, its index, its HEAD or any branch, and the commit SHALL be on no branch. A point whose files equal the newest point's SHALL NOT be made again.

#### Scenario: A point of a worktree with staged, modified and untracked files
- **WHEN** a point is made of a worktree with one file staged, one modified and one untracked
- **THEN** the point holds all three files as they are in the folder, and the index, HEAD and the branch's tip are the same as before

#### Scenario: Nothing changed since the last point
- **WHEN** a point is asked for and the files are the same as in the newest point
- **THEN** no new point is made and the newest point is returned

#### Scenario: Points are not on the branch
- **WHEN** the user lists the branch's commits after points were made
- **THEN** none of the points is among them

### Requirement: A point is made before each agent turn that edits files, and on demand
In a chat linked to an active code task, the app SHALL make a point before the first step of a turn that calls a tool that writes files or runs shell commands, at most once per turn, and SHALL NOT stop the turn when making it fails. The user SHALL be able to make a point at any time from the Alterações panel. A chat outside a code task SHALL get no points.

#### Scenario: The agent edits files
- **WHEN** the agent of a task's chat calls a file-writing tool in a turn
- **THEN** a point labelled with that turn exists, made before the call ran

#### Scenario: A turn that only reads
- **WHEN** a turn only reads files and answers
- **THEN** no point is made for it

#### Scenario: A chat in the main checkout
- **WHEN** the agent edits files in a Code chat whose folder is the repository's main checkout
- **THEN** no point is made and the panel offers no restore points

### Requirement: The Alterações panel lists a task's points
For a chat linked to an active code task, the Alterações panel SHALL offer a "Restore points" mode that lists the task's points, newest first, each with its time and the turn it was made before (or that it was made by hand, or before going back), and SHALL show, for a chosen point, the diff from that point to the files now.

#### Scenario: Two turns of edits
- **WHEN** the agent edited files in two turns and the user opens "Restore points"
- **THEN** two points show, "Before turn 1" and "Before turn 2", with their times

#### Scenario: The diff since a point
- **WHEN** the user chooses the first point
- **THEN** the panel shows every file changed since that point, new untracked files included

### Requirement: "Go back here" restores the worktree to a point and can be undone
"Go back here" SHALL ask for confirmation, then make a point of the current state, then make the worktree's files those of the chosen point: files the point lacks are removed, the others written as the point has them. It SHALL NOT change HEAD, the index, the branch's commits, ignored files, or any other worktree or the main checkout.

#### Scenario: Going back to the first point
- **WHEN** the user goes back to the point made before turn 1 and confirms
- **THEN** the files are as they were before turn 1, a file created in turn 2 is gone, and HEAD and the branch are unchanged

#### Scenario: Undoing the going back
- **WHEN** the user then goes back to the point made just before going back
- **THEN** the files are as they were before the first going back

#### Scenario: Cancelling
- **WHEN** the user cancels the confirmation
- **THEN** nothing changes and no point is made

#### Scenario: The main checkout stays as it was
- **WHEN** the user goes back to a point in a task's worktree
- **THEN** the files, index and HEAD of the repository's main checkout are unchanged

### Requirement: A file or a hunk can be reverted
In each mode of the Alterações panel, the user SHALL be able to revert one file, or one hunk of a file's diff, to the diff's left side: HEAD in "Uncommitted", the task's base in "Branch", the chosen point in "Restore points". Reverting SHALL ask for confirmation and first make a point of the current state. A hunk that is no longer in the file's diff SHALL be refused with a message to refresh, and nothing SHALL change.

#### Scenario: Reverting a file to a point
- **WHEN** the user reverts `app.py` to the first point
- **THEN** `app.py` is as it was in that point and the other files are unchanged

#### Scenario: Reverting a file that the point lacks
- **WHEN** the user reverts a file created after the point
- **THEN** the file is removed

#### Scenario: Reverting one hunk
- **WHEN** a file has two changed hunks and the user reverts the second
- **THEN** the second hunk's lines are as on the left side and the first hunk's changes stay

#### Scenario: A stale hunk
- **WHEN** the file changed after the panel showed it and the user reverts a hunk that is no longer in its diff
- **THEN** nothing changes and the user is told to refresh

### Requirement: Old points are pruned
After a new point is made, the app SHALL keep only the task's newest points up to the number set in Settings → Tools and access ("Restore points kept per task", 20 by default), and SHALL delete the older refs.

#### Scenario: Keeping the newest
- **WHEN** the setting is 10 and an eleventh point is made
- **THEN** the oldest point is gone and the ten newest remain
