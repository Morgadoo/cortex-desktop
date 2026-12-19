## ADDED Requirements

### Requirement: Offline task builds and commits
Linux Bubblewrap task commands SHALL support Git status, diff and commits on the task branch and use installed tools read-only without exposing personal home files, granting network access or allowing writes to other branches.

#### Scenario: Headless verification
- **WHEN** a headless task builds a Cargo project and commits a tested change
- **THEN** its commit remains on a named cortex branch and the checkout is unchanged

#### Scenario: Private home
- **WHEN** a task uses a tool from a supported home installation
- **THEN** the binary is read-only and credentials and unrelated directories remain hidden

### Requirement: Independent dependency copies
Task creation SHALL seed ignored node_modules and Python environments by default on Linux, using independent copies when clones are unavailable, unless disabled for the repository.

#### Scenario: Different filesystems
- **WHEN** a command edits a copied dependency in a new task
- **THEN** the source copy stays unchanged

#### Scenario: Disabled
- **WHEN** the user disables copying in advanced repository options
- **THEN** new tasks skip dependency seeding
