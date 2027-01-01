# Design: memories-and-pages-have-a-class

## Decisions

**D1. An entry has its own class and the chats it came from.** Its own class is the setting when it was made, or what the person chose since. Its chats are looked at when it is read, as a chat used as a source is: nothing is copied from them. It is confidential when its own class or any of these chats says so. The chats of the earlier texts of a memory count too, so that correcting a word does not open it.

**D2. Confidential entries are in files of their own,** `chat/canvases/confidential-memories.json` and `confidential-knowledge.json`, sealed as the lists are. An earlier Cortex does not know a class field: it would give the entry to any model and drop the field when it saves. It carries `chat/canvases` in its sync and reads nothing there. A new folder is no choice: an earlier Cortex takes an item that it does not know for a damaged one and stops its sync. An entry that is in both files counts as confidential.

**D3. Where an entry is kept is the class last known.** Cortex moves an entry when what its chats say changed: at each save, when a chat is deleted, and every half minute beside the reminders. A deleted chat is read in "Recently deleted". When it is gone from there too, the place of the entry decides.

**D4. One gate.** The prompt, `recall`, `knowledge_read`, `knowledge_search`, "Search everything" and "Improve" ask `artifact_gate::Gate`. What a tool gave keeps the chats it came from with the chat that read it, as for any source. What came with the prompt does not: a few facts go with every message, and one chat would close all the others.

**D5. Confidential entries do not come by themselves into an open chat.** They come with the prompt only in a chat that is confidential already. In another chat on a model here the prompt says how many there are, with none of their words or titles. Looking one up marks the chat, and the chat says so. A model elsewhere is told nothing of them.

**D6. What was there stays as it was.** An entry with no class and no known chat is Internal until the person changes it.

**D7. What cannot be read.** A class that cannot be read is Confidential. When a file of D2 cannot be read, none of its entries is given and nothing is written over it.

## Layers

`chat/grounding/kept_here.rs` (the two places and the class now), used by `memory.rs` and `knowledge.rs` beside it. The gate stays in `chat/models`.

## Risks

- A device with an earlier Cortex has an entry that became confidential until it syncs again, and can give it to a model until then.
- The versions of the memory list and of the pages hold every entry, encrypted. Bringing one back with an earlier Cortex puts its entries in the open list there.
- When the person marks an entry after a chat looked it up, the later turns of that chat do not know: only the chats it came from are kept with it.
- Two devices that change the confidential entries before they sync are settled as two versions of any file are.
