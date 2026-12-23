## MODIFIED Requirements

### Requirement: Removing a worktree never loses work silently
"Remover worktree" SHALL delete the worktree's folder, prune it from git and keep the branch with its commits. With uncommitted changes, commits that no remote has, or files of which no copy is kept, it SHALL NOT remove anything until the user confirms a warning that names what is at risk; it SHALL then first keep the uncommitted changes in a snapshot commit under `refs/cortex/archive/`.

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

## ADDED Requirements

### Requirement: What no copy is kept of is named before it is deleted
Before a task's folder is deleted, Cortex SHALL name the first few of its files that no snapshot holds and say how many more there are: ignored files that no tool made and that differ from the main checkout's, repositories inside it, and what cannot be read. It SHALL NOT put them in a commit or a ref. When git cannot list the folder, it SHALL stay. When nobody is there to answer, it SHALL stay.

#### Scenario: The person's own ignored file
- **WHEN** the folder holds only an ignored `.env` that the main checkout does not have
- **THEN** nothing is removed, and the question names `.env` and says that no copy is kept

#### Scenario: The same file in the main checkout
- **WHEN** the ignored `.env` is the same, byte for byte, as the main checkout's
- **THEN** the folder goes without a question about it

#### Scenario: What tools make
- **WHEN** the only ignored paths are `node_modules` and a `target` beside a `Cargo.toml`
- **THEN** the folder goes without a question about them

#### Scenario: A folder of the person's with an ordinary name
- **WHEN** an ignored `target` has nothing beside it that says a tool makes it
- **THEN** the question names it

#### Scenario: A repository inside the folder
- **WHEN** the folder holds a repository that git does not know
- **THEN** the question names it among what no copy is kept of, not among what the snapshot keeps
