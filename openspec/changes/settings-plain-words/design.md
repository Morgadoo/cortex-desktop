## Context

The settings dialog draws the schema (`src-tauri/src/settings/schema.rs`) section by section. Change `settings-in-order` added the safety net: a list of the settings as they were on 23 December, each of which must stay, stay as easy to reach, and be found by its old words.

## Decisions

### D1. Updates is a basic section

People look for "which version do I have" in Settings. Two basic settings are enough: the version with "Check now", and the automatic check, still off by default. A section of its own is easier to find than a card at the foot of Profile. The count of basic settings grows from 23 to 26, with the month's spending.

The version comes from the page (`window.cortexVersion`), as in About. "Check now" answers in the dialogs that exist, which also explain Flatpak.

### D2. The month's spending says what it knows

It is the sum the sidebar shows. A model without a known price counts as zero, so a sum of zero reads "No known cost", not "$0.00". The row opens the breakdown by model and by agent.

### D3. Deleting every chat uses the bin

The page deletes each chat with the command the chat menu uses, one after the other, so a chat has one way to be deleted. The list includes archived chats and those in projects, and the question says so. A reply being written stops, as when its chat is deleted alone. The folders and worktrees of code tasks are not touched. If one chat fails, the others still go, and the message says how many stayed.

Undo restores exactly those chats. "Restore all" is there for whoever notices later; without it, 300 chats would be 300 clicks.

Rejected: a new command for all of them. It would need the same steps for each chat, and gives nothing the loop does not.

### D4. Permissions are together

Whether Cortex may run commands, use the screen or send a message without asking are permissions, so they belong beside "When Cortex asks first" and "Allowed in chats". What is left in "Tools and access" is how code tasks run, so the section is called "Code tasks". "Open links in Cortex's browser" goes to Chat, where the links are, and "Send every tool with each request" to Model, because it changes what each message costs.

Links into Settings name a setting, and the dialog finds its section, so they keep working.

### D5. The advanced line is made from the schema

It lists the names of the settings behind it, so it cannot go out of date. Settings for specialists are not named there; their group says what it is.

### D6. For specialists

A setting is for specialists when choosing well needs knowledge of how Cortex works inside, and the default suits everyone else. It is a mark on the setting in the schema, not a third level: "Show advanced options" stays one switch. The group is closed, at the end of its section. The search opens it.

Marked: the Decisor's model, sending every tool, the container image and the programs of code tasks, live panels under "Always allow", runs from outside the app and their approvals, and understanding unclear agent descriptions. "Skip reranker" is inside the card of document search, and folds there.

## Risks

- Someone used to "Tools and access" looks for Terminal there. The search finds it by the same words, and simple mode now names it in Privacy & permissions.
- Privacy & permissions grows by four advanced settings. Its approvals come first, then access, then data.
