## ADDED Requirements

### Requirement: The activity log answers what was sent, to whom and when
Without advanced options the log SHALL show one line per thing the person or a routine did, with
who received it, what kind of data and when, in the person's language.

#### Scenario: A question with a file
- **WHEN** a person sends a message with a file to a model elsewhere
- **THEN** one line names the recipient, the message, the file and the time, with no identifier

#### Scenario: Something not recorded
- **WHEN** what left cannot be said from the log
- **THEN** the line says what is not known

#### Scenario: An older entry
- **WHEN** an entry was written before file names or search services were recorded
- **THEN** its line says they were not recorded

#### Scenario: A temporary chat
- **WHEN** the request came from a temporary chat
- **THEN** the line shows no title, file name or words from it

### Requirement: A run finished later is not left failed
A routine run that failed and was then finished SHALL show as finished and keep that it failed first.

#### Scenario: Continue after a failure
- **WHEN** the person continues a failed run and it answers
- **THEN** Today, Routines and Activity do not mark it failed, and its history says it failed first
