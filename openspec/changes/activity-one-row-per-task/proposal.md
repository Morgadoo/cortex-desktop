## Why

R8.49, continuous improvement of the interface. After Cortex restarts, Activity showed one code task twice: once in "Needs you", and once in "Ended" as "Completed", for an earlier reply of the same task. Someone who reads the list from the top sees two contradictory answers to "is it done?".

Both lines are true. The registry of runs keeps, for a day, each reply the app gave, and after a restart the window knows them only from there. A test holds that these earlier attempts are never dropped, because an attempt that stopped at a limit is a fact the person may look for. What is wrong is that an attempt has the same place in the list as the task it belongs to. The same happens to a chat with an agent, and to a plain chat with several replies: one line each.

## What Changes

- A code task, or a chat, has one row in Activity. Its earlier replies, known from the registry, are folded inside that row, under "2 earlier replies".
- Opening the fold shows each one with how it ended and when. Pressing one opens the chat it was given in.
- After a restart, "Open" on an ended chat opens the chat. It opened a read-only page that said "This run kept no record of its steps", because the row did not say which chat it was from.
- When nothing else in Activity stands for the task or chat, its newest reply is the row and the others are inside it.
- A reply belongs to a task by the conversation it ran in, never by its title. Runs started in a terminal, by a routine or by another tool keep their own rows.

Out of scope: how long the registry keeps a run, and what counts as "Needs you".

## Capabilities

### Modified Capabilities
- `agents/needs-you-list`: earlier replies of the same task or chat are inside its row.

## Impact

`webview/pages/app/pages` (the Activity page, its board and cards), one string in five translations. No stored data changes and no command is added. No difference between Linux, macOS and Windows.
