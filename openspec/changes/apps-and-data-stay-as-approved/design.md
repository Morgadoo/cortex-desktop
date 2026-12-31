## Decisions

### D1. A permission starts at the version that was running

The page sends the version its frame shows with every request, question and grant. `grantedForVersion` now means "from this version on": a permission covers that version and the later ones for as long as the app still asks for the same thing. `request_capabilities` already drops what is no longer asked for.

- An older version opened from the history is not covered by a later permission, so it asks.
- A new version that asks for the same does not ask again. Before, every new version asked for everything again.
- A version saved while the question is on screen changes nothing: the permission is recorded for the version that asked.

What an app asks for is the model, or one connection. Its code is not part of it, so a changed app keeps its permission. This is the rule the owner asked for: a question at every small change is answered without reading. The classification, the card for each call that changes something and the hourly limits still apply.

One version is kept for all permissions of an app, so no format changes. Allowing something for a later version moves the start of the others there; for an earlier one, only the new permission stays. Neither ever covers more than was allowed; both can cost one more question after an older version ran.

### D2. A tool that cannot be checked waits for approval

Without the key, no saved tool counts as signed. What the app saves in that session is remembered in memory, so a tool approved without a keychain works until Cortex closes, and is signed if the key arrives. Files are left as they are: with the key back, the tools are approved again by themselves.

When the keychain answers without a key, a new one is made as before. Tools signed with the lost key then wait for approval; they are not asked to be written again. "Your tools" says why and what to do, and shows the script and the access before approving. Approving keeps the dates on which access ends.

### D3. Links

A library opens its folder once and reaches every file from there (`support/folder.rs`), without following links. A link that leads inside needs no following: its target is found at its own place. One that leads outside is left out and named in the result of the sync. The folder itself may be reached by a link: a link that a program can change is resolved when the person chooses the folder; if one is in its place later, the documents stay and the person is asked to choose again.

Sync holds the shared folder and the data folder the same way to read, write and delete.

### D4. Which copy came after which

Each device has a random id and counts its changes to each file. An item carries the counts it is based on; the state of each device keeps the last counts it saw, also for deleted files.

| The copy in the folder | What happens |
|---|---|
| Came after ours, and ours did not change | It is taken, also a deletion |
| Came before ours | It is ignored, and ours is sent again |
| Neither, or it has no counts, or it counts more of our changes than we made | Both are kept |
| Deleted there and changed here, or the other way round | The file stays |

Of two versions the later one by its date stays in place. The other one becomes a second chat when its messages differ; otherwise it goes to `chat/sync-kept`, which "Export all data" includes and nothing clears. The same version is kept once. Times decide only which of the two stays in place. The list of when artifacts were opened changes on every device, so its two versions are joined.

### D5. Plain files in an encrypted profile

`encryption.json` gains `finished`. Turning encryption on writes it as false, encrypts, then writes true. While it is false plain files are read and the next start goes on encrypting them. Once it is true, a plain file where Cortex writes encrypted ones is refused, for reading and for replacing, until the person decides. Turning encryption off writes false first. A mark from an earlier Cortex has no `finished`, so its first start encrypts what is plain, as before, and says so.

A start says what it did: files it finished encrypting, files it could not encrypt and why, and files it refused, with "Encrypt and use them". Restoring an old plain backup is the ordinary cause of the last. After "Encrypt and use them" Cortex starts again, because some files are read only at start. A migration that needs a refused file waits. A refused chat can be deleted, and stays plain in the trash; "Export all data" takes refused files along as they are.

Files that programs keep under `chat/` (browser profiles, homes of agents, build folders, the trace database), empty files and leftovers of a save that was cut short are treated as before.

## Layers

`cortex-store::at_rest::unsealed` (store); `chat/storage/sync/versions.rs` (0); `toolkit/canvas`, `toolkit/script_tools`, `grounding/libraries` (1); commands (3).

## Limits

- An app frame that loads another version of itself still speaks as the version it was made for. Saved app data is not covered: an older version is kept from saving by the script in the page, as before.
- A tool's older signed state is accepted when the key is there but the record of latest signatures is not, as before.
- On macOS, Windows and Linux before 5.6 links are looked for just before opening, so a change in between is not seen. Hard links are not told apart.
- A device that never synced cannot know that a copy is old: it has nothing of its own to lose.
- Someone who can write in the data folder can set `finished` back. Plain files are then encrypted at the next start, which says so. Live run logs, restore points and, with encryption off, the artifacts are not covered.
