## Context

App frames are sandboxed without `allow-same-origin`, so every storage API of the engine throws. The host already tells apps apart by the frame it made (`canvas/app-bridge.ts`), never by what a message says.

## Decisions

**D1. A stand-in, filled when the page is served.** The app protocol adds one script before the app's own, with the app's data in it, so reads are synchronous from the first line. It defines `localStorage` and `sessionStorage` on `window`. `sessionStorage` lives in the page only. Changes go to the host with `postMessage` as soon as the code that made them has run, so little is on its way at any moment; only a store over 1 million characters that keeps changing waits, at most 300 ms, and is sent when the page is hidden. Each save carries the copy's count, so saves written out of order do no harm. A copy that is about to load (panel, window, card) first waits for the saves of the app already on their way, so it does not start without the last change. Alternative: an async "load" message, rejected because code written for `localStorage` reads it immediately.

**D2. Identity is the frame.** In the main window the bridge takes the artifact id from the registered frame. MCP interfaces are refused and get no script. An app's own window becomes a local page of Cortex that frames the app and may call one command, which derives the app from the window's label.

**D3. One file per app, in the app's folder.** `app-data.json` beside `artifact.json`, written like it (sealed in the app's store). Deleting the artifact removes it and "Export all data" carries it with the folder; sync leaves it out, because what an app stored stays on this computer; no version refers to it. A temporary chat's app keeps it in memory until the chat is kept or Cortex quits.

**D4. Limits.** 5 million characters of keys and values per app, 100 MB over all apps. The stand-in throws `QuotaExceededError` at once; the host checks again.

**D8. An older version reads and does not write.** The data belongs to the app, not to a version: an older version run from a card or the history (`/<id>@<n>/`) sees it as it is now. It may expect an older format and would write it over the newer one, so its changes stay in the page, and the first one puts a line beside it: what you do here is not saved. To go on with an older version, restoring it makes it the current one, which saves. Alternative: let it write after keeping a copy of the data, rejected because it needs a way to see and bring back copies, which ordinary people would have to find after the loss. A new or restored version writes the data as it finds it.

**D5. Two copies: a copy that missed a save does not write.** The data carries a revision and the copy that made it. A write is accepted when its copy loaded that revision or made it; otherwise it is refused whole and the host shows "This app was saved somewhere else…" with Reload beside that copy. Nothing is overwritten by an older copy without the person knowing. A used card kept hidden behind the panel (change `one-live-app`) that was out of sight while another copy saved loads again, so it shows the newer save.

Alternative, a choice for the owner: the last write wins per key and copies are told with `storage` events, as browser tabs do. It needs no message to the person, but a game that saves its whole world under one key would silently lose the other copy's progress. D5 is the default.

**D6. Privacy.** The data leaves the computer only in an export the person makes. What an app may send to a model or a connection is still decided by the artifact's classification and approvals.

**D7. The app's own window.** It was a page served by the app protocol, with no scripts and no IPC. It becomes a local page of Cortex with the same frame, and a capability for `app-*` windows that allows saving for the app its label names, saying that everything is written (D9), and saving a file the app offers.

**D9. Closing the app's window waits for its saves.** A window destroyed at once takes with it whatever had not left its web process, so the last click could be lost. On the close button Cortex holds the close and hides the window; the page asks the stand-in for what it has not sent, and after the stand-in's answer (which arrives after those saves) waits for the writes and says so, and the window is destroyed. The wait ends after 2 seconds whatever the page or the app does: the app gets no command and no way to stay. Opening the app again meanwhile keeps the same window; a copy loaded elsewhere waits for the closing window first; quitting Cortex, and a restart for an update, close the app windows the same way before ending. The app cannot close its window itself (its sandbox does not let it close or navigate the page around it), but it can take the web process down, by using up its memory for one; the window is then destroyed, since it would stay blank. Closing a card or the panel needs none of this: the main window outlives the frame. Alternative: the app asks to be closed or saves on `pagehide`, rejected because a destroyed window runs neither.

## Layers

`cortex-store::artifacts::app_data` (the file and the write rule); `chat/toolkit/canvas/storage.rs` (memory for temporary chats, the served script, limits); commands; the bridge and views in the interface.

## Risks

- A change to a large store made in the last 300 ms before Cortex removes its frame can be lost.
- What the app has not sent, or what is not written, 2 seconds after its window is closed can be lost: a page that hangs, crashed or never loaded, an app that keeps its thread busy, a disk that slow. A copy opened after that may show the older data, and if the late write lands then, its first save is refused with the line that says so.
- An end of Cortex that asks nothing (the process killed, the computer's session ending) does not wait.
- An app's data can hold what the person typed. It is sealed at rest, shown by size and cleared from the menu.
