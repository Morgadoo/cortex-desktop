# code/task-artifacts Specification

## Purpose

How the artifacts made in a code task's chat record their task and repository, show that origin in the gallery and the task, and can be copied safely into the task's worktree.

## Requirements

### Requirement: A task lists its deliverables
The Alterações panel of a code task's chat SHALL offer the task's deliverables: the artifacts whose origin names that task, newest change first, with their count, each with its type and title, a way to open it in the artifact panel, and "Copy to repository" for the types that have a file to copy. With none, it SHALL say that the task has no deliverables yet.

#### Scenario: A diagram made in the task
- **WHEN** the assistant made a diagram in a task's chat and the user opens that chat's Alterações panel
- **THEN** "Deliverables (1)" lists the diagram, with Open and "Copy to repository"

#### Scenario: Another task's artifact
- **WHEN** an artifact was made in another task's chat
- **THEN** it is not among this task's deliverables

### Requirement: Copying an artifact writes its file into the task's worktree
"Copy to repository" SHALL write the artifact's current version as the one file its export gives into the worktree of the task the artifact came from, at a path relative to the worktree that the person confirms, creating missing folders. Only the person's action SHALL copy: no tool of the model does. It SHALL be refused when the task is archived or gone, and an existing file SHALL be replaced only after the person confirms it.

#### Scenario: Copying a diagram
- **WHEN** the user chooses "Copy to repository" on a task's diagram and confirms `docs/architecture.mmd`
- **THEN** the worktree has `docs/architecture.mmd` holding the diagram's Mermaid source
- **AND** the main checkout is unchanged

#### Scenario: The file each type gives
- **WHEN** the user copies a document, a presentation, a diagram, a code file, an image, a sheet or a one-file app
- **THEN** the file is the Markdown, the Markdown, the Mermaid source, the code file, the image file, the first sheet as CSV or the HTML page, respectively
- **AND** the proposed path is `docs/<title>.<extension>`

#### Scenario: The file exists
- **WHEN** the path names a file that exists in the worktree
- **THEN** nothing is written until the user confirms replacing it

#### Scenario: An archived task
- **WHEN** the artifact's task is archived
- **THEN** the copy is refused and nothing is written

### Requirement: The copy never leaves the worktree
The path SHALL be refused, and nothing written, when it is empty or absolute, has a `.` or `..` segment, has a part that is a symbolic link or a file where a folder is needed, names a folder, has a part named `.git` (in any letter case), or has a character or name that Windows forbids. No symbolic link SHALL be followed, including at the file itself.

#### Scenario: Climbing out
- **WHEN** the path is `../outside.md`
- **THEN** the copy is refused and no file is written outside the worktree

#### Scenario: An absolute path
- **WHEN** the path is `/tmp/outside.md`
- **THEN** the copy is refused

#### Scenario: A symbolic link on the way
- **WHEN** the worktree's `docs` is a symbolic link to a folder outside it and the path is `docs/plan.md`
- **THEN** the copy is refused and nothing is written in the linked folder

#### Scenario: Git's own folder
- **WHEN** the path is `.git/hooks/pre-commit` or `src/.GIT/config`
- **THEN** the copy is refused

### Requirement: The copied file shows in Alterações
After a copy, the file SHALL show as an uncommitted change of the task: when the copy was made from the Alterações panel, the panel SHALL reload on its Uncommitted view with the copied file selected; when made from the gallery, the task's Alterações panel SHALL open on it.

#### Scenario: A new file in the repository
- **WHEN** a diagram is copied to `docs/architecture.mmd` in a task whose worktree had no changes
- **THEN** the Alterações panel lists `docs/architecture.mmd` as untracked and nothing is committed
