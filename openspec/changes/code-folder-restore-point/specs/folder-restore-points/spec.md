## ADDED Requirements

### Requirement: What the file tool changes can be put back, in a folder of any size
In a Code folder or a chat's folder that is not a task's worktree, the file tool SHALL save each
file before it writes or deletes it, and record a move as a move without copying the content.

#### Scenario: Renaming many files in a big folder
- **WHEN** a chat allowed to change a folder of over 2 GB renames 500 files with the file tool
- **THEN** no card is shown, no content is copied, and going back gives them their old names

#### Scenario: A move onto an existing name
- **WHEN** the target of a move exists
- **THEN** nothing is overwritten and the call says which pair was not moved

#### Scenario: A file too big to save
- **WHEN** the file to delete is over the size limit
- **THEN** the delete asks and the card says it cannot be undone

### Requirement: A whole picture before a command that may write
The app SHALL take a whole picture of the folder, within the limits, before the first command or
program of a request that it does not know to only read, and SHALL NOT take one for a request that
only reads.

#### Scenario: Only reading
- **WHEN** a request runs `ls` and `grep` in the folder
- **THEN** no picture is taken and nothing waits

#### Scenario: Code with its own workspace
- **WHEN** `run_code` cannot write the folder
- **THEN** no picture is taken

#### Scenario: An ignored folder makes a repository too big
- **WHEN** a Git repository is over the limits only with its ignored folders
- **THEN** the picture leaves those folders out, keeps single ignored files such as `.env`, names what
  it left out, and a delete still asks

### Requirement: Without a picture only commands ask
Over the limits, or when the picture cannot be made, the app SHALL keep the file tool working without
cards, ask before each command not known to only read in a chat's folder, say why, and leave a Code
folder's rules as they are.

#### Scenario: A command in a big chat folder
- **WHEN** a command that may write is asked for in a chat folder over the limits
- **THEN** it asks, and the yes is not kept

#### Scenario: No room during a long job
- **WHEN** the file tool can no longer save copies in the middle of a request
- **THEN** one card covers the rest of that request

### Requirement: Going back undoes a request and the later ones
Going back to before a request SHALL undo it and every later request of the same chat, preselect only
what those requests explain, show what it will do first, and be undoable.

#### Scenario: Three requests
- **WHEN** the person goes back to before the third of five requests
- **THEN** what the third, fourth and fifth changed is preselected

#### Scenario: The person edited a file in between
- **WHEN** a file was changed by the person after or between those requests
- **THEN** it is listed and stays unless picked

#### Scenario: The person saves a file after seeing the list
- **WHEN** the person sees the list, saves one of its files, and then goes back
- **THEN** nothing is put back, and the person is told that the folder changed since

#### Scenario: A command left running
- **WHEN** a command left running changes a file after the reply ended
- **THEN** the file is listed as changed since and stays unless picked

#### Scenario: Another chat in the same folder
- **WHEN** another chat changed a file since
- **THEN** it is listed with that chat's name and stays unless picked

#### Scenario: A folder in use
- **WHEN** any chat has a reply or a command running in the folder
- **THEN** going back is refused

#### Scenario: A link in the folder
- **WHEN** the folder has a link pointing outside it
- **THEN** the link is saved and restored as a link and nothing outside is read or written

#### Scenario: Writing fails
- **WHEN** the disk fills while going back
- **THEN** no file has changed

### Requirement: The copies stay in Cortex's data folder
The copies SHALL be kept only in Cortex's data folder, with access for the person's account only, and
SHALL NOT be in the daily backups, in `data-backups/`, in an export, in a sync or in an evaluation's
profile.

#### Scenario: Backup, export and sync
- **WHEN** a day's backup, a migration backup, an export and a sync are made of a profile with points
- **THEN** none of them holds a copy or a record

#### Scenario: Access
- **WHEN** a point is made
- **THEN** its folders and files can be read by the person's account only

### Requirement: No tool or program reads the copies
The copies SHALL NOT be readable by the model's file tool or by an isolated program.

#### Scenario: Asking for them
- **WHEN** the file tool or an isolated command is given the path of a copy
- **THEN** it is refused or the path does not exist there

### Requirement: Hidden files are saved and not named to the model
Files a chat may not read SHALL be saved like the others, and their names SHALL NOT reach the model
through a list of points, a note in the chat or a tool's answer.

#### Scenario: A command deletes a hidden file
- **WHEN** the person goes back after it
- **THEN** the file returns, the person sees its name, and nothing sent to the model holds it

### Requirement: The copies are sealed, go away and can be deleted
The copies and records SHALL be sealed when encryption of data on this computer is on, SHALL go away
with their chat, by age and by total size, and the person SHALL be able to see and delete them.

#### Scenario: Encryption on
- **WHEN** a point is made with the switch on
- **THEN** no file name or content of the folder is readable in the data folder

#### Scenario: The switch changes while there are copies
- **WHEN** encryption is turned on or off and copies are still to be converted
- **THEN** Settings says so with how many are left, going back works meanwhile, and a conversion that
  was cut short goes on at the next start in the direction the switch has then

#### Scenario: Only sealed copies are left
- **WHEN** nothing else in the data folder is sealed and the key is not in hand
- **THEN** no other key is made

#### Scenario: Deleting the chat
- **WHEN** the chat is deleted
- **THEN** its records and the contents only they used are removed

### Requirement: Changing a chat's folder is one permission, after restore points
A chat SHALL change files in its folder only after the person allows it on the card of
`request_capability`, for that chat and that folder, and the folder's box SHALL show it and take it
back. The card SHALL say what can be undone.

#### Scenario: Allowed in a folder within the limits
- **WHEN** the person allows it
- **THEN** the box says "Can change" and later requests bring no card for the folder's files

#### Scenario: A big folder
- **WHEN** the folder is over the limits
- **THEN** the card says that Cortex can undo what it changes itself and asks before running a command

#### Scenario: Taken back
- **WHEN** the person takes it back during a reply
- **THEN** the next call can no longer change the folder
- **AND** a command that is running there stops

#### Scenario: Deleting a file that something else changed
- **WHEN** the request moved a file, the person then changed it, and the file tool is about to delete it
- **THEN** the delete asks, and the card says that it cannot be undone

#### Scenario: A repository inside the folder
- **WHEN** a Git repository is inside the folder, other than the folder's own
- **THEN** each command there asks, and the card says that it could change that repository

#### Scenario: A kept yes for commands
- **WHEN** the folder cannot be saved and the chat holds "Always allow" for commands
- **THEN** a command there still asks

#### Scenario: A routine in the same chat
- **WHEN** a routine or a messenger works in the chat
- **THEN** it can only read the folder
