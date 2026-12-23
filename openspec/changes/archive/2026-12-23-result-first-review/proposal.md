## Why

R8.49 (continuous interface rounds, from the owner's request of 22 December recorded in `docs/visao-do-dono.md`). A person who asks for a change to an app sees the panel open on a code diff: added and removed lines of HTML instead of the app they asked for. In the Minecraft trial (`findings-minecraft.md`) and in the first tour of round 1 this was the first thing shown after every change, with no way to the app itself but Accept or Undo. A person cannot decide whether to keep a change they cannot see.

## What Changes

- The review of a change to an app, a presentation, a sheet or a diagram opens on the result, with the same Accept and Undo.
- "Show changes" in the review strip shows the added and removed lines and goes back to the result.
- Documents and code still open on their changed lines, which are what the person reads; the same button shows the whole result.
- The button under an app in a message says "Open app" instead of "Expand".

## Out of scope

- How versions are stored, restored or listed.
- Showing an app's older versions as they ran: the app protocol serves the current version only.
- A comparison of the two results side by side.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `artifacts/panel`: what a review shows first, by type, and the way between the result and its changes.

## Impact

`webview/pages/app/canvas/artifact-panel.ts`, `artifact-model.ts` and `canvas.ts`, on Linux, macOS and Windows alike. One new string in five languages. No IPC, storage or permission change.
