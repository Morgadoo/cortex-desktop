## ADDED Requirements

### Requirement: A code task keeps its model and shows its usage
Opening a code task's chat SHALL bring back the model the task last ran with, as long as that model is still offered; only choosing another model in the task's chat SHALL change it. The task's header SHALL show the model, the tokens used and the cost, in simple and advanced mode.

#### Scenario: A model used in another chat
- **WHEN** the user ran a task with one model, then used another model in a plain chat, and opens the task's chat again
- **THEN** the composer shows the task's model, and the next message runs with it

#### Scenario: The header
- **WHEN** a code task's chat is open
- **THEN** its header shows the model's name, the tokens in thousands and the cost when the provider prices it

### Requirement: A code task's turn has its own limits
A code task's turn SHALL be allowed up to 200 model steps, and SHALL stop when it spends $2 or runs for 30 minutes, by default; a chat that is not a code task SHALL keep 24 steps. When a limit is reached, the last step SHALL be asked for a summary of what is done and what is left, without tools. The three limits SHALL be an advanced setting.

#### Scenario: A long task
- **WHEN** a code task needs 60 steps to finish
- **THEN** the turn does not stop at step 24

#### Scenario: The budget is spent
- **WHEN** a code task's turn has cost more than its cost limit
- **THEN** the next step is its last, and the assistant summarises instead of calling tools

### Requirement: A code task's prompt says how to work
A code task's system prompt SHALL include short working rules (at most about 300 tokens): finish what was asked, search then read by line, edit with exact copied text and never repeat a failed call, run the project's checks with the shell tool when it is offered, and end with a summary that never claims a failed change.

#### Scenario: Without the shell
- **WHEN** the shell tool is not offered to a code task
- **THEN** the rules do not tell the model to run commands
