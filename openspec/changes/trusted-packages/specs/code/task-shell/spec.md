## ADDED Requirements

### Requirement: Package caches belong to one project
The package caches and build output that an isolated command can write SHALL belong to its repository, or to its folder where there is no repository. A command SHALL NOT read or write those of another project. The cache that was shared by all tasks SHALL NOT be mounted, and nothing SHALL be imported from it.

#### Scenario: Two projects
- **WHEN** a command of one project changes a file in its npm, pip, uv or Cargo cache
- **THEN** a command of another project does not see the change

#### Scenario: Two tasks of one repository
- **WHEN** a second task of the same repository needs a package that the first one installed
- **THEN** it finds it without a new download

#### Scenario: The old shared cache
- **WHEN** the app first starts with per-project caches and no isolated command is running
- **THEN** the old folder and volume are removed, and packages come from the store when needed

### Requirement: Installing packages needs no network
A failed install SHALL say what the store refused and what to do, and SHALL NOT suggest leaving the isolation when the store refused the package as malicious.

#### Scenario: A refused package
- **WHEN** a command fails because its package was reported as malicious
- **THEN** the result names the package and the report, and does not suggest `on_computer`
