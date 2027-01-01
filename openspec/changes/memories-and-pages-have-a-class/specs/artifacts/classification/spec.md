## ADDED Requirements

### Requirement: Memories and knowledge pages have a classification
A new memory or knowledge page SHALL get the classification that the person chose for new content. It SHALL count as confidential while its own classification or any chat it came from is confidential, looked up each time it is read. An entry from before this version with no known chat SHALL stay Internal. A classification or a chat that is there and cannot be read SHALL count as confidential.

#### Scenario: The chat becomes confidential later
- **WHEN** the assistant saved a memory in a chat, the chat becomes confidential, and another chat asks a model elsewhere
- **THEN** that model does not get the memory

#### Scenario: The person corrects a memory
- **WHEN** the person edits the text of a memory that came from a confidential chat
- **THEN** the memory is still confidential

### Requirement: A deleted chat leaves its class
When the chats an entry came from are deleted, the entry SHALL keep the class that they last gave it.

#### Scenario: Deleted for good
- **WHEN** a confidential chat is deleted, also from "Recently deleted"
- **THEN** the memories and pages that came from it are still confidential

### Requirement: Confidential entries are given only here
A model on another machine SHALL get no word and no title of a confidential memory or page: not with the prompt, from a tool, in an answer from "Search everything", or in an improvement of the page's text.

#### Scenario: Looking for it
- **WHEN** a model elsewhere calls `recall`, `knowledge_search` or `knowledge_read` for a confidential entry
- **THEN** the answer does not hold it

### Requirement: An open chat is told that there are some
With a model on this computer, confidential entries SHALL come with the prompt only in a chat that is confidential already. In another chat the model SHALL be told only how many there are. When it looks one up, the chat SHALL count as confidential and SHALL say so to the person.

#### Scenario: An ordinary chat on a model here
- **WHEN** the person sends a message that no confidential entry is needed for
- **THEN** the chat does not become confidential

### Requirement: An earlier Cortex does not open them
On a synced device with an earlier Cortex, a confidential entry SHALL NOT be in the lists that it gives to models, and its classification SHALL still be there after that Cortex saved its lists.

#### Scenario: Saved there
- **WHEN** an earlier Cortex adds a memory and syncs
- **THEN** the confidential memories are still there and still confidential

### Requirement: The person sees and changes the classification
Wherever the window lists memories or knowledge pages, a confidential one SHALL be marked, and the person SHALL be able to change its classification with the same control as an artifact's. One that is confidential because of its chat SHALL say so.

#### Scenario: Taking the mark away
- **WHEN** the person chooses Internal for a memory with no confidential chat
- **THEN** models elsewhere may get it again
