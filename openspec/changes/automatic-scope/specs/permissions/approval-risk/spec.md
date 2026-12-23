## MODIFIED Requirements

### Requirement: A destructive action always asks
A call the app's existing rules find destructive (such as deleting files, forced pushes, hard resets and the app's own data) SHALL ask in every approval mode in which someone is watching or a scheduled run may pause for the answer, and SHALL be refused where nobody can answer, whatever the Decisor says. The one exception is a delete in a code task's worktree that the restore point can put back, as `permissions/automatic-scope` describes.

#### Scenario: Deleting a file in the most permissive mode
- **WHEN** in Full auto the model deletes a file, and the Decisor says the risk is zero
- **THEN** an approval card appears, and the file is deleted only if the user approves

#### Scenario: A build folder in a task
- **WHEN** a code task in Automatic deletes `build` in its isolated worktree and the turn has a restore point
- **THEN** it runs without a card

### Requirement: The user can make sending and paying always ask
Sending messages and paying SHALL ask every time in every approval mode in which someone is watching, whatever the Decisor says. A scheduled run SHALL NOT pay without the person's yes on its card, and SHALL be refused where it may not pause. The app SHALL offer an advanced setting, off by default, that also makes sending in scheduled runs need that yes. When it is off, a scheduled run the user allowed to make changes SHALL be able to send.

#### Scenario: Off by default
- **WHEN** the setting is off and a scheduled run the user allowed to make changes sends an email
- **THEN** it is sent without asking, as before

#### Scenario: Someone is watching
- **WHEN** the setting is off and the model sends an email in Automatic
- **THEN** a card asks first

#### Scenario: On
- **WHEN** the setting is on and the model sends an email in Automatic, or a scheduled run tries to
- **THEN** a card asks first in both, and a scheduled run that may not pause does not send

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

### Requirement: Commands that only read do not ask
A shell command SHALL run without an approval card when a strict parser proves it only reads: each part is a known reading program with harmless options, joined only by `|`, `&&` or `||`, with no substitution, redirection to a file, `;` or background `&`. Without isolation it SHALL also name no path outside the chat's folder, in an option either, SHALL NOT be `git` and SHALL NOT have asked for this computer. Anything else SHALL ask as before.

#### Scenario: Reading in a task
- **WHEN** a code task's model runs `grep -rn total src | head -20` in Ask mode
- **THEN** no card is shown and the command runs in the task's sandbox

#### Scenario: A pipe into a writer
- **WHEN** the model runs `grep -l x src | xargs rm`, `cat a > b`, `find . -delete`, `sed -i s/a/b/ f`, `ls; rm f` or `cat $(echo f)`
- **THEN** a card asks as before

#### Scenario: Reading outside the folder on this computer
- **WHEN** a chat with a folder on this computer runs `cat ~/.ssh/id_ed25519`
- **THEN** a card asks

#### Scenario: Git without isolation
- **WHEN** a chat runs `git status` where nothing isolates it
- **THEN** it asks as any other command there does, and in a task's sandbox it does not
