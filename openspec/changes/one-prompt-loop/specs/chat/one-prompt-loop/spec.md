## ADDED Requirements

### Requirement: A plain question stays plain
A chat turn that answers without making anything SHALL NOT get a list, a check, a review or an added model call from this capability.

#### Scenario: A greeting
- **WHEN** the person writes a greeting and the assistant answers without a tool
- **THEN** the turn ends with that answer after one model call

### Requirement: Added work respects the limits and Stop
Every model call or tool run this capability adds SHALL count towards the turn's existing limits and SHALL end when the person stops the turn.

#### Scenario: Stop during added work
- **WHEN** the turn is continuing on its own and the person presses Stop
- **THEN** no further model call or tool run starts and the finished work is kept

### Requirement: A cut reply is finished
When a reply ends at the model's output limit, the turn SHALL go on from where it stopped, a limited number of times, instead of presenting the cut reply as the answer.

#### Scenario: A reply cut half way
- **WHEN** a reply is cut at the output limit
- **THEN** the assistant is asked to go on from there in smaller parts, and its next reply follows the first

#### Scenario: A call cut half way
- **WHEN** a reply is cut at the output limit while it writes the arguments of a tool call
- **THEN** nothing of that call runs, and the assistant is told that the call was cut and how to go on in smaller parts

### Requirement: A long canvas can be read in part
Where a canvas is too long to be shown whole to the assistant, the assistant SHALL be told which lines are missing and SHALL be able to read them, or the places where some text is, without saving a version.

#### Scenario: A change past the part that is shown
- **WHEN** the person asks for a change in a part of an app that is not shown to the assistant
- **THEN** the assistant can read that part and then change it with a targeted edit

#### Scenario: Reading leaves nothing new
- **WHEN** the assistant only reads a part of an artifact
- **THEN** the chat shows it as a step of the reply, with no new card and no new version

### Requirement: A finished page opens in Cortex
In an ordinary chat, a whole page that a turn would leave only in its reply, or only in the chat's work folder, SHALL become an app the person can open in the chat.

#### Scenario: A page left in the work folder
- **WHEN** a turn ends after writing `index.html` and the script it uses in the chat's work folder, with no canvas made
- **THEN** the chat shows one app made of both files

#### Scenario: A page that is part of a project
- **WHEN** the work folder also holds a project file such as `package.json`, or the chat works in a folder of the person's
- **THEN** the files stay where they are and no app is made

#### Scenario: A page from before the turn
- **WHEN** the turn changes a page that was in the work folder before it began
- **THEN** no app is made of it

#### Scenario: A page over the size limit
- **WHEN** the page is over 1 MB, or the page and its files are over 4 MB together
- **THEN** no app is made of it

#### Scenario: A link out of the folder
- **WHEN** the page, or a file it names, is a link to a file outside the chat's work folder
- **THEN** that file is not read

#### Scenario: A page that needs the internet
- **WHEN** the app loads code from the internet
- **THEN** its card says that part of it may not work, and the assistant is told while it can still change it
