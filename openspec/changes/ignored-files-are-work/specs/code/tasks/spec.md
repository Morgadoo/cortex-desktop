## MODIFIED Requirements

### Requirement: Cleanup after a merge never deletes unsaved work
Cleaning up a merged task SHALL archive it as archiving does, keeping uncommitted changes in a snapshot ref first. It SHALL change nothing when its branch has commits that are not merged, or until the user confirms the loss of files of which no copy is kept. Only when everything is merged and no snapshot was needed SHALL it delete the branch, here and on the remote. It SHALL delete the task's restore point refs.

#### Scenario: After a merge
- **WHEN** the user cleans up a task whose branch was merged and whose worktree has nothing uncommitted
- **THEN** the worktree is gone, the branch is deleted here and on the remote, no ref under `refs/cortex/checkpoints/<task>/` is left, and the task is archived

#### Scenario: Uncommitted changes
- **WHEN** the user cleans up a merged task whose worktree has an uncommitted change
- **THEN** a snapshot ref holds the change, the branch is kept, and restoring the task puts the change back

#### Scenario: Commits made after the merge
- **WHEN** the user cleans up a merged task whose branch gained a commit after the merge that is on no remote
- **THEN** nothing is removed or deleted and the user is told one commit is not merged

#### Scenario: Files of which no copy is kept
- **WHEN** the user cleans up a merged task whose worktree holds an ignored `.env` of their own
- **THEN** nothing is removed, and the question names it and says that no copy is kept
