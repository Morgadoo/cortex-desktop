## ADDED Requirements

### Requirement: The app's own Git starts only the person's programs
When the app runs Git itself, a program that only the repository's settings name SHALL NOT start. The person's own programs, from their Git settings or environment, SHALL come before one that the repository names. The app SHALL decide this from the settings of the repository that Git then uses.

#### Scenario: Both name an ssh program
- **WHEN** the person's settings name an `ssh` program and the repository's name `ssh` with a key
- **THEN** the app's Git starts the person's

#### Scenario: Both name a signing program
- **WHEN** the person names a program under `gpg.program`, and the repository names `gpg` under that name or `gpg.openpgp.program`
- **THEN** a commit is signed with the person's

#### Scenario: The person's own filter for Git LFS
- **WHEN** the person's settings have their own command for Git LFS, the repository has the usual one, and a push holds such files
- **THEN** the files and the branch are sent

#### Scenario: The Git folder of a submodule
- **WHEN** the app asks Git about the Git folder of a submodule
- **THEN** which programs may start is decided from that repository's settings

### Requirement: A repository's address reaches only the usual transports
The app's own Git SHALL reach an address over `https`, `http`, `ssh`, `git` or a folder on this computer, and over another transport only when the person's own settings allow it. Where Git would take the repository's program for a transport before the person's, the app SHALL refuse that transport.

#### Scenario: An address names a helper
- **WHEN** a remote's address is `x::address` or `x://address`, a program `git-remote-x` exists, and only the repository's settings allow it
- **THEN** the helper does not start
- **AND** it does when the person's own settings allow it

#### Scenario: Both name a proxy
- **WHEN** the person has a `git://` proxy for one host, and the repository names one
- **THEN** a `git://` address is refused, and the repository's proxy does not start

#### Scenario: The program for the other side comes with the command
- **WHEN** the repository names `uploadpack` for a remote on this computer, and the person's value comes after it
- **THEN** that remote is refused

### Requirement: Reading a repository's settings has a limit
The app SHALL read the settings within a limit, and SHALL NOT start Git when that fails. On Linux with `timeout`, what reads them SHALL end within the limit also when the app ended first. The first version is for Linux only, so this is not promised for other systems.

#### Scenario: Settings that never end
- **WHEN** the repository's settings include a pipe that nobody writes to, and the app runs any Git command there, also `rev-parse`
- **THEN** Git is not started, within a limit, and the reason says so
- **AND** nothing that read them is left after the limit, on Linux with `timeout` also when the app ended meanwhile

#### Scenario: A computer without `timeout`
- **WHEN** there is no program `timeout`
- **THEN** Git runs as usual, and the app itself ends a reading that takes too long
