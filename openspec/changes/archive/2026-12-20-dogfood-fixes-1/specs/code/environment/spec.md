## ADDED Requirements

### Requirement: A new worktree gets the checkout's build folders as clones
When a code task's worktree is made or restored, the app SHALL clone the main checkout's git-ignored `node_modules`, `target` and `.venv` folders, at its top and one level down, into the worktree where it lacks them, sharing blocks with the originals. Where the file system cannot clone, it SHALL copy nothing and leave no partial copy. It SHALL never replace a folder git tracks.

#### Scenario: A Btrfs or APFS disk
- **WHEN** the user creates a task in a repository whose checkout has an ignored `node_modules`
- **THEN** the task's worktree has the same `node_modules` at once, without using more disk

#### Scenario: A file system that cannot clone
- **WHEN** the checkout is on a file system without reflinks
- **THEN** nothing is copied, and the repository's setup from `cortex.json` remains the way to install dependencies

#### Scenario: A tracked folder
- **WHEN** a folder named `target` is tracked by git
- **THEN** the worktree's own copy from git stays as it is
