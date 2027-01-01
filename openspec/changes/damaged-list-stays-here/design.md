## Decisions

**D1. What counts as damaged.**

| File | Damaged when |
|---|---|
| Memories, pages, the two confidential lists, projects, agents, instructions, chats, `items.json`, `opened.json`, what is in `chat/canvases` | it is not a whole JSON list or object; an empty file is not |
| An artifact's manifest | the same |
| A stored file of an artifact | it is empty, or its content does not match its name |
| `SKILL.md` | it is empty or is not text |
| An agent's notebook | it is not text. Empty is not damage: the agent can empty it |
| The other files of a skill, and what is beside a manifest | never: nothing says what they should hold |

A list with no entries is whole, so deleting all of them still goes to the other devices. The fields are not checked: a newer Cortex may write others, and its file must not be taken for a damaged one.

**D2. The good copy is taken without asking.** It is the smaller way and nothing is lost: the damaged file goes to `chat/sync-kept` first, and if that fails nothing is replaced. Settings names it and says that changes made since the last sync may be missing. A question would leave the list empty in the window until it is answered.

**D3. A deletion is no good copy.** When the sync folder says that the file was deleted, or has none, the damaged one stays and is named at each sync.

**D4. What arrives damaged.** With a good file here, that one is sent as a new version, so the device that sent the damaged one gets it. With none here, the item is left and named as an error, and the rest syncs.

**D5. Artifacts are not mended.** A damaged manifest or stored file stays and is named, as before: what it needs can be in other files. A stored file is opened only when it is new here or changed since the last sync, because opening all of them takes long.

**D6. A confidential list stays confidential.** The good copy and the one that was set aside are encrypted as the rest. An entry that was marked here after the last sync is then in no list. It comes back from the versions, and takes the class that it had last, looked up in all versions: the one chosen may be from before the mark.

## Layers

`storage/sync/whole.rs` (what is damaged), `reconcile.rs` (what is done), `grounding/kept_here.rs` (the class of what comes back).

## Limits

- A text that was cut short is still a text: notebooks, `SKILL.md` and other files of a skill are sent like that. A cut that leaves a whole JSON is not seen either.
- A whole JSON list or object with other content than it should have is not damage here.
- A file that is encrypted and does not open is not replaced: it may be whole and need another key. It is an error, as before.
- An earlier Cortex still sends its damaged file, and another earlier one still takes it.
- While a damaged confidential list waits for the sync, its entries are in no list, as before.
