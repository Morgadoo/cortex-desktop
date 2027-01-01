## ADDED Requirements

### Requirement: Package caches belong to one project
The package caches and build output that an isolated command can write SHALL belong to its repository, or to its folder where there is no repository. A command SHALL NOT read or write those of another project. The cache that was shared by all tasks SHALL NOT be mounted, and nothing SHALL be imported from it.

#### Scenario: Two projects
- **WHEN** a command of one project changes a file in its npm, pip, uv or Cargo cache
- **THEN** a command of another project does not see the change

#### Scenario: Two tasks of one repository
- **WHEN** a second task of the same repository needs a package that the first one installed
- **THEN** it finds it without a new download

#### Scenario: Another folder with the name of a project
- **WHEN** a project's folder is moved away and another folder gets its name, or a link leads to it, or its `.git` file names a repository that does not name it back
- **THEN** its commands do not get that project's caches

#### Scenario: A folder with the caches in it
- **WHEN** a chat's folder contains the folder with every project's caches, or is inside it
- **THEN** no isolated command runs there, and the result names that folder and says why

#### Scenario: A folder beside the caches
- **WHEN** a task's folder is in Cortex's own cache folder, beside the one with every project's caches
- **THEN** its commands run isolated, with that project's caches

#### Scenario: The old shared cache
- **WHEN** the app starts with a profile from before, no other Cortex is open and no isolated command uses the old folder or volume
- **THEN** both are removed

#### Scenario: A new profile
- **WHEN** the app starts with a profile that never had the shared cache
- **THEN** the volume, which another profile may still use, stays

#### Scenario: An older Cortex is open
- **WHEN** the app starts while another Cortex is open, or a command still uses the old folder or volume
- **THEN** what is used stays, and a later start tries again

### Requirement: Caches that nobody uses are removed
The caches of a project that no command used for 90 days SHALL be removed when the app starts. Those that a running command uses SHALL stay.

#### Scenario: A project nobody opened for months
- **WHEN** the app starts and the last command of a project was 91 days ago
- **THEN** its caches are gone, and the next command starts with empty ones

### Requirement: Installing packages needs no network
A failed install SHALL say what the store refused and what to do, and SHALL NOT suggest leaving the isolation when the store refused the package as malicious.

#### Scenario: A refused package
- **WHEN** a command fails because its package was reported as malicious
- **THEN** the result names the package and the report, and does not suggest `on_computer`
