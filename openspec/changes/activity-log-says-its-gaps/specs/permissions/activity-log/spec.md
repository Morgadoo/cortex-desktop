## ADDED Requirements

### Requirement: The log says when it has gaps
An action SHALL NOT be stopped because its entry cannot be written, except where an entry is required before remote dispatch. While the log cannot record, its windows and its card SHALL say so with the reason and what to do, without a notification for each failure, and SHALL NOT state that nothing is missing. Once it can record again, one entry SHALL say between which times activity was not recorded, with the number when known. A part that cannot be read SHALL be named where the list is shown.

#### Scenario: No keychain
- **WHEN** the computer gives no keychain and a chat is answered
- **THEN** the chat works, nothing of the log is written, and the activity window says that new activity is not being recorded and why

#### Scenario: Recording starts again
- **WHEN** three entries could not be written and a fourth can
- **THEN** the log holds one `gap` entry saying three, before the fourth, and verification succeeds

#### Scenario: A number that could not be kept
- **WHEN** the count could not be saved and Cortex was restarted
- **THEN** the gap entry says that some activity was not recorded

#### Scenario: A damaged log
- **WHEN** the log cannot be continued and the person clears it
- **THEN** a new log starts with a `cleared` entry
