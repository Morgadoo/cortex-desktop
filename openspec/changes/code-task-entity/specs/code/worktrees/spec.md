# Spec Delta: code/worktrees

## MODIFIED Requirements

### Requirement: A worktree chat records its repository, branch and base
When a new Code chat starts in a folder that is a linked git worktree, the backend SHALL record the main repository's folder, the branch and the base commit in the code task the conversation is linked to (the worktree's existing task, or a new one), working them out from git rather than from values the page sends. A chat in a repository's main checkout SHALL get no such record.

#### Scenario: A chat creates a worktree
- **WHEN** the user starts a Code chat with "In a new worktree, on its own branch" on
- **THEN** the conversation is linked to a new code task that records the repository it came from, the new branch, and the commit the branch started at as the base

#### Scenario: A chat uses an existing worktree
- **WHEN** the user starts a Code chat in a folder that is already a worktree of an approved repository
- **THEN** the conversation is linked to a code task that records that repository, the worktree's branch, and the commit where the branch diverged from the repository's current branch

#### Scenario: A chat in the main checkout
- **WHEN** the user starts a Code chat in the repository's own folder
- **THEN** the conversation is linked to no code task and the Alterações panel offers no Ramo mode

### Requirement: A chat whose worktree was removed stays readable
After its task is archived and the worktree removed, the chat SHALL keep its history and its link to the task, SHALL get no access to the missing folder, and SHALL no longer offer Alterações, Terminal or archiving until the task is restored.

#### Scenario: Opening the chat afterwards
- **WHEN** the user opens a chat whose task was archived
- **THEN** its messages show as before and the header has no Alterações or Terminal button
