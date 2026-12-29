## Why

R8.49, seventh round. It finishes the list made in round six by using Settings in Portuguese, in simple mode, as someone new to the app:

- **Things people look for are missing or hidden.** The version shows nowhere in Settings, updates need advanced options, this month's spending is one line at the foot of the sidebar, and chats can only be deleted one by one.
- **"Show advanced options for this section" does not say what is behind it.** Encryption, shared links and what is allowed in chats are there. Terminal, computer use and the approval settings are in a section that simple mode does not show at all.
- **"Commands → Set up" opens a page of 20 technical controls** to reach one switch.
- **Words nobody uses at home:** Engine, Embeddings, Reranking, Decisor, Material, Workbench, shell. "Changes in chats" is about when Cortex asks first.
- **Things said more than once:** three cards say which model a profile uses, "Add MCP server" is a button and a form, and the lists of backup and reviewer models show the same name three times.
- **Settings for specialists** stand between those that others may want.

## What Changes

- **Updates** is a basic section: the version, "Check now" and the automatic check. The channel, diagnostics and the reset stay advanced.
- **Spent this month** in Model, with the breakdown one click away.
- **Delete all chats…** in "Your data": it asks with the number of chats, moves them to Recently deleted for 30 days, and offers Undo. Recently deleted gains "Restore all".
- The advanced line of each section names what is behind it. Terminal, computer use, the tools always allowed and "always ask before sending" move to Privacy & permissions, beside the other permissions. What stays in "Tools and access" is about code tasks, and the section takes that name.
- "Commands → Set up" opens a small dialog with its switch and the folder it needs.
- Plain words for those above. The old ones still find each setting.
- One card for the model of each profile. One place to add an MCP server. Dated versions of a model say their date.
- "For specialists", a closed group at the end of a section, holds nine settings that need knowledge of how Cortex works.

Nothing is removed: the test that compares the settings with those of 23 December stays as it is.

Out of scope: erasing everything (change `erase-everything`).

## Capabilities

### New Capabilities
- `settings/your-data`: deleting every chat at once, and putting them back.

### Modified Capabilities
- `settings/levels`: the basic sections; what the advanced line says; the group for specialists.
- `settings/schema`: the sections the dialog lists.

## Impact

Settings and Connections in the interface, the settings schema and its tests, and five translations. No new command, no change to stored settings, and no new network call: "Check now" is the call that exists today, made when pressed.
