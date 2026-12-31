## ADDED Requirements

### Requirement: The app's own Git starts only the person's programs
When the app runs Git itself, a program that only the repository's settings name SHALL NOT start. The person's own programs, from their Git settings or environment, SHALL go on working and SHALL come before one that the repository names. The app SHALL decide this from the settings of the repository that Git then uses, and reading them SHALL have a limit.

#### Scenario: Both name an ssh program
- **WHEN** the person's settings name an `ssh` program and the repository's name `ssh` with a key
- **THEN** the app's Git starts the person's

#### Scenario: Both name a signing program
- **WHEN** the person names a program under `gpg.program`, and the repository names `gpg` under that name or `gpg.openpgp.program`
- **THEN** a commit is signed with the person's

#### Scenario: Both name a proxy
- **WHEN** the person has a `git://` proxy for one host, and the repository names one
- **THEN** the person's is used for their host, and the repository's for none

#### Scenario: Settings that never end
- **WHEN** the repository's settings include a pipe that nobody writes to, and the app runs any Git command there, also `rev-parse`
- **THEN** Git is not started, within a limit, and the reason says so
- **AND** nothing that read them is left, also when the app ended meanwhile

#### Scenario: The Git folder of a submodule
- **WHEN** the app asks Git about the Git folder of a submodule
- **THEN** which programs may start is decided from that repository's settings
