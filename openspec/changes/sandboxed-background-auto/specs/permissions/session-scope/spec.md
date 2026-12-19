## ADDED Requirements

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
