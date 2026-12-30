## MODIFIED Requirements

### Requirement: The mode pill in Chat and Code
The composer SHALL show the mode pill in Chat and in Code, and not in a project. In Code (a chat with a working folder, or the Code home) the pill SHALL offer the Code modes and a chat SHALL keep the mode its pill shows; elsewhere it SHALL offer the two Chat settings. A new profile SHALL start in Automatic in both, and a choice the person saved SHALL be kept. Settings and the pill SHALL call a mode by the same name, and Automatic SHALL say what it does without asking and what it asks about.

#### Scenario: A new profile
- **WHEN** a person opens a chat and the Code home for the first time
- **THEN** both show Automatic, and Settings → "When Cortex asks first" shows Automatic too

#### Scenario: A saved choice
- **WHEN** the person chose to be asked first in Chat and opens Cortex again
- **THEN** Chat still asks first, and Code keeps its own choice

#### Scenario: What the menu says
- **WHEN** the person opens the pill's menu
- **THEN** Automatic says that it works in the folders they gave it and asks before sending, publishing, paying or deleting for good, and when it is not sure

#### Scenario: Act on its own
- **WHEN** the user chooses Automatic in Settings → Privacy and sends a message in a chat
- **THEN** the message is sent in the auto mode, where only steps that are hard to undo ask
