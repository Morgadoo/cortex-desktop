## Why

Apps made in Cortex cannot give the person a file. Their frame has no `allow-downloads`, so "Export CSV", written the way models write it (a link with `download` and a `blob:` address, clicked by script), does nothing: no window and no message.

## What Changes

- That code works unchanged: the app's file reaches Cortex, which opens the system's save dialog with the suggested name.
- Nothing is written until the person confirms. A dialog opens only after a real click in the app, one at a time, for files up to 25 MB.
- The suggested name is cleaned; a name that would run as a program gets `.txt` added.
- The tool description for apps says that a download link works.

## Impact

- `chat/toolkit/canvas/` (the script in app pages), the app bridge, the app window's page, two commands.
- MCP interfaces get none of this. The frame's sandbox does not change.
