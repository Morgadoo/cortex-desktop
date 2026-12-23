# permissions/session-scope Specification

## Purpose

Defines the scope a chat, scheduled task or agent session works in: which folders its tools may use, whether its code may reach the network, and where its code runs, so that what is granted to one session is never available to another.

## Requirements

### Requirement: Each session has its own folders
File and shell tools called from a session SHALL accept only paths inside that session's own folders or inside the folders the user opened to every chat in Settings.

#### Scenario: Two chats with different folders
- **WHEN** chat A works in folder X, chat B works in folder Y, and chat A's model asks to read a file in Y
- **THEN** the call is refused with an access error and nothing is read

#### Scenario: Folder open to every chat
- **WHEN** a folder is in Settings → Permissions and any chat asks to read a file in it
- **THEN** the file is read

#### Scenario: Path escaping a session folder
- **WHEN** a session asks for a path that resolves outside its folders through `..` or a symbolic link
- **THEN** the call is refused

### Requirement: Grants to a chat do not reach the global list
Choosing a Code folder, creating a worktree, adding a folder from the composer and choosing a scheduled task's watched folder SHALL NOT change the list of folders open to every chat; only Settings → Permissions SHALL change it.

#### Scenario: Creating a worktree
- **WHEN** a new Code chat creates a worktree
- **THEN** the list of folders open to every chat is unchanged and the worktree is that chat's folder

#### Scenario: Adding a folder from the composer
- **WHEN** the user adds a folder with "Add a folder…" in one chat
- **THEN** that chat can read the folder and no other chat can

#### Scenario: Watched folder of a scheduled task
- **WHEN** a scheduled task watches a folder for new files
- **THEN** that task's runs can read the folder and ordinary chats cannot

### Requirement: Access level follows the grant
A chat's Code folder or worktree SHALL allow reading, writing and shell commands in that chat; a folder added from the composer or watched by a task SHALL allow reading only; folders open to every chat SHALL keep the account's write and shell switches.

#### Scenario: Writing in a composer-added folder
- **WHEN** a chat's model asks to write a file in a folder added from the composer
- **THEN** the call is refused as read-only

#### Scenario: Shell in the Code folder
- **WHEN** a Code chat runs a shell command and the user approves it
- **THEN** it runs with the chat's folder as working directory, even if shell access is off for the folders open to every chat

### Requirement: The backend checks a chat's folder
The backend SHALL accept a folder for a new Code chat only if it is inside a folder the user approved for Code work on this computer or is a git worktree of such a folder, and SHALL accept a composer folder only if it came from the native folder picker.

#### Scenario: Unapproved folder
- **WHEN** a new chat is sent with a Code folder that was never approved
- **THEN** the chat is not created and the user sees an error

#### Scenario: Worktree of an approved folder
- **WHEN** a new chat is sent with a worktree created from an approved folder
- **THEN** the chat is created with the worktree as its folder

### Requirement: Network access of code follows the session
Code run with `run_code` in an agent's session SHALL have network access only if that agent allows it.

#### Scenario: Agent without network
- **WHEN** an agent that does not allow network access for its code runs code that opens a connection
- **THEN** the connection fails

### Requirement: Calls outside a session keep today's access
Tool calls that do not come from a chat, task or agent session SHALL use only the folders open to every chat.

#### Scenario: Testing a connector from Settings
- **WHEN** a connector is called from a settings page
- **THEN** it can use the folders open to every chat and no chat's own folder

### Requirement: A code task's background command on this computer asks in every mode
In a code task, a background command the model starts on this computer, outside the task's sandbox, SHALL ask the user in every approval mode, with a card that says it runs on this computer, outside the task's sandbox; a scheduled run SHALL NOT start one.

#### Scenario: Do everything in a code task
- **WHEN** a code task's chat is in "Faz tudo" and its model starts a background command that runs on this computer
- **THEN** a card asks first and says the command runs outside the task's sandbox, and refusing it starts nothing

#### Scenario: Scheduled run of a code task
- **WHEN** a scheduled run that may make changes asks to start a background command on this computer in a code task
- **THEN** no card is shown, nothing is started, and the model is told nobody is watching to approve it

#### Scenario: Background command outside a code task
- **WHEN** a chat in an approved Code folder that is not a task's worktree starts a background command in "Faz tudo"
- **THEN** it goes through the mode's usual check, as before

### Requirement: A code task's background command runs in its sandbox
In a code task, a background command the model starts SHALL run in the task's sandbox where bubblewrap runs, unless the user chose in the advanced settings to run background commands on this computer: only the task's worktree writable, the home folder and other folders absent, and no network. It SHALL go through the same approval as the task's sandboxed commands.

#### Scenario: A dev server that writes outside the worktree
- **WHEN** a code task's model starts a background command that writes a file outside the task's worktree, and the user allows it
- **THEN** the command runs in the sandbox, the write fails, and no file appears outside the worktree

