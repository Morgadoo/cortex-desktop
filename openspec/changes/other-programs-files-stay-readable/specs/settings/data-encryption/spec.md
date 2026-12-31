## ADDED Requirements

### Requirement: Files of other programs stay readable
Cortex SHALL NOT encrypt files in its folder that other programs read: browser profiles and homes of agents, installed coding agents, the files Podman reads and the trace database. Files that Cortex writes for itself SHALL stay encrypted. A link among them SHALL NOT lock the data. With encryption on, the trace database SHALL get no text that the person wrote.

#### Scenario: Encryption is on and Cortex starts
- **WHEN** an agent has a program and a link to it in its home, and the trace database is open
- **THEN** the program runs through both names, and the database goes on being read and written

### Requirement: What was encrypted by mistake comes back
The first start with the key SHALL open the files of other programs that an earlier version encrypted. It SHALL NOT replace a newer file, nor put an old log beside a database that was made anew. If it is cut short, the next start SHALL go on.

#### Scenario: The home of an agent was encrypted
- **WHEN** a program in the home of an agent was encrypted and this version starts
- **THEN** the program runs again

#### Scenario: The browser made a new file
- **WHEN** a browser made a file anew in the place of an encrypted one
- **THEN** the new file stays as it is

### Requirement: Settings says what is not encrypted
The encryption setting SHALL name what stays readable, the sign-ins of agents' browsers included.

#### Scenario: Before turning it on
- **WHEN** the person opens the encryption setting
- **THEN** it says what is encrypted and what is not
