# chat/unfinished-replies Specification

## Purpose

Keep what a reply already wrote when it is cut short, and say so calmly when the chat is opened
again.

## Requirements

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

### Requirement: Nothing outlives its chat
The unfinished text SHALL be kept while its chat is listed or in the trash, and removed when the chat is removed for good or at startup when neither has it.

#### Scenario: Emptying the trash
- **WHEN** a chat with an unfinished reply is deleted and the trash is emptied
- **THEN** its unfinished text is no longer on disk

### Requirement: Calm when nothing failed
A reply cut by closing Cortex or stopped by the person SHALL be shown without the failure colour. While the model list has not arrived, the composer SHALL name the chat's saved model or nothing, and SHALL NOT offer to add a provider.

#### Scenario: Cortex has just started
- **WHEN** a chat is opened before the model list arrives
- **THEN** no control says to add a provider

#### Scenario: Enter before the list arrives
- **WHEN** a message is sent before the model list arrives
- **THEN** it waits for the list and is then sent once
