## ADDED Requirements

### Requirement: Commands on this computer are approved in the app
The message for a command that runs on the person's computer without isolation SHALL say so and SHALL have no buttons, unless "Allow irreversible actions from the messenger" is on. In a confidential chat it SHALL say only that the agent needs approval.

#### Scenario: A command on this computer
- **WHEN** a chat asks to run a command on this computer and the irreversible setting is off
- **THEN** the message says that it runs on the person's computer and to open the app to approve it, with no buttons
