## ADDED Requirements

### Requirement: Completion needs a substantive answer and evidence for edits
A task SHALL persist an unverified reason and show Needs you for an empty answer, an announcement alone, a textual imitation of a tool call, or source-code edits whose last test command in this turn failed. Source-code edits with no test command in this turn SHALL stay To review with a note that no test was run. Edits to documents, settings or other non-source files SHALL need no test.

#### Scenario: An announcement alone
- **WHEN** the final answer is “Let me check the file:”
- **THEN** the task needs the person and explains that only an announcement was made

#### Scenario: Tests fail
- **WHEN** a turn edits source files and the last test command fails
- **THEN** the task needs the person and explains that the tests failed

#### Scenario: Tests are missing
- **WHEN** a turn edits source files and runs no test command
- **THEN** the task is To review and its badge says that no test was run

#### Scenario: Documentation edit
- **WHEN** a turn edits only Markdown files and runs no test
- **THEN** the task is To review without a note

#### Scenario: An ordinary closing
- **WHEN** the final answer is “Let me know if you need anything else.” or JSON that names no offered tool
- **THEN** the answer is not treated as an announcement or a tool call

#### Scenario: Read-only review
- **WHEN** a turn answers a question without changing files
- **THEN** the answer can be verified without a diff or tests
