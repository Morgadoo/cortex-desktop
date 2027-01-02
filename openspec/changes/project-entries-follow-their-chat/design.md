# Design: project-entries-follow-their-chat

## Decisions

**D1. An entry follows its chats, not the whole list.** A section, a decision or a task is confidential while a chat it came from is. The chats are looked at each time it is read, by the same question that memories and pages ask (`references::saved_from_stays`): also for what messages that are gone referred to, and for a chat in "Recently deleted". A chat that is there and cannot be read counts as confidential.

A chat that is open again opens its entries again. It can be, when it was confidential only for something it refers to, and the person opened that. The list of D3 does not change this while the chat exists, also when it came back from "Recently deleted" or from a copy of another day.

**D2. What is used again from memories and pages, and what did not fit.** The question of D1, the gate, the count that a model here is told, what a tool gave being kept with the chat that read it, and a file under `chat/canvases/confidential-*` that every Cortex syncs, copies each day and joins.

Their class field (`EntryClass`) did not fit. Memories and pages are in lists that are written over, and the confidential ones are in a file apart. These entries are inside the versions of an artifact. Writing a class there when a chat changes would add a version to the person's history, write into the folder they connected, fail while that folder is away, and be dropped by an earlier Cortex that saves the list. An earlier version put back would also bring the earlier class.

**D3. A confidential chat that is deleted leaves its id** in `chat/canvases/confidential-chats.json`, sealed as the others, with ids only. An entry whose chat is in that list, and is not there any more, stays confidential in any version of the notebook, log or list. Two versions of the file are always joined, and a damaged one is treated as the other lists are.

The id is written when the person deletes the chat, and for all that is in "Recently deleted" before anything goes for good:

| How a chat goes | What keeps its id |
|---|---|
| "Recently deleted", for good, one or all | written first; when that fails, nothing is deleted |
| The daily clean-up after 30 days | the same; it waits for the next start |
| A temporary chat, which is deleted outright | written first; when that fails, the chat stays |
| Temporary chats that were left, at the start | the same |
| A deletion that arrives by sync | the chat goes to "Recently deleted" on this device too, so this device adds the id itself, before that copy goes for good, when it is confidential. The list sorts before the chats and is settled first, so it also counts for a device whose copy was older and open |
| A chat deleted while it answers | its id as any other; what it still writes names the chat, and did not before |
| A project, an agent or a routine that is deleted | none deletes its chats |
| A trial copy of the data | it has no chats, no notebooks, no logs and no lists |
| A worker of a chat, a test run, a run from the command line | a worker counts as its chat; the others have no project |

**An id that is in the list and should not be.** While the chat is there the list is not asked, so for a chat that was put back from a copy as open it changes nothing. When that chat is deleted again, its entries are confidential again, although it was open at the end: the list keeps an id for good, since two devices join it. It errs to the closed side, and putting the chat back opens them.

**D4. Where an entry came from is complete.** A task keeps the chats that changed it, beside the one that added it, and the chat of the decision it was made from. A section keeps its chats when the person edits it, and is still the person's then. When the person splits a section, copies or moves a line of it to another one or gives it another heading, the section that gets the text takes its chats too, also when that was done in the connected folder. A heading that is new in the save in which another one went takes the chats of that one, whatever the text.

**Which line carries a chat along.** Only one that is new in the section that has it now: what two sections said already spreads nothing. It has 16 letters or more, so a heading word or "Nothing yet" does not. A shorter text counts only when it was all that its section said and left that section. It errs both ways, and both are accepted: an ordinary sentence of 16 letters or more that the person types in a second section, and that a confidential section has too, closes the second one; and a short line, or a text in other words, leaves its chats behind.

**D5. What each reader gets.** A model elsewhere is told nothing of the confidential entries: they are as if they were not there. That holds for the id of a task, which gets the answer of an id that never was and makes no version of the list; for the same text proposed again, which is then proposed a second time; for how many proposals wait; and for the limit on proposals, which counts only what that model may know of, so that more can wait in all. In a chat that is not confidential, a model here is told how many decisions and sections there are and finds them with `search_project`; `list_todos` says how many tasks there are and gives them when asked with `confidential`. What it then gets marks the chat. In a chat that is confidential already they come as the others. The summary that another chat wrote before it became confidential is left out of an open chat on a model here too: it would mark that chat with the first message. What a model was given while it was open is asked about again before each request.

**D6. The notebook is updated from what is open.** No model gets a confidential section, its heading or a withdrawn decision for that, here or elsewhere: what it wrote from one would count as coming from an open chat. A new section with the heading of a confidential one is added with "(2)" after it, so that neither is written over.

**What can still hint at one.** That "(2)" stays in the notebook that a model elsewhere gets later, and says that another section has or had the heading. This is accepted: the other choices are to write over the confidential section, or to leave out what the open chats say. It gives the heading, which that model wrote itself, and no word of the text. Ids say nothing: those of decisions and tasks are drawn by chance, not counted.

**D7. What is kept between two readings.** A turn asks about every chat that an entry came from. What a file says (the class of an artifact or a library, what a deleted chat refers to, the list of D3) is kept in memory until that file changes, checked by its size, time and place as the rest of a turn's state is, so that a later turn reads no file. Only ids and classes are kept, none of the words.

**Approval.** No tool is added and none asks less than before. Plan mode and a run that may change nothing refuse the same calls.

## Layers

`chat/grounding/kept_here.rs` (the chats that are gone, and whether chats stay) is used by `project_notebook`, `decision_log`, `project_tasks` and `project_search` beside it, and by `chat/turn`, `chat/automation` and `chat/commands`. The gate stays in `chat/models`.

## Risks

- **Until the next change, a project's connected folder is a way around this.** The notes tools, the search of notes and `rules_check` read it without asking, and a page that a chat changes with the notes tools does not get that chat. No release goes out before that is closed.
- **An earlier Cortex on another device** does not know any of this: it gives a confidential entry to any model there. Marking the whole notebook, log or list is respected there. It also drops the chats that changed a task, and where a section that the person edited came from, when it saves them.
- A section follows the chats that the model named for it. When it names too few, the section does not follow the others. When it names none, it follows all that were read.
- An entry has no class of its own. When its chat is gone and it is to be open again, the person writes it again by hand.
- An open section or message that names a confidential one in its own words still names it.
- What came with the prompt does not mark the chat that got it, as with memories. An answer that used a decision while it was open stays in that chat.
- After a sync, an entry can be there before its chat is. Until the chat arrives, its class is not known and the entry counts as open.
- A task that was made from a decision before this version does not know its chat. A section that the person edited, and that Cortex then updated around, lost its chats before this version.
- A chat that was deleted for good before this version left no id.
- When the list of D3 is damaged, every chat that is gone counts as confidential until a good copy from another device takes its place. An id that only the damaged file had, of a chat that was deleted for good since the last sync, is then lost, and what came from that chat counts as open. The damaged file is set aside, and the copy of the day may have the id.
