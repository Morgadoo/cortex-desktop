# shell/app-identity Specification

## Purpose

The names Cortex Desktop answers to and writes on disk, so that nothing outside the documentation carries the identity of the project it was forked from, while the attribution the licence requires is kept.

## Requirements

### Requirement: App links use only the cortex scheme

The app SHALL register and accept links only under the `cortex://` scheme. A link under any other scheme, including the former `proton-lumo://`, SHALL be ignored.

#### Scenario: A cortex link starts a chat

- **WHEN** another program opens `cortex://new?prompt=hello`
- **THEN** the app opens a new chat with "hello" typed in the composer, not sent

#### Scenario: The former scheme is ignored

- **WHEN** the link `proton-lumo://new?prompt=hello` reaches the app
- **THEN** the app does nothing with it

### Requirement: The email connection is named email

The email connection SHALL use the id `email` for its tools, approvals, settings file and keychain entry. The app SHALL NOT read settings or secrets saved under the former id.

#### Scenario: The assistant sees email tools

- **WHEN** an email account is set up and the assistant lists its tools
- **THEN** the email tools are offered under the `email` connection

#### Scenario: An account saved under the old id is not picked up

- **WHEN** the settings folder holds only a `proton_mail.json` file
- **THEN** Ligações shows the email connection as not set up

### Requirement: Data from the former identity is not carried over

Until the first public release, the app SHALL NOT move or convert data written under the former identity: folders named `me.proton.lumo-app`, keychain entries under that service, and `lumo.*` interface preferences are left as they are.

#### Scenario: A former folder is left alone

- **WHEN** the app starts and a `me.proton.lumo-app` folder exists next to its own
- **THEN** the folder is neither moved nor read

### Requirement: Stored data carries Cortex markers

Files the app seals at rest, sync files and multi-file app canvases SHALL be written with Cortex markers. Files with the former Lumo markers SHALL NOT be opened as sealed or synced data.

#### Scenario: A sealed file starts with the Cortex marker

- **WHEN** encryption at rest is on and the app writes a conversation
- **THEN** the file starts with the `CRTXREST1` marker

#### Scenario: A sync file has the Cortex extension

- **WHEN** the app writes to the sync folder
- **THEN** each file it writes ends in `.cortex` and starts with the `CRTXSYNC1` marker

### Requirement: Attribution to the original project is kept

The licence and the credit that Cortex Desktop began as a fork of Proton's Lumo Desktop SHALL stay in the repository; removing the former identity from code SHALL NOT remove attribution.

#### Scenario: Searching the code for the former name

- **WHEN** someone searches the repository for "lumo", ignoring case
- **THEN** it is found only in documentation, including the README credit, and not in code, configuration or tests
