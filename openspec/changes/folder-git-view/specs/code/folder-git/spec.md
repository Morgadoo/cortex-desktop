## ADDED Requirements

### Requirement: Git sees the repository and nothing else
On Linux, where bubblewrap works, a Git command of the app that opens files of a folder SHALL see the files of that repository, the system's programs and the repository's Git folder, and no other file of the computer. It SHALL have no network and nothing of the app's environment. A command that only reads files SHALL NOT be able to change them, and none SHALL be able to change the repository's settings or hooks.

#### Scenario: Files change while a restore point is made
- **WHEN** a command moves and replaces folders of a task while the app makes restore points and goes back to them
- **THEN** every point holds only files of the task, and no file outside the task's folder is read into it or written

#### Scenario: Looking for the Git folder
- **WHEN** a name in the folder leads to where the repository's Git folder is
- **THEN** a Git command that opens files finds nothing there

### Requirement: Git works in the folder it was prepared for
Where bubblewrap can mount a folder that is open, the view SHALL show the repository's files and Git folder that the app had open when it prepared the command, whatever has their names by then. Elsewhere it SHALL show them by their paths.

#### Scenario: A project gets another name
- **WHEN** a project gets another name just before Git writes files into it, and another folder gets the project's name
- **THEN** Git writes into the project, and the other folder does not change

### Requirement: Git outside the view opens no file of the folder
A Git command that the app runs without the view SHALL open no file of the folder. Where it compares or merges commits, the attributes of the files SHALL come from a commit.

#### Scenario: Two commits are compared or merged
- **WHEN** the app shows what a branch committed, or merges the branch on this computer
- **THEN** Git opens no file of the folder to know the changes and how the files merge

### Requirement: Every kind of repository keeps working
Showing changes, making restore points, going back, reverting and committing SHALL give the same result as Git without the view in a main checkout, a linked worktree, a repository with submodules, a sparse checkout, a repository that borrows objects from another and one without a commit. The person's own list of ignored files SHALL count, and another repository inside the folder SHALL stay out.

#### Scenario: A restore point in a repository with a submodule
- **WHEN** a restore point is made in a repository with a submodule that is checked out
- **THEN** the point has the submodule at its commit and every other file as it is in the folder

### Requirement: A submodule is stored as its commit
In a restore point, the app SHALL store of a submodule the commit it is at, without reading its files or using its settings. The commit button SHALL leave a submodule as the person staged it, or did not.

#### Scenario: A submodule with settings of its own
- **WHEN** a submodule's own settings name a filter and the app makes a restore point of the folder around it
- **THEN** the point has the submodule at its commit, and the filter does not run

### Requirement: A change to a submodule is shown
Changes, between restore points, on a branch and not yet committed, and the drafted description of a pull request SHALL list a submodule that moved to another commit, was added or was removed, with where it pointed and points, from those commits alone. Files that took the place of a submodule SHALL be shown once.

#### Scenario: A submodule is removed
- **WHEN** a person removes a submodule, staged or not, and opens Changes before committing
- **THEN** the submodule is listed as deleted, with the commit it pointed at

#### Scenario: A pull request that moves a submodule
- **WHEN** a pull request is drafted for a branch that moved a submodule
- **THEN** its description lists the submodule among the files, marked as one

### Requirement: A commit is the person's own
The commit button SHALL commit what was staged, with the person's identity and signature, and SHALL NOT open files of the folder to do so.

#### Scenario: Signed commits
- **WHEN** the person's Git signs commits and they commit from the Changes panel
- **THEN** the commit is signed with their key

#### Scenario: A file changes after it was staged
- **WHEN** a file is changed again just after the app staged it
- **THEN** the commit has the file as it was staged, and the panel shows the later change

### Requirement: A push sends the Git LFS files without opening the folder
Before a push, the files that Git LFS keeps SHALL be sent from the repository's Git folder, with the person's credentials, and no file of the folder SHALL be opened for it. The server SHALL be the one that the settings name as they are staged or committed.

#### Scenario: Settings that are not staged
- **WHEN** `.lfsconfig` was edited to name another server, the edit is not staged, and the app pushes
- **THEN** the files go to the server that is committed

### Requirement: A new task's copies come from the checkout
What a new task gets from the main checkout SHALL be read from that checkout only, also when its folders are moved or replaced meanwhile. A copy that cannot be made whole SHALL be left out.

#### Scenario: The dependencies change while they are copied
- **WHEN** a folder in `node_modules` is replaced by a link while a task is being created
- **THEN** the task has no `node_modules`, and nothing the link leads to is copied

### Requirement: A filter does its part or nothing is stored
The filters of the person's own Git settings SHALL run in the same view. When one fails, the command SHALL fail before a file is stored without it or any file of the folder is written, and the message SHALL say how to let Git use the whole computer for that repository.

#### Scenario: A filter that needs a key
- **WHEN** a filter of the person reads a key in their home folder and the app makes a restore point
- **THEN** no point is made, and the message has the command that sets `cortex.unconfined` for the repository

#### Scenario: A filter that is not installed
- **WHEN** the person's settings name a filter whose program is not on this computer, and do not say it is required
- **THEN** the file is taken as it is, as Git does

### Requirement: Only the person lets Git use the whole computer
`cortex.unconfined` SHALL count only in the person's own Git settings or the computer's, for the repository whose path it names. A repository that has its files, or parts of its Git folder, in another place SHALL be refused with a message that says so and names that setting.

#### Scenario: The repository names itself
- **WHEN** a repository's own settings have `cortex.unconfined`
- **THEN** its Git commands still see only the repository

### Requirement: Without bubblewrap the app says so
Where bubblewrap does not work, these commands SHALL run as the person's Git does. When the folder's commands run in a container there, the first result in that folder SHALL say that the app's own Git runs directly on the computer.

#### Scenario: Podman without bubblewrap
- **WHEN** a command of a task runs in a container on a computer without bubblewrap
- **THEN** its result says once that restore points, changes and commits run directly on this computer
