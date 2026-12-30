## Why

Phases R10 (Hub de equipa) and R11 (Servidor do Hub). The owner's vision of 17 December has an optional online part: projects shared with other people, "sincronizados quase em tempo real" (`docs/reports/DECISOES.md`, row "Pessoal primeiro, servidor depois"). On 30 December he chose Appwrite Cloud for it and created an empty project in Frankfurt. That settles the stack question the analysis of 17 December left open. Report 10 §4.9, §4.11 and §5.1 and report 09 §6.4 say how sharing, offline work, conflicts and permissions must behave.

Today a project lives on one computer. The folder sync (`src-tauri/src/chat/storage/sync.rs`) is for one person's own devices: whoever has the passphrase has everything, and the newer edit wins.

## What Changes

A first slice, optional and off until someone sets it up:

- **Connect.** In Ligações, with advanced options on, a person enters the address and project ID of an Appwrite, hosted or their own, and signs in with a code sent by email. The app ships with neither.
- **Share one project with one other person.** The person ticks the notes and sees everything that will go before it is sent. The other person needs the invitation email and a code, sent another way, that holds the key.
- **See each other's changes** to those notes and tasks within seconds, through Appwrite Realtime.
- **Work offline** and catch up later. Changes to different parts are joined. When both changed the same lines of a note, both versions are kept and the person chooses.
- **Leave, or stop sharing**, which erases the cloud copy. Each person keeps their files.

Contents are encrypted on the computer before they are sent, so the administrators of the Appwrite project cannot read the notes, the tasks or the project's name. They do see accounts, email addresses, who shares with whom, when, and roughly how much.

Out of scope: more than two people, roles beyond owner and member, live cursors or typing in the same note at once, sharing chats, decisions, files, attachments, the notebook or agents, searching or running agents in the cloud, the Hub (sources, recipes, topics), a server of our own, and any paid plan.

On 30 December the owner also asked for a cloud version of Cortex: web and mobile, in sync with the desktop, with sign-in. That is a change of its own after this one. It reuses the sign-in, the sealing, the clocks and the queue made here, and adds what this slice does not have: one person's chats and projects on several devices, passing the key to a new device, recovering it, and a web client.

This is a module beside the personal app. The order in `docs/versao-pessoal-1.md` stays, and nothing here blocks v1.

## Capabilities

### New Capabilities
- `cloud/connection`: choosing an Appwrite, signing in and out.
- `cloud/shared-projects`: sharing, syncing, conflicts, leaving and deleting.

### Modified Capabilities
- `privacy/network-egress`: Privado and the connection to a shared project.

## Impact

- A new crate `src-tauri/crates/cortex-cloud` (no window, no network), `src-tauri/src/chat/integrations/cloud/`, one commands file, a row in Ligações, a panel in the project page, and new strings in five languages.
- One new `Purpose` in the egress gate, one new kind in the activity log, and one new data format, `cloud`, at version 1. No migration.
- One new destination in `docs/network.md`: the Appwrite the person entered.
- No new entry in the Content-Security-Policy, no Appwrite SDK and no API key.
- Linux is verified, by the owner's decision of 22 December. Nothing added is specific to it.
- `docs/reports/DECISOES.md` and rows of `docs/plano-de-implementacao.md` (design, D11).
