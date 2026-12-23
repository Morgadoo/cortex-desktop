## Why

R8.49, continuous improvement of the interface. Pictures of the app in Portuguese showed places where a person has to choose between several things at once, or read an English name, to do the one thing that is next:

- A card on the repository board stacks four buttons in three rows: Start, the chat, Changes and Archive.
- A connection that is not ready says so three times: an orange badge, a green button and a switch that only presses the button. Its line says "2 tools".
- The `/` menu starts with English names (`/temporary`, `/voice`) and explains them underneath. On the start page it opens over the message box, so what is typed is hidden.
- Setting up a second server asks "Replace my current OpenAI server and key", which reads as a warning and names a service the person may not use.
- An app changed five times leaves five cards in the chat. Each old one keeps its title bar, four buttons and "Open app", over a row that says the version again.

## What Changes

- A code task shows one button, the next step for its state, and "…" with the rest. The board, the sidebar's page and the project page use the same function.
- A connection's row shows one control: its button when something is missing, its switch when it works. Its line says what it is for.
- The `/` menu says first what each entry does, in the interface's language, with the name under it, and finds an entry by either. A command that cannot do anything now is not listed.
- A menu that does not fit on its side opens on the other, and the menus of the message box never cover it.
- The setup of a second server says what happens: this one is used from now on, and which one it takes the place of.
- An earlier version of an app takes one row in the chat, with its version and "Run this version".

## Capabilities

### New Capabilities
- `chat/slash-menu`: what the `/` menu of the message box lists, how an entry is found and where the menu opens.

### Modified Capabilities
- `code/tasks`: the buttons of a task.
- `connections/center`: what a connection's row shows.
- `onboarding/welcome`: the question before a saved server is replaced.
- `artifacts/app-sandbox`: how the chat shows an app's earlier versions.

## Impact

`webview/pages/app` (code tasks, repository board, connections, message box, setup, menus, app cards) and five translations. Nothing is removed: every action is in the same place or one press away. No command, permission or stored value changes. No difference between Linux, macOS and Windows.
