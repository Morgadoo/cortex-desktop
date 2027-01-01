# Design: project-entries-follow-their-chat

## Decisions

**D1. An entry follows its chats, not the whole list.** A section, a decision or a task is confidential while a chat it came from is. The chats are looked at each time it is read, by the same question that memories and pages ask (`references::saved_from_stays`): also for what messages that are gone referred to, and for a chat in "Recently deleted". A chat that is there and cannot be read counts as confidential.

**D2. What is used again from memories and pages, and what did not fit.** The question of D1, the gate, the count that a model here is told, what a tool gave being kept with the chat that read it, and a file under `chat/canvases/confidential-*` that every Cortex syncs, copies each day and joins.

Their class field (`EntryClass`) did not fit. Memories and pages are in lists that are written over, and the confidential ones are in a file apart. These entries are inside the versions of an artifact. Writing a class there when a chat changes would add a version to the person's history, write into the folder they connected, fail while that folder is away, and be dropped by an earlier Cortex that saves the list. An earlier version put back would also bring the earlier class.

**D3. A chat that is deleted for good leaves its id.** Before chats go for good, by hand or after their days, the ids of those that are confidential then are added to `chat/canvases/confidential-chats.json`, sealed as the others. When that cannot be written, the chats are not deleted. An entry whose chat is in that list stays confidential, in any version of the notebook, log or list. The file has ids only. Two versions of it are always joined.

**D4. Where an entry came from is complete.** A task keeps the chats that changed it, beside the one that added it, and the chat of the decision it was made from. A section keeps its chats when the person edits it, and is still the person's then. When the person splits a section, moves a line of it to another one or gives it another heading, the section that gets the text takes its chats too, also when that was done in the connected folder. A heading that is new in the save in which another one went takes the chats of that one, whatever the text. A page of the notebook that a chat changes with the notes tools gets that chat.

**D5. What each reader gets.** A model elsewhere is told nothing of the confidential entries: they are as if they were not there, also for the id of a task and for the same text proposed again, which is then proposed a second time. In a chat that is not confidential, a model here is told how many decisions and sections there are and finds them with `search_project`; `list_todos` says how many tasks there are and gives them when asked with `confidential`. What it then gets marks the chat. In a chat that is confidential already they come as the others. What a model was given while it was open is asked about again before each request.

**D6. The notebook is updated from what is open.** No model gets a confidential section, its heading or a withdrawn decision for that, here or elsewhere: what it wrote from one would count as coming from an open chat. A new section with the heading of a confidential one is added with "(2)" after it, so that neither is written over.

**D7. Notes in a folder.** They are files with no class. Before a note is searched, read or changed for a model, it is compared with the confidential sections and decisions of every project: its place, and its lines. So it also holds for a page that was renamed or moved, the copies under `Caderno/History`, a folder that was detached, and the person's own notes folder when it holds the same files. A refused note is answered as one that is not there. For a model here it is given, and marks the chat. When a notebook or a log cannot be read, no note is given to a model elsewhere.

**D8. The control.** It is the one of other artifacts, shown to the same people, once there is something saved to mark. It sets the class of the whole notebook, log or list with the command that artifacts use, and says what follows: only a model here reads it; for the notebook and the decisions, that the project's chats then use a model here when there is one, and become confidential; for the tasks, that a chat which read the list changes no more tasks; with a connected folder, that what is in it stays there, where other programs can read it. The entries that are confidential because of their chat have the badge.

**Approval.** No tool is added and none asks less than before. Plan mode and a run that may change nothing refuse the same calls.

## Layers

`chat/grounding/kept_here.rs` (the chats that are gone, and whether chats stay) is used by `project_notebook`, `decision_log`, `project_tasks`, `project_search` and `notes` beside it, and by `chat/turn`. The gate stays in `chat/models`.

## Risks

- **An earlier Cortex on another device** does not know any of this: it gives a confidential entry to any model there. The mark on the whole notebook, log or list is respected there. It also drops the chats that changed a task when it saves the list.
- **Another program** can change or copy what is in the folder. A note is known by its place or by a line that it still has. One that was moved and has no such line is given as any other note.
- Notes that a chat writes as files have no class, and do not follow that chat.
- An open note or section that names a confidential one in its own words still names it. Of a link, a model elsewhere gets that there is one and not where it goes.
- The glossary of a connected folder goes with the prompt as before.
- When a project is deleted, its files stay in the folder, and nothing says any more which of them were confidential.
- A section that the person edited, and that Cortex then updated around, lost its chats before this version.
- A section follows the chats that the model named for it. When it names too few, the section does not follow the others. When it names none, it follows all that were read.
- Text that the person writes again in other words in another section does not take its chats along, nor does a moved line of only a few letters.
- A note that happens to have the same line as a confidential section or decision is kept from a model elsewhere too.
- An entry has no class of its own. When its chat is gone and it is to be open again, the person writes it again by hand.
- What came with the prompt does not mark the chat that got it, as with memories. An answer that used a decision while it was open stays in that chat.
- After a sync, an entry can be there before its chat is. Until the chat arrives, its class is not known and the entry counts as open.
- A task that was made from a decision before this version does not know its chat.
- A chat that was deleted for good before this version left no id.
