## MODIFIED Requirements

### Requirement: Work states use one vocabulary in every view
The window SHALL name a code task's state with one of six words, defined in one place and used by the Code sidebar, the Code page, the board, Today and Activity: Na fila, A trabalhar, Precisa de ti (including a decision after a limit), Para rever, Concluída, Interrompida. Every badge SHALL have a tooltip that says what it means, and every count badge SHALL say what it counts.

#### Scenario: A task never sent a message
- **WHEN** a task was created and no message was sent to it
- **THEN** its badge reads "Na fila" in every view, never "Inativa"

#### Scenario: A failed run
- **WHEN** a task's last turn ended with an error
- **THEN** its badge reads "Interrompida", not "Precisa de ti"

#### Scenario: The Agents badge
- **WHEN** one task waits for an approval and two tasks are to review
- **THEN** the Agents badge shows 1, and its tooltip says it counts work waiting for the person, including approvals, answers and decisions after a limit

#### Scenario: A stopped attempt survives a window restart
- **WHEN** the person restarts the app after a hard task limit before any file changed
- **THEN** that attempt appears once under Needs you in Activity, never also as Completed, and the board and Today agree on the limit reason
- **AND** opening it shows the original limit value even if the person has changed the settings for the next turn

#### Scenario: Other work remains visible
- **WHEN** an earlier successful attempt in the same conversation and a terminal run with the same title exist alongside a stopped task
- **THEN** neither independent result is hidden or assigned the stopped task's status

## ADDED Requirements

### Requirement: A stopped task explains the decision
The task SHALL distinguish cost, time, step and monthly stops from cancellation, failure, a warning and a pending approval. The conversation SHALL show the saved reason and value separately from the effective limits for Continue. It SHALL NOT invent an unavailable historical value or expose a confidential conversation's title or text in the overview.

#### Scenario: The next turn has different limits
- **WHEN** a task stops after an estimated USD 1.50 on a USD 1.00 cap and the person disables the cost cap
- **THEN** the old notice retains both amounts and the estimate label, but the next turn's preview has no cost cap
- **AND** reopening does not start work until the person chooses Continue, which resumes the original task once

#### Scenario: A step or time stop
- **WHEN** the person reopens a task stopped at ten steps or a one-minute limit
- **THEN** the saved notice identifies the correct unit and threshold and offers Continue
