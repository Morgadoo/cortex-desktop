## MODIFIED Requirements

### Requirement: A destructive action always asks
A call the app's existing rules find destructive (deleting files, forced pushes, hard resets, formatting a disk, the app's own data, and the rest of that list) SHALL ask for approval in every approval mode in which someone is watching, and SHALL be refused where nobody is, whatever the Decisor says, including a 0% risk. The one exception is a delete of named paths inside a code task's isolated worktree after the turn's restore point was saved.

#### Scenario: Deleting a file in the most permissive mode
- **WHEN** in Full auto the model deletes a file, and the Decisor says the risk is zero
- **THEN** an approval card appears, and the file is deleted only if the user approves

#### Scenario: A build folder in a task
- **WHEN** a code task in Automatic deletes `build` in its isolated worktree and the turn has a restore point
- **THEN** it runs without a card

### Requirement: The user can make sending and paying always ask
Sending messages and paying SHALL ask every time in every approval mode in which someone is watching, whatever the Decisor says. Paying SHALL be refused in scheduled runs. The app SHALL offer an advanced setting, off by default, that also refuses sending in scheduled runs. When it is off, a scheduled run the user allowed to make changes SHALL be able to send.

#### Scenario: Off by default
- **WHEN** the setting is off and a scheduled run the user allowed to make changes sends an email
- **THEN** it is sent without asking, as before

#### Scenario: Someone is watching
- **WHEN** the setting is off and the model sends an email in Automatic
- **THEN** a card asks first

#### Scenario: On
- **WHEN** the setting is on and the model sends an email in Automatic, or a scheduled run tries to
- **THEN** a card asks first in Automatic, and the scheduled run stops without sending

### Requirement: Automatic in a code task asks only at the sandbox's edge
In the Automatic mode, a code task's calls that stay in its sandbox SHALL run without a card. A card SHALL still appear for a command with a network the person did not open, a push or pull request, what is hard to undo, and what sends something out. Where no sandbox can run, Automatic SHALL ask once per chat before a task's edits and commands, and say why.

#### Scenario: Work in the sandbox
- **WHEN** a code task in Automatic edits a file in its worktree and runs its tests in the sandbox
- **THEN** no card appears

#### Scenario: A push
- **WHEN** a code task's model runs `git push origin HEAD` in Automatic
- **THEN** a card asks, saying it publishes the task's work

#### Scenario: No sandbox here
- **WHEN** a code task runs in Automatic on a computer without bubblewrap or Podman and the model edits a file
- **THEN** a card asks, saying work cannot be isolated here, and allowing it covers the task's next edits and commands
