## ADDED Requirements

### Requirement: Isolated commands get packages from the store only
Once the person has allowed Cortex to fetch packages, an isolated command without a network SHALL be able to install packages from npm, PyPI and crates.io with `npm`, `pip`, `uv` and `cargo`, through a socket made for that command. It SHALL reach nothing else outside its isolation, and the socket SHALL close when the command ends.

#### Scenario: The four tools
- **WHEN** a code task runs `npm install is-number`, `pip install six`, `uv pip install six` and `cargo build` with `itoa` as a dependency
- **THEN** each succeeds, in bubblewrap and in a container with SELinux enforcing

#### Scenario: Another address
- **WHEN** the same command asks the store for `example.com`, or opens a connection of its own
- **THEN** both fail and no connection leaves this computer

#### Scenario: Lockfiles stay usable elsewhere
- **WHEN** the installs above write a lockfile
- **THEN** its addresses are the registries' own, with none of this computer

### Requirement: The store makes its own requests
The store SHALL NOT forward what a command sends. It SHALL accept only a package's metadata or a file that the registry announced, SHALL refuse other methods, bodies and queries, and SHALL send only fixed headers to a fixed list of hosts.

#### Scenario: A file nobody announced
- **WHEN** a command asks for `https://registry.npmjs.org/is-number/-/text-from-a-file-1.0.0.tgz`
- **THEN** it is refused and nothing is sent to the registry about that file

#### Scenario: Headers and bodies
- **WHEN** a command sends a header, a query or a body of its own
- **THEN** none of it reaches the registry

#### Scenario: A redirect elsewhere
- **WHEN** a registry answers with a redirect to a host that is not on the list
- **THEN** it is not followed

### Requirement: What is stored is checked and cannot be changed by a command
Every file SHALL match the checksum that its registry announced before it is stored, and its own checksum each time it is served. The stored files SHALL NOT be mounted in an isolated command.

#### Scenario: Different content
- **WHEN** the downloaded file does not match the announced checksum
- **THEN** it is not stored or served, and the command's result says so

#### Scenario: A damaged file
- **WHEN** a stored file was changed on disk
- **THEN** it is not served, and is fetched again when the network may be used

#### Scenario: One project changes its copy
- **WHEN** a command changes every file of a package installed in its project
- **THEN** another project that installs the same version gets the original content

#### Scenario: One stored copy
- **WHEN** two projects install the same version
- **THEN** it was downloaded once and is stored once

### Requirement: The store's certificate stays inside
The certificate that the store uses SHALL be trusted only by isolated commands. Its key SHALL stay in memory, and no trust store or setting of the system or the person SHALL change.

#### Scenario: Settings of the person
- **WHEN** packages were installed in a task and the app was closed
- **THEN** the person's npm, pip, uv and Cargo settings and the system's trusted certificates are as before

### Requirement: Private and offline use what is stored
With Privado on, without internet, or after a chat has read confidential content, the store SHALL serve only what it has and SHALL make no connection.

#### Scenario: Installing again
- **WHEN** Privado is on and a new project needs only stored packages
- **THEN** the install succeeds and nothing leaves this computer

#### Scenario: A package that is missing
- **WHEN** Privado is on and a package is not stored
- **THEN** the install fails, and the result names the package and says that Privado is on

### Requirement: The activity log says what was asked for
Each command that made the store contact a registry SHALL leave one entry with the registry, the project, how many packages and their names.

#### Scenario: Reading the log
- **WHEN** a task fetched 12 packages from npm
- **THEN** the log shows one line with npm, the project and the number, and opening it shows the names

#### Scenario: A temporary chat
- **WHEN** the command came from a temporary chat
- **THEN** the entry shows no project and no names

### Requirement: The store has a limit of space
The store SHALL keep to its limit by removing first what no project has used for longest, and SHALL ask before it removes what a project uses.

#### Scenario: Only packages in use are left
- **WHEN** the limit is reached and every stored package is used by a project
- **THEN** nothing is removed until the person chooses