#### Scenario: A write inside the worktree
- **WHEN** a code task's background command writes a file in the task's worktree
- **THEN** the file is written

#### Scenario: One yes for the task
- **WHEN** the user allows a code task's sandboxed command once in Ask mode, and the model then starts a sandboxed background command in the same task
- **THEN** it starts without a card

#### Scenario: No sandbox here
- **WHEN** bubblewrap cannot run on this computer, or the user chose to run background commands on this computer, and a code task's model starts one
- **THEN** a card asks in every mode, says it runs outside the task's sandbox and offers no "Always allow", and a scheduled run does not start it

### Requirement: A code task has its sandboxed run whatever the Shell switch
Where a sandbox runs, a code task SHALL be offered the Shell's `run` in its sandbox even when the user switched the Shell off; with the Shell off, such a command SHALL run in the sandbox or not at all. Chats that are not code tasks SHALL follow the Shell switch.

#### Scenario: New profile with the Shell off
- **WHEN** the Shell is off and a code task's model runs the project's tests with `run`
- **THEN** the tool is offered and the command runs in the task's sandbox

#### Scenario: A chat that is not a code task
- **WHEN** the Shell is off and a chat with a folder that is not a code task asks for its tools
- **THEN** the Shell's `run` is not offered

### Requirement: Always allow keeps what it says
"Always allow" on a card SHALL keep a grant of that chat that answers the next card for the same kind of call, listed under its plain name in Settings → Privacy in the interface's language; a card whose call asks every time SHALL NOT offer "Always allow".

#### Scenario: Always allow on a sandboxed background command
- **WHEN** the user chooses "Always allow" on a code task's sandboxed background command
- **THEN** the task's next background command starts without a card, another task's still asks, and Settings → Privacy lists the grant as "Start background commands" in the interface's language

#### Scenario: A command on this computer
- **WHEN** a code task's background command will run on this computer
- **THEN** its card offers "Allow" and "Decline" only

### Requirement: Delegation preserves task background approvals
A worker SHALL inherit the parent's approval mode and SHALL NOT gain scope or terminal access beyond the parent's. Stricter agent restrictions SHALL still apply.

#### Scenario: Offline task in Automatic
- **WHEN** a task or its permitted worker starts an ordinary background command under bubblewrap without network in Automatic
- **THEN** the command starts without an approval card

#### Scenario: Crossing the sandbox boundary
- **WHEN** an interactive background command requests network access, lacks isolation or runs outside a task
- **THEN** it requires explicit approval even in Automatic and no task grant covers it

#### Scenario: Stricter approval
- **WHEN** a worker starts an unapproved background command in Ask or the command is hard to undo
- **THEN** the user must approve before it starts

#### Scenario: Worker approval is kept with the task's chat
- **WHEN** the user approves a worker's sandboxed background command in Ask
- **THEN** any grant it leaves is recorded under the task's chat, never under the worker's temporary conversation

#### Scenario: Scheduled run asks for network
- **WHEN** a scheduled run starts a sandboxed background command that asks for network
- **THEN** the command does not start and the model is told why, not that the user declined

### Requirement: Worker background commands stay under the task's process control
A worker's background commands SHALL be registered with the parent's task chat, so the Terminal panel lists them, the task's review waits for them and the parent can stop them. A worker SHALL NOT read or stop its parent's commands. Every background command a worker started SHALL be stopped before its delegate report returns, and also when the parent turn is cancelled.

#### Scenario: Worker starts a long command
- **WHEN** a worker starts a long-running background command and then reports
- **THEN** the command is listed with the task's chat and is stopped before the delegate result reaches the parent

#### Scenario: Task review while a worker command runs
- **WHEN** the task's review or commit starts while a worker's background command runs
- **THEN** the review waits for it and stops it like the task's own commands

### Requirement: A run sees its programs and its own folder
Under bubblewrap, code run with `run_code` SHALL see the programs and system files it needs, read-only, and its own folder and the agent's home, writable. Nothing else of the computer SHALL be there. If this view cannot be made, the run SHALL NOT start with a wider one.

#### Scenario: Files of the run
- **WHEN** a run lists the folders of the computer
- **THEN** it finds the system's programs, the conversation's workspace and the agent's home, and no other folder with files

#### Scenario: Packages in an agent's environment
- **WHEN** an agent's run installs a package with pip or npm and a later run uses it
- **THEN** the package is found and its command runs

#### Scenario: Interpreter from a version manager
- **WHEN** Python or Node.js was installed with pyenv, nvm or uv in the home folder
- **THEN** a run starts it with its own libraries

#### Scenario: Names with the network on
- **WHEN** an agent that allows the network opens an HTTPS address in a run
- **THEN** the name is resolved and the certificate is checked

#### Scenario: The view cannot be made
- **WHEN** a folder that the run needs is not there
- **THEN** the run is refused with a message that names the folder
