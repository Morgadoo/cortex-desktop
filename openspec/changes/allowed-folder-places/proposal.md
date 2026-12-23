## Why

R1.4 and R3. A person allows a folder by choosing it in the folder picker. What they allow is that folder: the app keeps its real place, shows it, and works in it and nowhere else.

## What Changes

- Allowing a folder keeps its real place, with the links on the way followed once. The file tools, commands, code tasks and the app's own work in the folder open, check and mount that place.
- The question before a folder's first use for Code chats and the list in Settings show the real place, and also what the person chose when that is another path.
- When a link or another folder is in the place of an allowed one, the folder is refused with a sentence that says what to do: choose the folder again.
- The first start after the update resolves the folders that are already allowed. A folder whose way there has only the system's own links stays on. Another one stays in the list, off, until the person confirms it; they are asked once, with the real place shown.
- Settings → Privacy & permissions lists the folders every chat can read and the folders for Code chats, each with its state: on, off, changed or not found.
- One allowed folder inside another keeps working, each with its own state.

## Capabilities

### Modified Capabilities

- `permissions/session-scope`: what an allowed folder is, when it is refused, and what Settings shows.
- `code/task-shell`: an isolated command starts only in the folder that was checked.

## Impact

`cortex-tools` (new `allowed_folder.rs`, `session_scope.rs`), `cortex-machines::task_shell` (new `checked.rs`), `settings` (new `folders.rs` and three commands), `chat/toolkit/code/folders.rs`, the file and shell connectors, the turn's scope and the page's folder questions and list. `cortex-tools` uses `rustix`, which the app already has. New texts of the interface in the five translations.

Out of scope: the folders of a synced library, a vault or a project's rules, which have their own checks; a Windows or macOS mark that tells two folders with one name apart. There, and on file systems without lasting numbers such as a USB stick's, a link in a folder's place is noticed and another folder is not.
