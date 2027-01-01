# Design: notes-and-marks-for-project-entries

## Decisions

**D1. A note is compared, it has no class.** Before a note is searched, read, changed or checked for a model, it is compared with the confidential sections and decisions of every project, as the previous change finds them now. It is confidential when one of these holds:

| What is known | Also after |
|---|---|
| its place is the page of a confidential section, also in a folder that was detached since | the text was rewritten |
| it is a copy under `Caderno/History` of a notebook of which any version has a section from a confidential chat | the section was deleted |
| its name is the id of a confidential decision, as `Regras/<id>.md` and `Visão/<id>.md` have | the text was rewritten, or it was moved to another folder |
| it has a line of a confidential section or decision, by the rule of the previous change (16 letters or more, or a short text that is all of it) | it was renamed, moved or copied, or the folder was detached and chosen again |

The comparison uses the saved version of each notebook, and reads a folder only when it is the one that is asked about. So a folder that is away closes nothing.

**D2. A rule or a vision note made from a decision** follows that decision, and so its chat. The file says nothing of the chat and nothing is added to it: its name is the id of the decision, and the decision knows its chat. When the person renames the file and also writes it in other words, nothing tells it apart and it counts as the person's own.

**D3. What the person wrote stays readable as now.** A note that none of these names is given as before, to any model. What cannot be told apart counts as the person's own: the other choice would close their whole folder for one confidential chat. One case errs to the closed side: when a notebook or a log cannot be read, nothing says what is confidential, and no note is given to a model elsewhere until it can.

**D4. What each reader gets.** To a model elsewhere a confidential note is one that is not there: in the results of a search, when it is read, appended to or patched, and as the target of a link that `rules_check` names. A finding about a confidential rule is left out. A new note at the place of one is refused with the words of any other failure. A model on this computer gets it, and its chat is marked.

**D5. A page that a chat changes** with the notes tools keeps that chat, so the section it belongs to follows it.

**D6. The control and the badges** are as accepted: the control of other artifacts, on the notebook, the decisions and the tasks, which says what the mark does, that a chat which read a marked task list changes no more tasks, and that what is in a connected folder stays there. An entry that is confidential for its chat has the badge. New notebooks, logs and lists start as Internal.

## Layers

`chat/grounding/kept_notes.rs` compares a note and is used by `notes`, `project_search` and `project_rules` beside it. The tools give it the gate of the turn.

## Limits

- **A Code task, a command and an outside program that opens the folder** see every file in it as it is. The class is not written in the files, and the file tools and the Shell do not ask. The control says so.
- What another program did to the folder is known only by D1.
- A note that a chat writes as a file of its own has no class and does not follow that chat.
- A note that has the same line as a confidential section or decision is kept from a model elsewhere too.
- The glossary goes with the prompt as before.
