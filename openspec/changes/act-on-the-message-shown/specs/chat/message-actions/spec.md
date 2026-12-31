## ADDED Requirements

### Requirement: An action is about the message shown
Deleting, editing, rewriting, rating, bookmarking and branching from a message SHALL name it by its number and the time it was sent, or its text when no time was saved. If one of the messages is not the same any more, Cortex SHALL do nothing, say that the chat has changed and show it again. What the person was typing in an editor SHALL NOT be lost.

#### Scenario: Another device deleted an earlier message
- **WHEN** a sync brings the chat without its first message and the person deletes the second in a view from before
- **THEN** nothing is deleted, and the chat is shown as it is now

#### Scenario: Two windows on one chat
- **WHEN** a message is deleted in one window and several are deleted in the other, one of which is not the same any more
- **THEN** none of them is deleted
