## ADDED Requirements

### Requirement: An action is about the message shown
Deleting, editing, rewriting, rating, bookmarking and branching from a message SHALL name it by its number and the time it was sent, or its text when no time was saved. If one of the messages is not the same any more, Cortex SHALL do nothing, say that the chat has changed and show it again. What the person was typing in an editor SHALL NOT be lost.

#### Scenario: Another device deleted an earlier message
- **WHEN** a sync brings the chat without its first message and the person deletes the second in a view from before
- **THEN** nothing is deleted, and the chat is shown as it is now

#### Scenario: Two windows on one chat
- **WHEN** a message is deleted in one window and several are deleted in the other, one of which is not the same any more
- **THEN** none of them is deleted

### Requirement: A reply that went on is one reply
Deleting a message SHALL remove the whole exchange: the question and all of its reply, also when the reply stopped and went on with Continue. A "Continue." that the person wrote SHALL be a message of its own.

#### Scenario: Deleting after Continue
- **WHEN** a reply stopped, went on with Continue, and the person deletes the question or selects only the reply
- **THEN** the question and both parts of the reply are removed, and the messages before and after them stay

#### Scenario: Deleting a reply that failed
- **WHEN** a reply failed after some words and the person deletes its question
- **THEN** the failed part and its card leave the screen too
