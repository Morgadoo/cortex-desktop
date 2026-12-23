## ADDED Requirements

### Requirement: A failed action says what did not happen
When an action in Code fails, the app SHALL show a sentence of its own, translated, that says what did not happen and what to do next. It SHALL stay on screen until the person closes it, retries or leaves the place.

#### Scenario: Git refuses to archive a task
- **WHEN** the person archives a task and Git fails
- **THEN** the window says the task was not archived and that it is still in the list
- **AND** the message does not leave by itself

### Requirement: The program's own words are under Details
Words that come from Git, `gh`, `glab` or another program SHALL NOT be the main text. They SHALL be under "Details", closed at first, untranslated, read from left to right, with a button that copies them.

#### Scenario: A push is refused by the server
- **WHEN** a push fails with a message from Git
- **THEN** the main text is the app's sentence
- **AND** Details holds Git's message and a Copy button

#### Scenario: The app itself refuses
- **WHEN** the error is the app's own sentence, with no program's words
- **THEN** it is shown as written and there is no Details

### Requirement: The mark stays between the backend and the window
The line that marks a program's words SHALL reach only the window. Logs, the activity log, notifications, messenger replies and tool results for a model SHALL carry the words without it.

#### Scenario: A tool fails with a program's words
- **WHEN** a tool call fails with text that marks a program's words
- **THEN** the model and the activity log get the words and no mark line
