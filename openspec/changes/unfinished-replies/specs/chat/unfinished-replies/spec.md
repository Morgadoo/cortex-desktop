## ADDED Requirements

### Requirement: Words on screen survive Cortex closing

Text a running reply has shown SHALL be kept within about a second, whether or not more text follows, and shown when the chat is opened again, said to be unfinished, with a way to continue it.

#### Scenario: Silence after a few words

- **WHEN** a reply writes a sentence, goes silent, and Cortex closes
- **THEN** the chat opened again shows the sentence, says Cortex closed before the answer finished, and offers Continue

### Requirement: Temporary chats leave nothing

The unfinished text of a temporary chat SHALL NOT be written to disk.

#### Scenario: A temporary chat is interrupted

- **WHEN** a temporary chat's reply is being written
- **THEN** no file holds its text apart from what temporary chats already keep

### Requirement: A failure opened again offers another model

The card of a failed reply in a chat opened again SHALL offer another model under the same conditions and limits as when it failed.

#### Scenario: Reopened after a restart

- **WHEN** a reply failed for a reason another model can solve and Cortex was restarted
- **THEN** the card offers "Use another model" and the picker marks the model that failed
