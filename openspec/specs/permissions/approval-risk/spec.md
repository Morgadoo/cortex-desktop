# permissions/approval-risk Specification

## Purpose

The Decisor's risk score on tool calls can only make the app ask for approval more often, never less, and the approval card says why it asks and whether the chat has read untrusted content.

## Requirements

### Requirement: The risk score can only add an approval
Before a tool call that can change something runs without asking under the chat's approval mode, the app SHALL ask the Decisor how risky the call is, on a scale from routine to destructive. The call SHALL ask for approval unless the Decisor gives "routine" a probability of at least 0.9. The Decisor's answer SHALL NOT let a call run that the approval mode, the destructive-call rules or the untrusted-content gate would ask about or refuse.

#### Scenario: Full auto and a risky call
- **WHEN** in Full auto the model sends an email, and the Decisor scores it as hard to undo
- **THEN** an approval card appears before it is sent

#### Scenario: Routine work stays quiet
- **WHEN** in Full auto the model edits a file in the project, and the Decisor is sure it is routine
- **THEN** the edit runs without a card

#### Scenario: Any answer, never weaker
- **WHEN** the Decisor returns any probabilities at all, including malformed ones
- **THEN** the final decision asks whenever the base rules ask

### Requirement: A destructive action always asks
A call the app's existing rules find destructive (deleting files, forced pushes, hard resets, formatting a disk, the app's own data, and the rest of that list) SHALL ask for approval in every approval mode in which someone is watching, and SHALL be refused where nobody is, whatever the Decisor says, including a 0% risk.

#### Scenario: Deleting a file in the most permissive mode
- **WHEN** in Full auto the model deletes a file, and the Decisor says the risk is zero
- **THEN** an approval card appears, and the file is deleted only if the user approves

### Requirement: The Decisor's failure changes nothing
When the Decisor cannot answer, fails, or does not answer within 400 milliseconds, the call SHALL be gated exactly as it would be without the Decisor. Scheduled runs, where nobody can answer a card, SHALL NOT consult it.

#### Scenario: A slow Decisor
- **WHEN** the Decisor takes longer than 400 milliseconds
- **THEN** the call proceeds under the approval mode's own rules, neither blocked nor approved by the Decisor

### Requirement: The card says why the Decisor asks
When the Decisor raises an approval, the card SHALL say so in one short sentence that names the kind of risk (beyond the request, hard to undo, or destructive), in the user's language. A call the user already approved on a card for this call SHALL NOT show a second card for the Decisor's sake.

#### Scenario: A raised ask
- **WHEN** the Decisor raises an approval for a call it scores as hard to undo
- **THEN** the card reads "The Decisor asks first: this may be hard to undo." in the user's language

### Requirement: The card says when the chat read untrusted content
When the chat's approval mode shows a card for a call that the untrusted-content gate would also ask about, the card SHALL say which untrusted sources the conversation has read, because approving the card also answers that gate.

#### Scenario: A command after reading a web page
- **WHEN** a chat that read a web page asks to approve a call that sends data out
- **THEN** the card says the conversation has read content from the web

### Requirement: The user can make sending and paying always ask
The app SHALL offer an advanced setting, off by default, to always ask before sending messages and paying. When it is on, a tool that sends email or messages or pays SHALL ask for approval in every approval mode in which someone is watching and SHALL be refused in scheduled runs, whatever the Decisor says. When it is off, those calls SHALL follow the approval mode and the Decisor as before.

#### Scenario: Off by default
- **WHEN** the setting is off and a scheduled run the user allowed to make changes sends an email
- **THEN** it is sent without asking, as before

#### Scenario: On
- **WHEN** the setting is on and the model sends an email in Full auto, or a scheduled run tries to
- **THEN** a card asks first in Full auto, and the scheduled run stops without sending

### Requirement: The card asks who acts and what it would do
The approval card's question SHALL be one sentence, in the user's language, that names who acts (the assistant, or the agent by its name) and what the call would do in words. A call on an agent's machine SHALL say so. A Ligação's tool SHALL keep its own name, with the Ligação's name. The question SHALL NOT be built from untranslated pieces or show a tool's id as the actor.

