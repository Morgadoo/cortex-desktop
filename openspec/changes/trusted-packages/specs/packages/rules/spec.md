## ADDED Requirements

### Requirement: Malicious versions never enter
A version with a report of malicious code that was not withdrawn SHALL be refused for every project, and no answer of the person or the assistant SHALL allow it.

#### Scenario: One bad version
- **WHEN** the list reports version 1.2.0 of a package and a project asks for `^1.0.0`
- **THEN** another version that fits is installed, and 1.2.0 is not

#### Scenario: In a lockfile
- **WHEN** the project's committed lockfile names the reported version
- **THEN** the install fails, and the result names the report

### Requirement: New versions wait
A version published less than the chosen number of days ago (7 at first) SHALL be left out of what the tools are shown, unless a requirement below allows it. A version whose date is not known SHALL count as new.

#### Scenario: The previous version is used
- **WHEN** the newest version is one day old and an older one fits
- **THEN** the install succeeds with the older one and no card is shown

#### Scenario: Nothing else fits
- **WHEN** the only version that fits is one day old
- **THEN** a card says how old it is and offers to use it in this project

#### Scenario: A correction that is waiting
- **WHEN** a version that is still waiting corrects a known vulnerability of the one in use
- **THEN** the package's page says so and offers to use it now, for that project

### Requirement: What a project already had keeps working
A version in the project's last committed lockfile, with the same checksum where there is one, SHALL be allowed even when it is new, and SHALL be marked as recent. An entry that is only in the working copy SHALL NOT count.

#### Scenario: A project from a colleague
- **WHEN** the committed `package-lock.json` names a version published yesterday and `npm ci` runs
- **THEN** it is installed without a card and the page marks it as recent

#### Scenario: The assistant edits the lockfile
- **WHEN** the assistant writes a version published yesterday into the task's `package-lock.json` and runs `npm ci`
- **THEN** the version is not served under this rule

### Requirement: Doubtful names are asked about
The store SHALL ask the person before the first use in a project of a package first published less than 30 days ago, or whose name is one edit away from a widely used one. The card SHALL say what is doubtful in everyday words.

#### Scenario: A name with one letter changed
- **WHEN** the assistant asks for a package whose name is one letter away from a widely used one
- **THEN** the card shows both names, and nothing is installed before an answer

#### Scenario: Nobody can answer
- **WHEN** the same happens in a run with nobody to answer
- **THEN** the package is refused and the result says why

### Requirement: Invented names and long lists of names are stopped
The store SHALL count names that do not exist and names that no package or committed lockfile brought. Past 5 missing names in a run it SHALL serve only stored packages for the rest of the run. Past 30 new names a day in a project it SHALL ask the person.

#### Scenario: Names that do not exist
- **WHEN** a command asks for a sixth name that does not exist
- **THEN** no further request leaves this computer in that run, and the result tells the assistant to check the names

#### Scenario: A large project
- **WHEN** a project with 800 packages in its committed lockfile is installed for the first time
- **THEN** no card about the number of names is shown

### Requirement: Install scripts run only in the isolation
npm install scripts SHALL be off by default for isolated commands, and the result SHALL list the packages that have one. Any code that a package runs on installation SHALL have the isolation of the command that installs it.

#### Scenario: A package with a script
- **WHEN** a package with a `postinstall` script is installed
- **THEN** the script does not run and the result names the package

#### Scenario: A Rust build script
- **WHEN** a crate's `build.rs` tries to read the home folder and to open a connection
- **THEN** both fail

### Requirement: One yes to fetch packages, which can be taken back
The app SHALL ask once before it first contacts a registry, saying what the registry learns. The answer and every exception SHALL be listed in Settings and revocable there.

#### Scenario: The first package
- **WHEN** the first isolated command ever asks for a package that is not stored
- **THEN** one card explains it, and nothing is sent before a yes

#### Scenario: Taking it back
- **WHEN** the person revokes it in Settings
- **THEN** the next command gets stored packages only
