## ADDED Requirements

### Requirement: Completion needs a substantive answer and evidence for edits
A task SHALL persist an unverified reason and show Needs you for an empty answer, an announcement alone, a textual imitation of a tool call, or edits without a passing last test command in this turn.

#### Scenario: An announcement alone
- **WHEN** the final answer is “Let me check the file:”
- **THEN** the task needs the person and explains that only an announcement was made

#### Scenario: Tests fail or are missing
- **WHEN** a turn edits files and the last test command fails or no test ran
- **THEN** the badge distinguishes failing tests from missing tests and offers no clean review status

#### Scenario: Read-only review
- **WHEN** a turn answers a question without changing files
- **THEN** the answer can be verified without a diff or tests
