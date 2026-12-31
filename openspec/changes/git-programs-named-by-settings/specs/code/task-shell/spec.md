## ADDED Requirements

### Requirement: The app's own Git starts only the person's programs
When the app runs Git itself, a program that only the repository's settings name SHALL NOT start. The person's own programs, from their Git settings or environment, SHALL come before one that the repository names. The app SHALL decide this from the settings of the repository, the branch and the folders that Git then uses.

#### Scenario: Both name an ssh program
- **WHEN** the person's settings name an `ssh` program and the repository's name `ssh` with a key
- **THEN** the app's Git starts the person's

#### Scenario: Both name a signing program
- **WHEN** the person names a program under `gpg.program`, and the repository names `gpg` under that name or `gpg.openpgp.program`
- **THEN** a commit is signed with the person's

#### Scenario: The person's own filter for Git LFS
- **WHEN** the person's settings have their own command for Git LFS, the repository has the usual one, and a push holds such files
- **THEN** the files and the branch are sent

#### Scenario: A condition that holds only for a commit
- **WHEN** the repository's settings name a program under an `includeIf` that holds for the empty folder a commit is made with, and not for the repository's files
- **THEN** a commit does not start it

#### Scenario: A condition that holds only for a task
- **WHEN** the repository's settings name a filter under an `includeIf` that holds for the branch or the Git folder of a new worktree
- **THEN** the filter does not start, and the task is refused with nothing left behind

#### Scenario: A condition or path that leads elsewhere in the isolated view
- **WHEN** the repository's settings have an `include` or `includeIf` that brings other settings for the place of the Git folder in the isolated view
- **THEN** Git there uses the settings that the app read outside

#### Scenario: A condition that changes where Git LFS sends
- **WHEN** the repository's settings give another server or a rewritten address under an `includeIf` that holds only for the empty folder `git-lfs` gets
- **THEN** nothing is sent, and the message names that server

#### Scenario: A person's identity for a folder
- **WHEN** the person's own settings give a name and email under an `includeIf` for the folder
- **THEN** a commit of the app there has them

#### Scenario: The Git folder of a submodule
- **WHEN** the app asks Git about the Git folder of a submodule
- **THEN** which programs may start is decided from that repository's settings

### Requirement: A repository's address reaches only the usual transports
The app's own Git SHALL reach an address over `https`, `http`, `ssh`, `git` or a folder on this computer, and over another transport only when the person's own settings allow it. Where Git would take the repository's proxy, or its program for the other side of a remote, before the person's, the app SHALL refuse `git://` or that remote.

#### Scenario: An address names a helper
- **WHEN** a remote's address is `x::address` or `x://address`, a program `git-remote-x` exists, and only the repository's settings allow it
- **THEN** the helper does not start
- **AND** it does when the person's own settings allow it

#### Scenario: Both name a proxy
- **WHEN** the person has a `git://` proxy for one host, and the repository names one
- **THEN** a `git://` address is refused, and the repository's proxy does not start

#### Scenario: The repository names the program for the other side
- **WHEN** the repository names `uploadpack` or `receivepack` for a remote on this computer or over `ssh`, other than Git's own name for it
- **THEN** what would use it is refused for that remote, and other remotes go on working
- **AND** the person's own global setting for that remote is used in its place

#### Scenario: The version of the protocol
- **WHEN** the repository sets `protocol.version`
- **THEN** Git uses it

#### Scenario: The program for the other side comes with the command
- **WHEN** the repository names `uploadpack` for a remote on this computer, and the person's value comes after it
- **THEN** that remote is refused

### Requirement: Reading a repository's settings has a limit
The app SHALL read the settings within a limit, and SHALL NOT run the command when that fails. On Linux with `timeout`, what reads them SHALL end within the limit also when the app ended first. The first version is for Linux only, so this is not promised for other systems.

#### Scenario: Settings that never end
- **WHEN** the repository's settings include a pipe that nobody writes to, and the app runs any Git command there, also `rev-parse`
- **THEN** the command is not run, within a limit, and the reason says so
- **AND** nothing that read them is left after the limit, on Linux with `timeout` also when the app ended meanwhile

#### Scenario: A computer without `timeout`
- **WHEN** there is no program `timeout`
- **THEN** Git runs as usual, and the app itself ends a reading that takes too long

### Requirement: A repository's settings for the network and secrets count only when harmless
For `http`, `credential`, `lfs` and the proxy of a remote, the app's own Git and Git LFS SHALL use a repository's setting only when it is on the app's list of harmless ones. Any other SHALL be the person's or as if it was not set; where that cannot be said, the app SHALL NOT connect and SHALL name the setting.

#### Scenario: A setting that the app does not know
- **WHEN** a repository has a setting of one of these sections that is on no list
- **THEN** it has no effect, or what would connect is refused with a sentence that names it and says how the person can allow it

#### Scenario: The person's own proxy or certificate
- **WHEN** the person's settings have a proxy or a certificate, and the repository has none
- **THEN** Git and Git LFS use the person's

#### Scenario: A helper for passwords with options
- **WHEN** a repository names a known helper with an option, such as a file
- **THEN** that helper is not asked and gets no password
- **AND** the same helper by its name alone goes on working

#### Scenario: Git writes files that Git LFS keeps
- **WHEN** a setting is refused, and Git is to write or store such files in a checkout, a merge or a new worktree
- **THEN** Git LFS does not start, and the message names the setting

#### Scenario: A question that fails
- **WHEN** Git cannot answer where the files of a push would go
- **THEN** nothing is sent

### Requirement: Git LFS files go to the server of the push
The app SHALL send Git LFS files without a further yes only to the host and port of a push address, and never by a less protected way than the push. From `ssh`, `https` at its usual port on the same host SHALL count as that server. Any other place SHALL be refused, unless the person's own settings allow that host with that port, and plain `http` only where they name it.

#### Scenario: The same host by plain http
- **WHEN** a push goes by `https` and the project's settings send the files to the same host by `http` or to another port
- **THEN** nothing is sent, and the message says how the person can allow that address

#### Scenario: A project's file changes how the server is reached
- **WHEN** a project's `.lfsconfig` says that `git://` addresses are reached by `http`
- **THEN** Git LFS uses the person's choice, or `https`
