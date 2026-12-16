# Spec Delta: permissions/session-scope

## Purpose

Defines the scope a chat, scheduled task or agent session works in: which folders its tools may use, whether its code may reach the network, and where its code runs, so that what is granted to one session is never available to another.

## ADDED Requirements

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
