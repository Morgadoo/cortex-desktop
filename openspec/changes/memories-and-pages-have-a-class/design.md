# Design: memories-and-pages-have-a-class

## Decisions

**D1. An entry has its own class and the chats it came from.** Its own class is the setting when it was made, or what the person chose since. Its chats are looked at when it is read, as a chat used as a source is: nothing is copied from them. It is confidential when its own class or any of these chats says so. The chats of the earlier texts of a memory count too, so that correcting a word does not open it.

**D2. Confidential entries are in files of their own,** `chat/canvases/confidential-memories.json` and `confidential-knowledge.json`, sealed as the lists are. An earlier Cortex does not know a class field: it would give the entry to any model and drop the field when it saves. It carries `chat/canvases` in its sync. `v0.6.0-beta.3` still reads that folder for canvases, and takes a file there for one only when it has the fields of a canvas; these two do not. This was run on the code of that version, with the two files in its data folder: no word of them was in a prompt, the list of canvases, a tool's answer or a search; they were the same after saving, clearing, a backup, and turning encryption on and off; and its sync carried them whole both ways between two devices with it. It cannot sync with a Cortex of today: it refuses a sync folder that this version made, because the marks of stored data changed on 17/12/2026. So the older Cortex that matters for sync is a later build. The same was run on the code of `836d71870`, the version before this change, and all of it held there, also with a sync folder that this version made. A new folder is no choice: an earlier Cortex takes an item that it does not know for a damaged one and stops its sync. An entry that is in both files counts as confidential.

On a device with an earlier Cortex the person no longer sees an entry that became confidential. It is not lost: it is in the file beside, which that Cortex keeps and syncs, and it is there again once Cortex is updated on that device.

**D3. Where an entry is kept is the class last known.** Cortex moves an entry when what its chats say changed: at each save, when a chat is deleted, and every 2 minutes beside the reminders, on a thread of its own, since it asks about every chat that something was saved from. That only moves entries: who may read one is asked each time it is read. With nothing to move, it writes no file. A deleted chat is read in "Recently deleted". When it is gone from there too, the place of the entry decides.

**What becomes of its messages.** A chat can be confidential only because a message refers to something that is. When such a message is deleted, rewritten or replaced by another version, the chat counts for what it says now, as `act-on-the-message-shown` decided. What was saved from the chat still follows what the message referred to: the chat keeps those ids apart, under `earlier` in what its tools read, with none of the words.

**The copy of each day** has the two confidential files too, as `confidential-memories.json` and `confidential-knowledge.json` beside the open ones, encrypted as they are and for the same 30 days.

**Two devices.** When both changed a confidential list before they synced, its two versions are joined, whoever changed it last: an entry that only the version set aside had would be open again on the devices that have it in the open list. Of an entry that is in both versions, the shared one stays in use and the other is set aside. The result goes to the other device with the next sync.

A change reads, edits and writes under one lock that another Cortex on the same folder respects. The confidential file is written first, with what becomes confidential and what stops being it; then the open file; then the confidential file without what left it. A stop or a full disk at any point leaves every entry in at least one file, and none only in the open one when it should be confidential.

**D4. One gate.** The prompt, `recall`, `knowledge_read`, `knowledge_search`, "Search everything" and "Improve" ask `artifact_gate::Gate`. What a tool gave keeps the chats it came from with the chat that read it, as for any source. What came with the prompt does not: a few facts go with every message, and one chat would close all the others.

**Content from outside.** An entry that a tool gave also brings the mark that `approvals-cover-what-runs` keeps: when a chat it came from had read content from outside, the chat that reads it counts as having read it too, once for each text. What comes with the prompt still brings none, as that change decided, since one fact would mark every chat. Saving, replacing and forgetting go through the same refusals in Plan and in a run that may not change anything, before the lock is taken and for both lists. A model elsewhere that saves the very text of a confidential fact is told "Saved.", as for any other fact: an id would show that it was there. The confidential one stays as it is.

**D5. Confidential entries do not come by themselves into an open chat.** They come with the prompt only in a chat that is confidential already. In another chat on a model here the prompt says how many there are, with none of their words or titles. Looking one up marks the chat, and the chat says so. A model elsewhere is told nothing of them.

**D6. What was there stays as it was.** An entry with no class and no known chat is Internal until the person changes it.

**D7. What cannot be read.** A class that cannot be read is Confidential. When a file of D2 cannot be read, none of its entries is given and nothing is written over it. No earlier version is put back then either: nothing would say what is confidential now.

## Layers

`chat/grounding/kept_here.rs` (the two places and the class now), used by `memory.rs` and `knowledge.rs` beside it. The gate stays in `chat/models`.

## Risks

- A device with an earlier Cortex has an entry that became confidential until it syncs again, and can give it to a model until then.
- The versions of the memory list and of the pages hold every entry, encrypted. Bringing one back with an earlier Cortex puts its entries in the open list there.
- When the person marks an entry after a chat looked it up, the later turns of that chat do not know: only the chats it came from are kept with it.
- Two versions of a confidential list are always joined (D3), so an entry that was deleted, or opened, on one device can come back, still confidential, when the other device changed that list at the same time.
- It can take up to five syncs, counted on both devices together, until both have the same. Until then a device can still treat an entry that was just marked as it was before, and a model elsewhere can get it there.
- Two versions of an ordinary list are settled as any file's are: one is in use and the other is set aside. When one device opens an entry while the other one changes the ordinary list, and that change is the later one, the entry is in neither list in use. It is in the version set aside: Settings → Profile names it under "Sync between devices", as "Memories" or "Pages", and its button "Open the folder" opens where it is. No model gets it that way. Ordinary lists are not always joined, because entries that the person deleted would come back.
- What a message referred to before this version, and that was deleted then, is not known. An earlier Cortex that saves the chat drops it too.
- An earlier Cortex can get an entry that has just become confidential for up to 2 minutes, when a sync comes before the entry is moved.