#### Scenario: A click inside the agent's machine
- **WHEN** the agent "Preenche Forms", which has a machine, asks to click on its screen and the interface is in Portuguese
- **THEN** the card asks "Permitir que o agente Preenche Forms clique no ecrã da máquina dele?"

#### Scenario: A Ligação's tool in a plain chat
- **WHEN** a chat with no agent asks to run the tool `send_email` of the Ligação Gmail
- **THEN** the card asks "Allow the assistant to use Send email from Gmail?" in the user's language

### Requirement: The card's reasons are translated
Every reason the app gives for asking in every mode (a command that is hard to undo, sending or paying, the app's own data, an action on a machine that does not say what it does) SHALL be shown in the user's language, as part of the card's sentence. A reason written by a model (Auto's check) is shown as written.

#### Scenario: Sending from the machine
- **WHEN** an irreversible action on the agent's machine asks and the interface is in Portuguese
- **THEN** the card reads "Pergunta mesmo no modo atual: envia algo a outras pessoas ou serviços."

### Requirement: Commands that only read do not ask
A shell command SHALL run without an approval card when a strict parser proves it only reads: each part is a known reading program with harmless options, joined only by `|`, `&&` or `||`, with no substitution, redirection to a file, `;` or background `&`. In a code task's sandbox it SHALL run without asking; on this computer it SHALL also name no path outside the chat's folder. Anything else SHALL ask as before.

#### Scenario: Reading in a task
- **WHEN** a code task's model runs `grep -rn total src | head -20` in Ask mode
- **THEN** no card is shown and the command runs in the task's sandbox

#### Scenario: A pipe into a writer
- **WHEN** the model runs `grep -l x src | xargs rm`, `cat a > b`, `find . -delete`, `sed -i s/a/b/ f`, `ls; rm f` or `cat $(echo f)`
- **THEN** a card asks as before

#### Scenario: Reading outside the folder on this computer
- **WHEN** a chat with a folder on this computer runs `cat ~/.ssh/id_ed25519`
- **THEN** a card asks

### Requirement: One switch for the Shell
The Shell's card in Ligações and "Allow shell commands" in Settings SHALL be one setting: changing either SHALL change the other.

#### Scenario: Turned on in Ligações
- **WHEN** the user turns the Shell on in Ligações
- **THEN** Settings shows shell commands allowed, and the card does not say it needs setup

### Requirement: Automatic in a code task asks only at the sandbox's edge
In the Automatic mode, a code task's calls that stay in its sandbox SHALL run without a card. A card SHALL still appear for a command on this computer or with the network, a push or pull request, what is hard to undo, and what sends something out. Where no sandbox can run, Automatic SHALL ask before a task's edits and commands, and say why.

#### Scenario: Work in the sandbox
- **WHEN** a code task in Automatic edits a file in its worktree and runs its tests in the sandbox
- **THEN** no card appears

#### Scenario: A push
- **WHEN** a code task's model runs `git push origin HEAD` in Automatic
- **THEN** a card asks, saying it publishes the task's work

#### Scenario: No sandbox here
- **WHEN** a code task runs in Automatic on a computer without bubblewrap or Podman and the model edits a file
- **THEN** a card asks, saying this computer has no sandbox for code tasks

### Requirement: Confined chat checks
Chat SHALL default to Auto and allow reversible sandbox tests while retaining approval for irreversible or unconfined operations.

#### Scenario: Local Node test
- **WHEN** a sandboxed Node heredoc reads the chat's game.js in Auto
- **THEN** no approval interrupts the test

### Requirement: Readable approval details
Approval cards SHALL summarize the action and target with an icon and offer expandable fields without raw JSON.

#### Scenario: Sending mail
- **WHEN** an email to two recipients requires approval
- **THEN** the summary gives the recipient count and the decision buttons remain available
