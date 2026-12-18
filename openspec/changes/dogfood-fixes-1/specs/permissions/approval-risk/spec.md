## ADDED Requirements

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
