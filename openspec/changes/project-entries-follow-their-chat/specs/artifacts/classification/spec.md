## ADDED Requirements

### Requirement: What a project keeps follows its chats
A section of a project's notebook, a decision and a task SHALL count as confidential while a chat it came from is confidential, looked up each time it is read. A chat that is there and cannot be read SHALL count as confidential. One chat SHALL NOT close the entries that came from others.

#### Scenario: The chat becomes confidential later
- **WHEN** the assistant wrote a section, a decision and a task in a chat, the chat becomes confidential, and another chat of the project asks a model elsewhere
- **THEN** that model gets none of the three, and still gets those that came from other chats

#### Scenario: The person corrects a word
- **WHEN** the person edits or renames a section that came from a confidential chat
- **THEN** the section is the person's and is still confidential

#### Scenario: The person splits a section
- **WHEN** the person puts a new heading in the middle of a section that came from a confidential chat
- **THEN** both sections are confidential

#### Scenario: The chat is open again
- **WHEN** a chat that was confidential for something it refers to is open again, also after it was deleted and put back
- **THEN** what came from it is open again

#### Scenario: Two sections with the same few words
- **WHEN** an open section and a confidential one both say "Nothing yet", and the person saves the notebook
- **THEN** the open section stays open

### Requirement: A chat deleted for good leaves its id
When a confidential chat is deleted for good, in whatever way, what came from it SHALL stay confidential, also in an earlier version that is put back and on the person's other devices. When this cannot be saved, the chat SHALL NOT be deleted for good.

#### Scenario: Deleted on another device
- **WHEN** a confidential chat is deleted on one device, and another device that had an older, open copy of it syncs
- **THEN** what came from that chat is confidential on both

#### Scenario: Deleted, then an earlier version
- **WHEN** a confidential chat is deleted from "Recently deleted" and the person restores an earlier version of the notebook
- **THEN** the sections that came from that chat are still confidential

### Requirement: Confidential project entries are given only here
A model on another machine SHALL get no word, title or id of a confidential section, decision or task: not with the prompt, from a tool, in a delegated task or in an update of the notebook. An answer SHALL NOT say that there is one.

#### Scenario: Every way there is
- **WHEN** a model elsewhere searches the project, lists tasks, changes one by its id, or proposes the same decision or task
- **THEN** the answers are those of a project without the confidential entries

#### Scenario: Updating the notebook
- **WHEN** the notebook is updated from the cards of open chats
- **THEN** the request holds no confidential section, and the confidential sections stay as they were

### Requirement: A model here is told that there are some
In a chat that is not confidential, a model on this computer SHALL be told how many confidential entries there are, and SHALL get them when it looks them up. The chat SHALL then count as confidential.

#### Scenario: An ordinary question
- **WHEN** the person asks a model here something that needs no confidential entry
- **THEN** the chat does not become confidential
