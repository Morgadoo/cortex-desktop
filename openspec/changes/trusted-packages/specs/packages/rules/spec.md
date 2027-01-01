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

#### Scenario: Nothing of a package can be shown
- **WHEN** every version of a package waits, or a tool asks for the file of a version that is one day old
- **THEN** a card says how old it is and offers to use it in this project

#### Scenario: The command fails
- **WHEN** a command fails after versions were left out because they wait, as when only one of them fits the range it asked for
- **THEN** its result names the newest of each package and until when it waits, and a card offers to use it in this project
- **AND** neither says that waiting was the cause, and the command is not held up

#### Scenario: The command ends well
- **WHEN** a command succeeds after versions were left out because they wait
- **THEN** nothing is said of them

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

### Requirement: What was decided holds for one project
The rules SHALL be applied to every version shown and every file served, with the facts of the command's own project, also when the answer or the file is already stored and with Privado on.

#### Scenario: Another project's lockfile
- **WHEN** a young version is stored because one project has it in its committed lockfile, and another project asks for it
- **THEN** the other project does not get it

#### Scenario: A lockfile that is not on this computer
- **WHEN** the project is a partial clone without its committed lockfile's contents
- **THEN** nothing is fetched for it, and its versions follow the other rules

### Requirement: New packages are asked about
The store SHALL ask the person before the first use in a project of a package first published less than 30 days ago, or at a time that is not known. The card SHALL say what is doubtful in everyday words.

#### Scenario: A new package
- **WHEN** the assistant asks for a package that was first published last week
- **THEN** the card says so, and nothing is installed before an answer

#### Scenario: Nobody can answer
- **WHEN** the same happens in a run with nobody to answer
- **THEN** the package is refused and the result says why

### Requirement: One card for each command
When a command needs answers about packages, the app SHALL ask once, after the command, with a list of what the command needs. The list SHALL have at most 20 packages and say how many more there are. An answer SHALL hold only for the project, versions and checksums that this card showed, and SHALL NOT be kept when package protection was turned off meanwhile.

#### Scenario: Several versions that wait
- **WHEN** a command fails because four packages have only versions that wait
- **THEN** one card lists the four, and nothing that was left out but not needed

#### Scenario: More packages than a card lists
- **WHEN** a command needs 25 versions that wait, and the person allows what the card shows
- **THEN** the 20 that were listed may enter, and the other 5 are asked about again

#### Scenario: Two commands at once
- **WHEN** two commands of a project ask for the same version and the person answers one card
- **THEN** the answer is not applied to the other card

#### Scenario: Reported while the card waits
- **WHEN** a version on the card is reported as malicious before the person allows it
- **THEN** it is not kept as allowed and does not enter

#### Scenario: A file of the project that cannot be understood
- **WHEN** a manifest in the folder is damaged, is a link, or is larger than is read
- **THEN** nothing is run or followed to read it, and the card lists such a package only when the tool's output names it

#### Scenario: The tool's output names something else
- **WHEN** a command fails and its output names a package or a version that it was not refused
- **THEN** the result does not name it

#### Scenario: A command that ended well
- **WHEN** a command ends well, or fails without having asked for a package
- **THEN** the files of the project are not read for this

#### Scenario: Turned off while the card waits
- **WHEN** the person turns package protection off, and then allows what the card asks
- **THEN** nothing is kept

#### Scenario: The file changed
- **WHEN** a version that was allowed has another checksum later
- **THEN** it does not enter under that answer

### Requirement: Invented names and long lists of names are stopped
The store SHALL count names that do not exist and names that no package or committed lockfile brought. Past 5 missing names in a run it SHALL serve only stored packages for the rest of the run. Past 20 missing names a day in a project it SHALL ask the person, saying that many of the names do not exist. Past 140 new names a day in a project it SHALL ask the person.

#### Scenario: Names that do not exist
- **WHEN** a command asks for a sixth name that does not exist
- **THEN** no further request leaves this computer in that run, and the result tells the assistant to check the names

#### Scenario: A large project
- **WHEN** a project with 800 packages in its committed lockfile is installed for the first time
- **THEN** no card about the number of names is shown

### Requirement: All commands together have limits
The store SHALL limit, over all commands, how much it hashes and reads at the same time and how much disk it fills, and SHALL stop a command's work when its connection closes.

#### Scenario: The store is full
- **WHEN** the stored files reach their limit and a command asks for one that is not stored
- **THEN** nothing is fetched, the result says that the store is full, and stored packages are still served

#### Scenario: A command that is stopped
- **WHEN** a command is stopped while a file is fetched for it
- **THEN** the request to the registry ends and nothing is left of the file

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
