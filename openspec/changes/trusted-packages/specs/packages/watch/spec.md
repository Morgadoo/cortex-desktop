## ADDED Requirements

### Requirement: Each project's packages are known from its lockfiles
The app SHALL list the packages of each project with a Code repository from its lockfiles, with version, origin and whether the project chose it or another package brought it. What it cannot read SHALL be shown as not known.

#### Scenario: Three languages
- **WHEN** a project has a `package-lock.json`, a `uv.lock` and a `Cargo.lock`
- **THEN** its page lists the packages of all three

#### Scenario: No lockfile
- **WHEN** a project has a `package.json` and no lockfile
- **THEN** the page says that its versions are not known, and does not say that all is good

### Requirement: Comparing tells nobody what is used
The app SHALL compare packages with a list kept on this computer. It SHALL NOT send a package's name or version to a service that reports vulnerabilities.

#### Scenario: Without internet
- **WHEN** a new install without internet opens a project whose lockfile has a reported version
- **THEN** the page shows the report

#### Scenario: Updating the list
- **WHEN** the list is updated
- **THEN** the requests are the same whatever packages this computer has

### Requirement: The list's age is said
The page SHALL show when the list was last updated, and SHALL NOT show the state "All good" when the list is more than 7 days old. Updating SHALL happen only after the person allowed packages or asked for it, and never with Privado on.

#### Scenario: An old list
- **WHEN** the list is 12 days old and nothing is reported
- **THEN** the page says that the list is 12 days old and offers to update it

#### Scenario: Private
- **WHEN** Privado is on
- **THEN** the list is not updated and the page says why

### Requirement: A later report raises an alert
When a report of malicious code is added for a version that is stored or used, the app SHALL stop serving it and SHALL show an alert in Hoje with the package, the projects and what is known about where it ran. It SHALL NOT delete anything from a project without a yes.

#### Scenario: Two projects have it
- **WHEN** an updated list reports a version that two projects use
- **THEN** Hoje shows one alert naming both, and no command can install that version

#### Scenario: Only stored
- **WHEN** the version is stored and in no project's lockfile
- **THEN** the alert says that no current project has it

#### Scenario: Replacing it
- **WHEN** the person presses "Replace it"
- **THEN** a Code task opens with the package, the project and a version that is not reported, and nothing is saved in the project before the person reviews it

#### Scenario: A withdrawn report
- **WHEN** the report is withdrawn in a later list
- **THEN** the alert closes and says why

### Requirement: The simple page answers whether something needs the person
Without advanced options the page SHALL begin with one sentence that says whether something needs the person, then what does, each with one next step. Report numbers, checksums and dependency trees SHALL show only with advanced options. Every state SHALL have words, not only a colour.

#### Scenario: Nothing to do
- **WHEN** the list is current, every project could be read and nothing is reported
- **THEN** the page says that all is good, with the number of packages and projects

#### Scenario: A known vulnerability
- **WHEN** a project uses a version with a known vulnerability that a later version corrects
- **THEN** the page says it in everyday words, names the version that corrects it and offers to update in that project

#### Scenario: A description from a registry
- **WHEN** a package's description holds markup or an instruction to an assistant
- **THEN** the page shows it as plain text, and no model reads it as an instruction

### Requirement: What is already used in attacks comes first
The page SHALL put a package with a vulnerability that is already used in attacks before the other vulnerabilities, say so in everyday words and name the source. This SHALL NOT refuse a version by itself. A list made without this information SHALL say that it has none.

#### Scenario: Used in attacks
- **WHEN** a project uses one version with a critical vulnerability and another with a less serious one that is already used in attacks
- **THEN** the second is shown first, with a sentence that says so and names ENISA, CISA or both

#### Scenario: The file of attacks could not be fetched
- **WHEN** the list is made and ENISA's file cannot be fetched or read
- **THEN** the list is made without the marks, and it and the script say so
