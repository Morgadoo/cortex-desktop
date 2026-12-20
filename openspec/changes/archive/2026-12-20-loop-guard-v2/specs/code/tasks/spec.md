## ADDED Requirements

### Requirement: Loops stop independently of budget warnings
The turn SHALL nudge once per streak, record each nudge in local traces, then stop with a translated explanation and a resumable `loop` limit if the pattern persists. Existing conversations SHALL still load.

#### Scenario: Repeated action
- **WHEN** a tool repeats with the same trimmed arguments, including successful calls
- **THEN** call 3 nudges and call 6 stops, counting polling calls only while results match

#### Scenario: Repeating cycle
- **WHEN** two or three actions and their results repeat for 12 calls
- **THEN** the guard nudges and stops after six more matching calls

#### Scenario: No progress
- **WHEN** calls change no files, start no new commands and read nothing new
- **THEN** call 40 without progress nudges and call 80 stops

#### Scenario: Announcements
- **WHEN** consecutive answers only announce work without calling tools
- **THEN** answer 2 nudges and answer 4 stops
