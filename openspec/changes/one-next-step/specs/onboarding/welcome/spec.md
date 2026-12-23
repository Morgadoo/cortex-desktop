## ADDED Requirements

### Requirement: Replacing a saved server is said in plain words
When a server of the same kind is saved, setup SHALL ask before it is replaced, with a choice that says the new server is used from now on and names the one it takes the place of. Without that choice nothing SHALL be saved.

#### Scenario: A second server
- **WHEN** a server is saved and the person chooses a model from another address
- **THEN** setup shows the choice "Use this server from now on", with the address of the server that it replaces

#### Scenario: Continuing without the choice
- **WHEN** the person continues without choosing it
- **THEN** setup keeps the saved server and says what to choose, or that the person can go back
