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

A tool approved during a reply can be used in that reply. Each call still checks the saved tool: written again in the same reply, it is a candidate until the person approves it as it is now. Private is asked at each call too.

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

Of two versions the later one by its date stays in place. The other one becomes a second chat when its messages differ; otherwise it goes to `chat/sync-kept`, which "Export all data" includes and nothing clears. The same version is kept once. Times decide only which of the two stays in place. The list of when artifacts were opened and the index of earlier versions change on every device, so their two versions are joined. A chat that only went on from the other version is one chat: the longer one stays, and nothing is set aside.

**Kept as several files.** An artifact is a manifest, the files beside it and blobs that its versions name; a skill is `SKILL.md` and its files. A deletion of a file that a manifest here still names is refused, and the file is sent again. Manifests are settled first, then each version's tree, then the rest. A blob is named by its hash and does not say whose it is. While a manifest or a tree cannot be read, what the other artifacts need is still sent again, every other deletion of a blob waits, and Settings names the artifact. A manifest that is only part of one, or a blob that became empty, is not sent: it would replace the whole one on another device. It is not repaired from there either. A skill deleted on one device and changed on another stays with all its files. Chats carry their attachments in their own file; libraries do not sync; the notebook of an agent and `agents.json` are read apart from each other.

**A device that joins.** Where a device never synced a list (projects, agents, knowledge pages, memories), the shared list stays and the records that only this device has are added by their id. Its own version of a record that is in both is set aside. The shared instructions stay in place.

**Which artifact has the earlier versions.** `items.json` says it for each agent, workflow, tool, page and memory list. All of it can be derived: the names are in the manifests, and the production mark is on a version in the manifest. Two versions of it are joined by name, on any device, and the shared entry stays. After each sync a device adds the names that its store has and the index lacks, so a short index from an earlier Cortex hides nothing for long.

**A copied data folder.** The id is kept with a mark of the data folder: its number and when it was made on Linux, when it was made elsewhere. With another mark the device gets a new id and keeps what it last synced. The mark is not sent.

**Other files in the sync folder.** Only names that Cortex gives to items are read. A copy that the sync service set aside is passed over and named in Settings: the version in it is still on the device that wrote it. An item of a kind that only a newer Cortex syncs is left alone and not named, since it is not one to delete.

**What the tools of a chat read.** A chat keeps the ids of what its tools gave the text of (`private-means-this-computer`), and is not sent elsewhere while one of them is confidential. An earlier Cortex drops those ids when it saves the chat, but the text stays in the messages. So whenever two versions meet, the one that stays and the one set aside both get the ids of either.

**A chat that is answering** is left for the next sync, because a turn saves the whole chat. This covers turns in the window's process and those of other processes that record a live run.

**The first sync after updating.** The hashes of the earlier state are kept without counts. A chat that only went on stays one chat.

### D5. Plain files in an encrypted profile

`encryption.json` gains `finished`. Turning encryption on writes it as false, encrypts, then writes true. While it is false plain files are read and the next start goes on encrypting them. Once it is true, a plain file where Cortex writes encrypted ones is refused, for reading and for replacing, until the person decides. Turning encryption off writes false first. A mark from an earlier Cortex has no `finished`, so its first start encrypts what is plain, as before, and says so.

A start says what it did: files it finished encrypting, files it could not encrypt and why, and files it refused, with "Encrypt and use". A settings file that is refused counts as one that cannot be read, which is the strict choice: Private on, the privacy filter on, new artifacts confidential. The rule is that of `private-means-this-computer`; its words also say to decide about the files that wait first, since saving over them is refused. Restoring an old plain backup is the ordinary cause of the last. After "Encrypt and use" Cortex starts again, because some files are read only at start. A migration that needs a refused file waits. A refused chat can be deleted, and stays plain in the trash; "Export all data" takes refused files along as they are.

An eval runs on a copy of the data folder, without the files that wait. Its privacy settings are those of the folder it was copied from, as its Private switch is, so a file that waits does not turn the filter off there.

An empty `.lock` file only keeps two writers apart. It is neither encrypted nor counted: encrypting puts another file in its place, and a writer that holds the old one would no longer keep the others out.

Files that programs keep under `chat/` (browser profiles, homes of agents, build folders, the trace database) stay plain (change `other-programs-files-stay-readable`). Empty files and leftovers of a save that was cut short are treated as before.

## Layers

`cortex-store::at_rest::unsealed` (store); `chat/storage/sync/versions.rs` (0); `toolkit/canvas`, `toolkit/script_tools`, `grounding/libraries` (1); commands (3).

## Limits

- A chat that an earlier Cortex saved and that meets no version with the ids of what its tools read counts only for what its messages refer to.
- A permission goes by the version that a frame was made for. Saved app data has no permission of its own, as before.
- Which signed state of a tool is the latest is known from a record of its own in the keychain, as before.
- On macOS, Windows and Linux before 5.6 links are looked for just before opening, so a change in between is not seen. Hard links are not told apart.
- A device that never synced cannot know that a copy is old: it has nothing of its own to lose.
- An earlier Cortex on another device does not say what its copies came after. Until it is updated too, what it deletes comes back, and a file that it changes, other than a chat that only went on, is kept in two versions. The same holds once, at the first sync after updating, for what changed on another device since the last sync.
- A copied data folder is not noticed where the file system does not say when a folder was made, or when the copy keeps that date and number, as a copy of the whole disk does.
- A message sent from another process in the moment between the check and the change of its chat is not seen. A process that records no live run is not seen either.
- A joined list has the order of the shared one. A record that was deleted everywhere comes back from a device that joins with it.
- While an artifact cannot be read whole, the contents of deleted artifacts stay, encrypted, in the store and in the shared folder. One whose manifest is damaged is not in the gallery, so Settings gives its title only when the manifest still says it, and its folder otherwise. What is deleted on the device that has the damaged artifact also stays, and is not removed later.
- Where a joining device has versions of something that the others have too, as the memory list, the shared ones are listed. Its own stay in its store and are not listed. When an earlier Cortex joins, its own are the ones listed. An index that is made again takes the oldest of two artifacts with the same name.
- A device that goes back to an earlier sync folder, or lost its state, counts as joining: the shared version of a record and the shared instructions stay, also when its own are newer. Its own are set aside.
- Joining does not look at the limits of 1000 memories and 300 pages. Above them the next new memory removes the assistant's least important ones, and no page can be added until some are removed.
- While sync reads or writes a chat, no turn starts or ends. With a slow network folder that can take as long as one file.
- A title saved right after a reply, or a chat from another agent whose turn is just starting, can meet a sync in that instant and replace what it brought.
- An earlier Cortex cannot read the new state of the sync. Going back to one, its sync stops and says so.
- Hooks in a refused `hooks.json` do not run until the file is accepted. The start says that files wait.
- Moving a chat to the trash goes by name after the check, on Linux too. `keycheck.json` and the folder of the sync itself may be links: the person chose them.
- The mark `finished` is not protected by itself; a start that encrypts files always says so. Live run logs, restore points and, with encryption off, the artifacts are not covered.
