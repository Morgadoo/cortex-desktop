## ADDED Requirements

### Requirement: A request that changes a folder can be put back
Before the first change of a request in a Code folder or a chat's folder that is not a task's
worktree, the app SHALL save, in its own data folder and nowhere in the person's folder, what going
back needs.

#### Scenario: A command may run
- **WHEN** a request may run a command or code with the folder writable
- **THEN** a whole picture of the folder is saved before the first change

#### Scenario: Only the file tool writes
- **WHEN** a request can only change files through the file tool
- **THEN** each file is saved before it is changed, whatever the size of the folder

### Requirement: No restore point is said, and asks
When what should be covered cannot all be saved, the app SHALL keep no point for the request, say
why, and ask as it did without restore points; a chat's folder asks before each change.

#### Scenario: Too big or no space
- **WHEN** the folder is over the limits, or the disk has no room
- **THEN** the chat says so and a delete asks

### Requirement: Going back does not overwrite later work unasked
The app SHALL show what going back will do before doing it, keep files changed after the request
unless the person picks them, and keep a way to undo the going back.

#### Scenario: The person edited a file afterwards
- **WHEN** a file the request changed was changed again since
- **THEN** it is listed and stays unless picked

#### Scenario: A link in the folder
- **WHEN** the folder has a link pointing outside it
- **THEN** the link is saved and restored as a link and nothing outside is read or written

#### Scenario: Writing fails
- **WHEN** the disk fills while going back
- **THEN** no file has changed

### Requirement: Copies are the person's data
The copies SHALL be sealed when encryption of data on this computer is on, SHALL go away with their
chat, by age and by total size, and the person SHALL be able to see and delete them.

#### Scenario: Encryption on
- **WHEN** a point is made with the switch on
- **THEN** no file name or content of the folder is readable in the data folder

#### Scenario: Deleting the chat
- **WHEN** the chat is deleted
- **THEN** its points and the contents only they used are removed

### Requirement: Changing a chat's folder is one permission, after restore points
A chat SHALL change files in its folder only after the person allows it on the card of
`request_capability`, for that chat and that folder, and the folder's box SHALL show it and take it
back.

#### Scenario: Allowed
- **WHEN** the person allows it
- **THEN** the box says "Can change" and the next request is saved before it changes anything

#### Scenario: Taken back
- **WHEN** the person takes it back during a reply
- **THEN** the next call can no longer change the folder
