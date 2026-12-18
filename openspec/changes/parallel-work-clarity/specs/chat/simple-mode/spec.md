## ADDED Requirements

### Requirement: A reasoning model's raw thinking is folded
The raw text of a reasoning step SHALL be drawn closed, under "Show the thinking", in simple and advanced mode, and SHALL open only when the person opens it; a run of only thinking SHALL NOT be opened as the live end of an answer.

#### Scenario: A reasoning model answers
- **WHEN** `local/mistral-5-nano` answers with a long thinking text
- **THEN** the answer shows a folded thinking line, and its text shows only after the person opens it
