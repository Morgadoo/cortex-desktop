## ADDED Requirements

### Requirement: Notes do not go around the classification
The notes tools, the search of a project's notes and `rules_check` SHALL give a model elsewhere no note that holds a confidential section or decision, and SHALL NOT change one for it, also when the file has another name or place in the folder. The answer SHALL be the one for a note that is not there. A note that the person wrote and that holds none SHALL be given as before.

#### Scenario: A page that was renamed
- **WHEN** the person renames the file of a confidential section in the connected folder, and a model elsewhere searches, reads or edits the notes
- **THEN** it is answered as if the file were not there

#### Scenario: A rule made from a decision
- **WHEN** a rule was made from a decision whose chat became confidential, and a model elsewhere checks the rules or reads the notes
- **THEN** it gets neither the rule nor what the rule found

#### Scenario: The person's own notes
- **WHEN** a project has one confidential section and its folder has other notes of the person
- **THEN** a model elsewhere still reads those

### Requirement: The notebook, decisions and tasks are classified in the window
The person SHALL be able to classify a project's notebook, decisions and tasks, and their own task list, with the same control as an artifact's. The control SHALL say what the mark does, that a chat which read a confidential task list changes no more tasks, and that what is in a connected folder stays there. An entry that is confidential because of its chat SHALL be marked.

#### Scenario: Marking the tasks
- **WHEN** the person opens the control of a task list
- **THEN** it says that a chat which read the list becomes confidential and changes no more tasks
