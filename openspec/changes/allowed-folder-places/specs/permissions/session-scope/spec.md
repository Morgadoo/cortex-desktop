## ADDED Requirements

### Requirement: An allowed folder is its real place
When a person allows a folder, the app SHALL keep its real place, with every link on the way followed, and SHALL use that place for every later use. The question that allows it and Settings SHALL show the real place, and also the path the person chose when it is another one.

#### Scenario: A folder chosen through a link
- **WHEN** the person chooses `notes`, a link to `/data/notes`, for Code chats
- **THEN** the question shows `/data/notes` and that they chose `notes`, and `/data/notes` is what is allowed

#### Scenario: The link leads elsewhere later
- **WHEN** that link is changed to lead to another folder
- **THEN** the chats go on working in `/data/notes`

### Requirement: Something else in the place of an allowed folder is refused
When a link or another folder is in the place of an allowed one, every use of it SHALL be refused and SHALL say that the folder has to be chosen again. Nothing there SHALL be read or changed.

#### Scenario: A link in the folder's place
- **WHEN** a chat works in an allowed folder and a link to another folder has taken its place
- **THEN** its file tools, its commands and its next turn are refused with that sentence

#### Scenario: Chosen again
- **WHEN** the person chooses the folder that is there now
- **THEN** it is allowed at its real place and the chat goes on

#### Scenario: One allowed folder inside another
- **WHEN** `app` and `app/part` are both allowed and neither changed
- **THEN** a chat works in each, and `app/part` is also read from the chat in `app`

### Requirement: Folders allowed before are resolved once
At the first start after the update, the app SHALL resolve each folder that is already allowed. When every link on the way belongs to the system, the folder SHALL stay on without a question. Otherwise it SHALL stay in the list and be off until the person confirms it, and they SHALL be asked once, with the real place shown.

#### Scenario: Only the system's links
- **WHEN** a folder was allowed as `/home/ana/app` and `/home` is the system's link to `/var/home`
- **THEN** it stays on as `/var/home/ana/app` and nothing is asked

#### Scenario: A link of the person's on the way
- **WHEN** a folder was allowed through a link in the person's own folders
- **THEN** it is off, and the app asks once whether the folder it leads to is the one they allowed

#### Scenario: Left off
- **WHEN** the person answers "Leave it off"
- **THEN** the folder stays off, is not asked about again, and can be turned on in Settings

### Requirement: Settings shows every allowed folder and its state
Settings → Privacy & permissions SHALL list the folders every chat can read and the folders for Code chats. Each one SHALL show its real place and, when it cannot be used, why and what to do: turn it on, choose it again, or remove it. Only the app SHALL change these lists, one folder at a time, after the person's choice.

#### Scenario: A folder that changed
- **WHEN** another folder is in the place of an allowed one
- **THEN** its row says "Changed" and offers "Choose again"

#### Scenario: The page saves its settings
- **WHEN** the page saves the settings with other folders in the lists
- **THEN** the lists stay as they were
