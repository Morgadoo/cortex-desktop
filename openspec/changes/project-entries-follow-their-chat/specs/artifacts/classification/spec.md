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

### Requirement: A chat deleted for good leaves its id
When a confidential chat is deleted for good, what came from it SHALL stay confidential, also in an earlier version that is put back. When this cannot be saved, the chat SHALL NOT be deleted.

#### Scenario: Deleted, then an earlier version
- **WHEN** a confidential chat is deleted from "Recently deleted" and the person restores an earlier version of the notebook
- **THEN** the sections that came from that chat are still confidential

### Requirement: Confidential project entries are given only here
A model on another machine SHALL get no word, title or id of a confidential section, decision or task: not with the prompt, from a tool, in a delegated task or in an update of the notebook. An answer SHALL NOT say that there is one.

#### Scenario: Every way there is
- **WHEN** a model elsewhere searches the project, lists or changes tasks, proposes the same decision, checks the rules or reads the notes
- **THEN** the answers are those of a project without the confidential entries

#### Scenario: Updating the notebook
- **WHEN** the notebook is updated from the cards of open chats
- **THEN** the request holds no confidential section, and the confidential sections stay as they were

### Requirement: A model here is told that there are some
In a chat that is not confidential, a model on this computer SHALL be told how many confidential entries there are, and SHALL get them when it looks them up. The chat SHALL then count as confidential.

#### Scenario: An ordinary question
- **WHEN** the person asks a model here something that needs no confidential entry
- **THEN** the chat does not become confidential

### Requirement: Notes do not go around the classification
The notes tools and the search of a project's notes SHALL give a model elsewhere no note that holds a confidential section or decision, and SHALL NOT change one for it, also when the file has another name or place in the folder. What is in the folder SHALL stay there.

#### Scenario: A page that was renamed
- **WHEN** the person renames the file of a confidential section in the connected folder, and a model elsewhere searches, reads or edits the notes
- **THEN** it is answered as if the file were not there

### Requirement: The notebook, decisions and tasks are classified in the window
The person SHALL be able to classify a project's notebook, decisions and tasks, and their own task list, with the same control as an artifact's. The control SHALL say what the mark does, that a chat which read a confidential task list changes no more tasks, and that what is in a connected folder stays there. An entry that is confidential because of its chat SHALL be marked.

#### Scenario: Marking the tasks
- **WHEN** the person opens the control of a task list
- **THEN** it says that a chat which read the list becomes confidential and changes no more tasks
