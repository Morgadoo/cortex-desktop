## ADDED Requirements

### Requirement: Offline task builds and commits
Linux Bubblewrap task commands SHALL support Git status, diff and commits on the task branch and use installed tools read-only without exposing personal home files, granting network access or allowing writes to other branches.

#### Scenario: Headless verification
- **WHEN** a headless task builds a Cargo project and commits a tested change
- **THEN** the report includes its commits, the checkout is unchanged and only `--keep` retains the branch and worktree

#### Scenario: Untrusted Git state
- **WHEN** a command changes Git metadata
- **THEN** the host verifies objects, connectivity, fast-forward ancestry and gitlinks before publishing the task branch and creates its own index

#### Scenario: Unsupported repository layout
- **WHEN** private Git preparation fails
- **THEN** the command runs without task Git and the task receives one notice

#### Scenario: Review integrity
- **WHEN** a task changes attributes, gitlinks or adds generated or base-ignored files
- **THEN** publication fails, and host review and staging use trusted attributes without external diff or text conversion

#### Scenario: Background writers and private Git storage
- **WHEN** the app counts or displays changes
- **THEN** background jobs keep running and the panel notes when they will stop
- **WHEN** the user commits, opens a PR, pushes or merges
- **THEN** the app waits for task jobs to stop, aborts on timeout and never stages nested repositories as gitlinks
- **AND** command-local Git storage is bounded in the app cache and uses the host identity unless the command overrides it

#### Scenario: Private home
- **WHEN** a task uses a tool from a supported home installation
- **THEN** the binary is read-only and credentials and unrelated directories remain hidden

#### Scenario: Restoring one hunk
- **WHEN** a task supplies attributes selecting a configured filter
- **THEN** restoring a hunk applies the patch to a temporary index, leaves the real index unchanged and ignores the task's and user's attribute files

#### Scenario: Linux CI
- **WHEN** the Rust CI job cannot run Bubblewrap with user namespaces
- **THEN** the required sandbox tests fail instead of skipping silently

### Requirement: Independent dependency copies
Task creation SHALL seed ignored node_modules and Python environments by default on Linux, using independent copies when clones are unavailable, unless disabled for the repository.

#### Scenario: Different filesystems
- **WHEN** a command edits a copied dependency in a new task
- **THEN** the source copy stays unchanged

#### Scenario: Private exclusions
- **WHEN** a dependency contains a file excluded by the repository's private rules or the user's global rules
- **THEN** the task skips that dependency folder and foreground Git commands respect both sets of exclusions

#### Scenario: Disabled
- **WHEN** the user disables copying in advanced repository options
- **THEN** new tasks skip dependency seeding
