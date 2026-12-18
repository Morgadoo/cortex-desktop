## ADDED Requirements

### Requirement: The mode pill is Code's only
The composer SHALL show the mode pill, and Shift+Tab SHALL cycle the modes, only in Code: a chat with a working folder or the Code home. A message sent anywhere else SHALL use the Chat approval setting, "Ask before acting" unless the person chose "Act on its own" in Settings → Privacy behind advanced options; a Code chat SHALL keep the mode its pill shows.

#### Scenario: A chat
- **WHEN** the user opens a chat with no working folder
- **THEN** the composer shows no mode pill, and a message is sent asking before acting

#### Scenario: A Code chat
- **WHEN** the user opens a Code chat
- **THEN** the mode pill shows its mode and Shift+Tab cycles it

#### Scenario: Act on its own
- **WHEN** the user chooses "Act on its own" in Settings → Privacy and sends a message in a chat
- **THEN** the message is sent in the auto mode, where only steps that are hard to undo ask
