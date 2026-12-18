## ADDED Requirements

### Requirement: Work states use one vocabulary in every view
The window SHALL name a code task's state with one of six words, defined in one place and used by the Code sidebar, the Code page, the board and Activity: Na fila, A trabalhar, Precisa de ti (an approval or an answer only), Para rever, Concluída, Interrompida. Every badge SHALL have a tooltip that says what it means, and every count badge SHALL say what it counts.

#### Scenario: A task never sent a message
- **WHEN** a task was created and no message was sent to it
- **THEN** its badge reads "Na fila" in every view, never "Inativa"

#### Scenario: A failed run
- **WHEN** a task's last turn ended with an error
- **THEN** its badge reads "Interrompida", not "Precisa de ti"

#### Scenario: The Agents badge
- **WHEN** one task waits for an approval and two tasks are to review
- **THEN** the Agents badge shows 1, and its tooltip says it counts what waits for the person's approval or answer

### Requirement: A task waits while any of its cards is open
A code task SHALL be "Precisa de ti" while any approval card of its chat is open, whichever check asked (the chat's mode or the untrusted-content gate), and SHALL go back to working only when the last one is answered. A card SHALL wait as long as the chat's own cards (15 minutes) and SHALL be answered only by its buttons, by stopping the turn, or by that wait running out; opening another task or page SHALL NOT answer it.

#### Scenario: Two cards at once
- **WHEN** a task's turn asks two approvals in the same step and one is answered
- **THEN** the task is still "Precisa de ti", and it is "A trabalhar" once the second is answered

#### Scenario: The untrusted-content card
- **WHEN** a task's chat read a command's output and its next call asks on the untrusted-content card
- **THEN** the task's badge reads "Precisa de ti" while the card is open

#### Scenario: Working in another task
- **WHEN** a task's card is open and the person works in another task for five minutes
- **THEN** the card is still open and the call has not been refused

### Requirement: A background task that starts waiting says so
When a task starts waiting for an approval or an answer and its chat is not on screen, the window SHALL show a toast naming the task and what it waits for; when the window is not focused and finish notifications are on, the app SHALL also show a system notification.

#### Scenario: Waiting in the background
- **WHEN** the person is on the board and a task asks for an approval
- **THEN** a toast says "«Task» precisa de ti: está à espera da tua aprovação."

### Requirement: Each chat keeps its own model and mode
A model or Code mode picked in a saved chat SHALL be that chat's; the composer SHALL show the chat's own when the chat opens. A model or mode picked where no chat is open SHALL be the one new chats start with.

#### Scenario: Two tasks, two models
- **WHEN** the person picks Claude Haiku in task A and Mistral in task B, then opens task A
- **THEN** the composer shows Claude Haiku, and task A's next message runs with it

#### Scenario: Asking first in one task
- **WHEN** the person sets task A to "Pergunta antes de editar" and task B is in Automático
- **THEN** task B's edits run without a card

### Requirement: Branch and folder names keep accented letters as plain ones
A task's branch and worktree folder names SHALL turn accented Latin letters into plain ones (á→a, ç→c, ß→ss, œ→oe) instead of dropping them.

#### Scenario: An accented title
- **WHEN** the person creates the task "Adicionar função de IVA"
- **THEN** its branch is `cortex/adicionar-funcao-de-iva`

### Requirement: The queue explains its limit
A queued task's badge SHALL read "Na fila · N", and its tooltip SHALL say its place, that it starts when one finishes, the limit of tasks at once and that the limit changes in Settings.

#### Scenario: A fourth task
- **WHEN** three tasks are working with the limit at 3 and a fourth is sent a message
- **THEN** its badge reads "Na fila · 1" and its tooltip says "máximo 3 em simultâneo, muda em Definições"

### Requirement: Tasks that changed the same file are told
A task's Changes SHALL list, above the diff, each other active task of the same repository that changed one of the same files, with the files, as a note that does not block anything.

#### Scenario: Two tasks edit one file
- **WHEN** tasks A and B both changed `src/prices.py` and the person opens A's Changes
- **THEN** a note reads "Esta tarefa e «B» mudaram o mesmo ficheiro: src/prices.py."

### Requirement: A new task opens its chat
Creating a task SHALL open its chat, ready for its first message.

#### Scenario: Creating a task
- **WHEN** the person creates a task from "Nova tarefa"
- **THEN** the task's chat is open and its row is selected in the sidebar

### Requirement: Pull request, merge and orphan states use the work words
While a task's pull request is open, its badge SHALL read "PR aberto", "CI a correr", "CI a falhar" or "CI passou", with a tooltip that starts with "Para rever"; once merged and not yet cleaned up it SHALL read "Concluída", and when its worktree is gone "Interrompida". A running, queued or waiting turn SHALL still show as such.

#### Scenario: A PR with passing checks
- **WHEN** a task's PR is open and all its checks passed
- **THEN** its badge reads "CI passou" in the sidebar and on the Code home

#### Scenario: Merged
- **WHEN** a task's PR was merged
- **THEN** its badge reads "Concluída"

## REMOVED Requirements

### Requirement: Pull request, merge and orphan states have badges
**Reason**: "Integrada" and "Órfã" become the shared words Concluída and Interrompida.
**Migration**: Replaced by "Pull request, merge and orphan states use the work words", which keeps the scenario "A PR with passing checks".
