## ADDED Requirements

### Requirement: Files of other programs stay readable
Cortex SHALL NOT encrypt files in its folder that other programs read: browser profiles and homes of agents, installed coding agents, the files Podman reads and the trace database. Files that Cortex writes for itself SHALL stay encrypted. A link among them SHALL NOT lock the data. With encryption on, the trace database SHALL get no text that the person wrote.

#### Scenario: Encryption is on and Cortex starts
- **WHEN** an agent has a program and a link to it in its home, and the trace database is open
- **THEN** the program runs through both names, and the database goes on being read and written

### Requirement: What was encrypted by mistake comes back
The first start with the key SHALL open the files of other programs that an earlier version encrypted. It SHALL NOT replace a newer file, nor put an old log beside a database that was made anew. If it is cut short, the next start SHALL go on. After that they SHALL come back when a start finds the trace database encrypted, missing or unreadable, and when the person turns encryption on or off.

#### Scenario: The home of an agent was encrypted
- **WHEN** a program in the home of an agent was encrypted and this version starts
- **THEN** the program runs again

#### Scenario: An earlier version was used again
- **WHEN** it encrypted those files again and this version starts
- **THEN** they are opened again

#### Scenario: The browser made a new file
- **WHEN** a browser made a file anew in the place of an encrypted one
- **THEN** the new file stays as it is

### Requirement: A database comes back with its log
A database and its logs SHALL be opened together or stay encrypted together. If a start is cut short between them on Linux or macOS, a program that uses the database before the next start SHALL NOT change it or its log, and the next start SHALL open them and let programs write to the database again.

#### Scenario: The disk fills up between a database and its log
- **WHEN** one of the two cannot be written
- **THEN** both stay encrypted, and a later start with room opens both

#### Scenario: Cortex ends between the two
- **WHEN** a program opens the database before Cortex starts again
- **THEN** nothing is lost, and after the next start the program reads all of it and can write

### Requirement: The words given with a rating leave the statistics
With encryption on, the start and turning encryption on SHALL clear the reasons of ratings from the trace database and its log. Deleting a chat or a message SHALL clear those of its chat, with encryption on or off. The ratings, the numbers and the reasons in chats that remain SHALL stay. A database that is busy or damaged SHALL NOT stop the start, and SHALL be tried again at the next one.

#### Scenario: Encryption is turned on after a rating with a reason
- **WHEN** the person turns encryption on
- **THEN** the words are in no file of the statistics, and the chat still has them

### Requirement: Settings says what is not encrypted
The encryption setting SHALL name what stays readable, the sign-ins of agents' browsers included, and what was there before it was turned on and is not encrypted. A file that could not be encrypted SHALL be named with the reason, whichever part of Cortex wrote it.

#### Scenario: Before turning it on
- **WHEN** the person opens the encryption setting
- **THEN** it says what is encrypted and what is not

#### Scenario: What a run left cannot be encrypted
- **WHEN** encryption is turned on and a file that a run left cannot be replaced
- **THEN** Settings names it, and a plain file that comes later still waits for the person
