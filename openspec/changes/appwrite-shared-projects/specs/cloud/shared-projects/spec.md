# Spec Delta

## Purpose

Let two people work on the notes and tasks of one project, each on their own computer, without the service being able to read them.

## ADDED Requirements

### Requirement: Nothing is shared before the person sees it and agrees
Before sharing a project, the app SHALL show every note and task that will go, who will receive them and what the service's administrators can see. No note SHALL be ticked at first. A note created later SHALL NOT be shared until the person ticks it. The assistant SHALL have no tool to connect, share, invite or resume.

#### Scenario: Sharing a project
- **WHEN** the person ticks two of five notes and the tasks, enters an email and confirms
- **THEN** those two notes and the tasks are sent, and the other three notes are not

#### Scenario: Closing the screen
- **WHEN** the person closes the share screen without confirming
- **THEN** nothing is sent

### Requirement: Confidential items never leave the computer
The app SHALL NOT send a note marked `confidential` or `restricted`, a note whose properties cannot be read, a task list with such a classification, a task from a confidential or temporary chat, `Glossário.md`, or anything in `Regras/`. An item that appears to hold a password, key, card or bank account SHALL wait until the person decides.

#### Scenario: A note becomes confidential
- **WHEN** a shared note gains `classification: confidential`
- **THEN** its later changes are not sent, and the app says that the earlier versions were already shared

#### Scenario: A password in a note
- **WHEN** a change to a shared note adds what looks like a password
- **THEN** that change is held and the person is asked

### Requirement: The service cannot read the contents
Notes, tasks, their names and the project's name SHALL be encrypted on the computer with a key that is never sent to the service. A row that was changed, or moved from another share, SHALL be refused. The app SHALL say in plain words what administrators can still see.

#### Scenario: Looking at the database
- **WHEN** an administrator opens the rows of a share
- **THEN** no text, note name, task title or project name can be read

#### Scenario: A row that was changed
- **WHEN** a row does not open with the share's key
- **THEN** it is ignored, the local item stays as it was and the app says that one change could not be read

### Requirement: Joining needs the email and the code
Joining SHALL need access to the invited email and a code that the first person sends another way. The app SHALL NOT put the code in the email. Opening the link SHALL NOT accept the invitation by itself.

#### Scenario: Joining
- **WHEN** the invited person signs in with that email, opens the invitation, enters the code, agrees and chooses a folder
- **THEN** the project appears with the shared notes and tasks

#### Scenario: The wrong email
- **WHEN** an invitation went to the wrong address and that person accepts it without the code
- **THEN** they can read none of the contents, and the first person can remove them

#### Scenario: A folder with files in it
- **WHEN** the chosen folder has a file with the name of a shared note
- **THEN** that file stays as it is and the shared note gets another name

### Requirement: Changes arrive in near real time
With both computers online, a change to a shared note or task SHALL reach the other within 5 seconds after the person stops editing, in ordinary conditions. If the live connection fails, changes SHALL still arrive by checking from time to time.

#### Scenario: Completing a task
- **WHEN** one person ticks a shared task
- **THEN** the other sees it done within 5 seconds, by the first person

#### Scenario: A missed event
- **WHEN** a live event is lost
- **THEN** the change arrives at the next check

### Requirement: Work goes on offline
Shared notes and tasks SHALL be readable and editable with no connection. Changes SHALL wait on the computer, also after the app is closed, and SHALL be sent once when the connection returns.

#### Scenario: A day offline
- **WHEN** a person edits a note and adds a task offline, closes the app and opens it online the next day
- **THEN** the other person gets both, once each

#### Scenario: An answer that was lost
- **WHEN** a change was saved by the service but its answer never arrived
- **THEN** sending it again makes no second copy

### Requirement: No text is lost in a conflict
Changes to different lines of a note, or to different fields of a task, SHALL be joined. When both people changed the same lines of a note, the app SHALL keep both versions, leave each person's file as it was, and let the person choose. An edit SHALL win over a deletion.

#### Scenario: Different paragraphs
- **WHEN** two people edit different paragraphs of the same note offline
- **THEN** both end with a note that has both changes

#### Scenario: The same sentence
- **WHEN** two people change the same sentence offline
- **THEN** each keeps their own file, sees that there are two versions, and can keep one or both

#### Scenario: Done and edited
- **WHEN** one person completes a task and the other changes its title
- **THEN** the task is done and has the new title

### Requirement: What arrives cannot harm the computer or steer the assistant
An incoming note SHALL be a Markdown file inside the chosen folder and SHALL NOT replace a file that is not that note. `Glossário.md` and files in `Regras/` SHALL NOT be accepted. Text from the other person SHALL count as content from outside when a chat reads it. The text a change replaced SHALL be kept for 30 days, with Undo.

#### Scenario: A path outside the folder
- **WHEN** an incoming note is named `../../.bashrc`
- **THEN** nothing is written and the app says that one item was refused

#### Scenario: An emptied note
- **WHEN** the other person empties a shared note
- **THEN** the person can bring back the earlier text

#### Scenario: A deleted note
- **WHEN** the other person deletes a shared note
- **THEN** the file stays here until the person chooses to delete it

### Requirement: Leaving and stopping are clear about what remains
The second person SHALL be able to leave, and the first to stop sharing, at any time. Both SHALL keep their files. Stopping SHALL erase the share from the service, and the app SHALL say it is erased only after checking. The app SHALL say that the other person keeps what they already received.

#### Scenario: The second person leaves
- **WHEN** the second person leaves
- **THEN** they receive nothing more, their files stay, and the first person is told

#### Scenario: Stopping while offline
- **WHEN** the first person stops sharing and the connection fails half way
- **THEN** the app says that erasing is not finished and continues later

#### Scenario: Sharing again
- **WHEN** the project is shared again after stopping
- **THEN** it has a new key, and the old code does not open it

### Requirement: A service that is full or paused loses nothing
When the service refuses requests because a limit was reached or the project is paused, the app SHALL keep changes on the computer, try less often and say what happened. It SHALL NOT say that a change was sent before the service confirmed it.

#### Scenario: The limit is reached
- **WHEN** the service answers that its limit was reached
- **THEN** the project page says that sharing has stopped because the service is full, and the person can go on working
