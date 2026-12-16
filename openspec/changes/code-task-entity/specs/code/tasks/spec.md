# Spec Delta: code/tasks

## Purpose

Defines the Código pillar's repositories and code tasks: what they record, how a task is created, archived and restored, where its worktree lives, and the list that shows them.

## ADDED Requirements

### Requirement: Repositories are added by the user
The backend SHALL keep a list of repositories, each with its main checkout's folder, name, default branch and remote. It SHALL add a repository only from a folder inside one the user approved for Code work or chose in the folder picker, SHALL refuse a folder that is not a git repository's main checkout, and SHALL return the existing record when the same repository is added again.

#### Scenario: Adding an approved folder
- **WHEN** the user adds a git repository that is an approved Code folder
- **THEN** it is listed with its name, default branch and remote

#### Scenario: Adding a folder that was never approved
- **WHEN** a repository is added from a folder that is neither approved nor chosen in the picker
- **THEN** nothing is added and the user sees an error

#### Scenario: Adding a worktree as a repository
- **WHEN** the folder given is a linked worktree of another repository
- **THEN** nothing is added and the user sees an error

### Requirement: Removing a repository never touches its work
Removing a repository SHALL be refused while it has active tasks. Otherwise it SHALL forget the repository and its archived tasks, and SHALL leave the repository's files, branches and commits as they were.

#### Scenario: Repository with active tasks
- **WHEN** the user removes a repository that has two active tasks
- **THEN** it is not removed and the page says that two tasks are still active

#### Scenario: Repository with only archived tasks
- **WHEN** the user removes a repository whose tasks are all archived
- **THEN** it leaves the list, and its folder and the archived tasks' branches are unchanged

### Requirement: Creating a task is one backend command
Creating a task SHALL be a single backend command that takes a repository and a title and makes the branch, the worktree and the task's conversation, with the worktree as that conversation's Code folder. The page SHALL NOT name a folder, branch or permission, and the list of folders open to every chat SHALL be unchanged.

#### Scenario: A new task
- **WHEN** the user creates a task "Add a login page" in a repository
- **THEN** a branch `cortex/add-a-login-page` exists, starting at the default branch's tip, with a worktree on it, and the task's conversation can read, write and run commands in that worktree

#### Scenario: Two tasks in one repository
- **WHEN** the user creates two tasks in the same repository and a file is changed in the first task's worktree
- **THEN** each task has its own branch and folder, the second task's folder does not have the change, and the second task's chat cannot reach the first task's folder

#### Scenario: Repository no longer approved
- **WHEN** a task is created in a repository whose folder is no longer an approved Code folder
- **THEN** nothing is created and the user sees an error

### Requirement: Task worktrees live in the app's own folder
A task's worktree SHALL be made in a folder the app owns, under its local data folder, and not inside or beside the repository. The file tools SHALL reach a task's worktree from that task's chat, while the rest of the app's own folders stay out of reach.

#### Scenario: Where the worktree is
- **WHEN** a task is created
- **THEN** its worktree is under the app's `worktrees` folder, and the repository's folder and its parent gain no new folder

#### Scenario: The app's data stays protected
- **WHEN** a task's chat asks to read a file in the app's settings folder, directly or through a symbolic link in its worktree
- **THEN** the call is refused

### Requirement: Archiving a task keeps its branch, and restoring brings it back
Archiving a task SHALL remove its worktree with the same protection as "Remove worktree" (a warning that names unsaved work, and a snapshot of uncommitted changes once confirmed) and SHALL keep its branch and commits. Restoring an archived task SHALL recreate its worktree from the branch, with the uncommitted changes kept at archive time, and make it the task's chat folder again.

#### Scenario: Archive and restore
- **WHEN** the user archives a task whose worktree has a committed and an uncommitted change, confirms the warning, and later restores it
- **THEN** after archiving the folder is gone and the branch keeps the commit; after restoring the folder is back on the branch with the uncommitted change in place, and the task's chat can work in it again

#### Scenario: Worktree deleted by hand
- **WHEN** the user archives a task whose worktree folder no longer exists
- **THEN** the task is archived and git no longer lists the worktree

#### Scenario: Branch deleted
- **WHEN** the user restores a task whose branch was deleted
- **THEN** nothing is created and the user sees an error

### Requirement: The Code home lists repositories and their tasks
The Code pillar's home SHALL list the added repositories with their active tasks, and their archived tasks folded away, and SHALL offer to add a repository, create a task, open a task's chat, archive, restore and remove a repository.

#### Scenario: Two tasks listed
- **WHEN** the user adds a repository and creates two tasks in it from the Code home
- **THEN** both tasks are listed under the repository with their branches, and clicking one opens its chat
