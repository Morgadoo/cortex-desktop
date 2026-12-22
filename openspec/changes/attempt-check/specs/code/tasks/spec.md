## MODIFIED Requirements

### Requirement: Completion needs a substantive answer and evidence for edits
A task SHALL persist an unverified reason. It SHALL show Needs you for an empty answer, an announcement alone, a textual imitation of a tool call or failed tests, and To review with the reason when the evidence for source-code edits is incomplete. The app's check SHALL come before the test commands the assistant ran. Edits to documents, settings or other non-source files SHALL need no test.

#### Scenario: An announcement alone
- **WHEN** the final answer is “Let me check the file:”
- **THEN** the task needs the person and explains that only an announcement was made

#### Scenario: Tests fail
- **WHEN** a turn edits source files, no app check runs and the last test command fails
- **THEN** the task needs the person and explains that the tests failed

#### Scenario: The app check disagrees with the assistant's run
- **WHEN** a turn edits source files, the assistant's last test command passes and the app check fails
- **THEN** the task needs the person and explains that the tests failed

#### Scenario: The check could not be completed
- **WHEN** a turn edits source files and the app check times out
- **THEN** the task is To review and its badge says that the check was not completed

#### Scenario: The tests changed
- **WHEN** a turn edits source files and the tests pass, but an existing test changed since the task began
- **THEN** the task is To review and its badge says that the tests changed

#### Scenario: Tests are missing
- **WHEN** a turn edits source files, the task has no check and the turn runs no test command
- **THEN** the task is To review and its badge says that no test was run

#### Scenario: Documentation edit
- **WHEN** a turn edits only Markdown files and runs no test
- **THEN** the task is To review without a note

#### Scenario: An ordinary closing
- **WHEN** the final answer is “Let me know if you need anything else.” or JSON that names no offered tool
- **THEN** the answer is not treated as an announcement or a tool call

#### Scenario: Read-only review
- **WHEN** a turn answers a question without changing files or running tests
- **THEN** the answer can be verified without a diff or tests
