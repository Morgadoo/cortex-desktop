# Spec Delta: code/worktrees

## Purpose

Defines what a Code chat that works in a git worktree remembers about it, how the user reviews the branch's work, and how the worktree is removed without losing work.

## ADDED Requirements

### Requirement: A worktree chat records its repository, branch and base
When a new Code chat starts in a folder that is a linked git worktree, the backend SHALL record in the conversation the main repository's folder, the branch and the base commit, working them out from git rather than from values the page sends. A chat in a repository's main checkout SHALL get no such record.

#### Scenario: A chat creates a worktree
- **WHEN** the user starts a Code chat with "In a new worktree, on its own branch" on
- **THEN** the conversation records the repository it came from, the new branch, and the repository's HEAD commit at that moment as the base

#### Scenario: A chat uses an existing worktree
- **WHEN** the user starts a Code chat in a folder that is already a worktree of an approved repository
- **THEN** the conversation records that repository, the worktree's branch, and the commit where the branch diverged from the repository's current branch

#### Scenario: A chat in the main checkout
- **WHEN** the user starts a Code chat in the repository's own folder
- **THEN** the conversation records no worktree and the Alterações panel offers no Ramo mode

### Requirement: Ramo mode shows the branch's committed work
The Alterações panel of a chat with a recorded worktree SHALL offer, beside the uncommitted view, a Ramo (Branch) mode that shows the files and diff of `<base>...HEAD`.

#### Scenario: Work committed on the branch
- **WHEN** the model commits a change on the worktree's branch and the user opens Alterações in Ramo mode
- **THEN** the panel lists the committed files with their diff, while the uncommitted view shows no changes

#### Scenario: Nothing committed yet
- **WHEN** the branch has no commits since its base and the user opens Ramo mode
- **THEN** the panel says there are no commits on this branch yet

### Requirement: Removing a worktree never loses work silently
"Remover worktree" SHALL delete the worktree's folder and prune it from git, and SHALL keep the branch and every commit on it. When the worktree has uncommitted changes or commits that no remote has, it SHALL NOT remove anything until the user confirms a warning that names what is at risk; after that confirmation it SHALL keep the uncommitted changes in a snapshot commit under `refs/cortex/archive/` before removing.

#### Scenario: Clean worktree
- **WHEN** the user removes a worktree with no uncommitted changes and every branch commit pushed
- **THEN** the folder is gone, `git worktree list` no longer shows it, and the branch still exists

#### Scenario: Uncommitted changes
- **WHEN** the user removes a worktree with uncommitted changes
- **THEN** nothing is removed and the page warns how many files have uncommitted changes

#### Scenario: Commits not pushed
- **WHEN** the user removes a worktree whose branch has commits no remote has
- **THEN** nothing is removed and the page warns how many commits are not pushed

#### Scenario: Removal after the warning
- **WHEN** the user confirms the warning
- **THEN** the uncommitted changes are kept in a commit under `refs/cortex/archive/`, the folder is removed and pruned, and the branch keeps its commits

#### Scenario: The main checkout is never removed
- **WHEN** a worktree is removed, or a removal names the repository's main checkout
- **THEN** the main checkout's files, including its own uncommitted changes, are untouched, and a removal naming the main checkout is refused

### Requirement: A chat whose worktree was removed stays readable
After its worktree is removed, the chat SHALL keep its history and its record (marked removed), SHALL get no access to the missing folder, and SHALL no longer offer Alterações, Terminal or "Remover worktree".

#### Scenario: Opening the chat afterwards
- **WHEN** the user opens a chat whose worktree was removed
- **THEN** its messages show as before and the header has no Alterações or Terminal button
