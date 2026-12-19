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
