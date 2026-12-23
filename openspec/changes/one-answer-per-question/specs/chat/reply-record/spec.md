## Purpose

Say what a reply keeps and shows of the work behind it, so that a person reads each thing once and never finds words they did not write under their name.

## ADDED Requirements

### Requirement: The app's own messages are never the person's
A message that the engine writes into a chat, to continue a reply or to check it before its end, SHALL show as a note in the reply it belongs to. The outline, the pinned question, a shared page, an export and the last message offered for editing SHALL NOT take it as the person's.

#### Scenario: A run that checked its work
- **WHEN** the person opens the chat of a run in which the engine asked for one more check
- **THEN** the reply has a note that says so, and no message of the person's holds the check

### Requirement: A reply that was cut keeps its thought
When the person stops a reply, or it breaks off for good, the chat SHALL keep what the model had thought, folded as other thoughts are, also when no text had come. No request to a model SHALL carry it.

#### Scenario: Stop while the model thinks
- **WHEN** the person stops a reply that had only thought
- **THEN** the thought stays in the chat, also after the app restarts, and the message is still offered an answer

#### Scenario: The message is asked again
- **WHEN** the person asks for that reply again
- **THEN** the thought that was cut goes with the reply that it belonged to

### Requirement: A failed web search is said once
When no search of a reply reached the web, one quiet line under the answer SHALL say that no web pages were used, with the way to a search service. The step SHALL name the failure once, with its reason in words and without what only the model is told. Links in an answer that read no page SHALL NOT be listed as its sources.

#### Scenario: Every search service refuses
- **WHEN** both searches of a reply fail and no page was read
- **THEN** the answer has one line with the offer of a search service, no error card and no sources

#### Scenario: No connection
- **WHEN** no search service could be reached
- **THEN** the line says that there is no connection to the internet and offers no search key

### Requirement: A question of the model's is asked in one place
While a question to the person waits, its words SHALL be on its card only. The step that asks SHALL stay folded, and no other line of the reply SHALL say that it waits.

#### Scenario: The model asks how to send a report
- **WHEN** the model asks a question with four options
- **THEN** the reply shows one line, "Asking you", and the card has the question and the options
