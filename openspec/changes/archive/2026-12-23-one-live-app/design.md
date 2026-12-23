## Context

A card created its frame as it was drawn, and the transcript is drawn again often. Moving or re-creating an iframe loads it again, and WebKitGTK has no way to move one and keep it.

## Decisions

**D1. One stage per chat.** Cards draw a still slot. The chat's column holds one frame, laid over the chosen slot and never moved in the page. Alternative: keep every card's element across redraws, rejected because the live reply and the saved one are different elements, and it would not limit the copies.

**D2. The newest runs.** A card further down, or a later version, takes over, also from one the person picked. The still state is one low row with the title, the version and a quiet button; only the chosen card has the app's height. A picture of a canvas game cannot be taken from outside its opaque frame. When heights change the chat stays at its end if it was there; otherwise the pressed card, or the first block in view, stays where it was. The stage listens to the rest of the window only while its chat is in it.

**D3. Start late, stop early only when nothing is lost.** The copy starts when its slot is first visible. A panel, dialog or own window showing the same app stops a copy the person never used; a used one is kept, hidden, so coming back finds the game. A hidden frame draws no animation frames.

A card drawn later cannot see that a window exists, so it asks the app side (`chat_app_window_open`) and starts nothing until the answer is there; the app side says when a window opens or goes (`chat://app-window`) and the cards ask again. Alternative: a list of open windows kept in the page, rejected because a crash or another main window leaves it wrong. A window that is closing no longer counts: the card starts after its saves (`app-storage`).

**D4. A version is what runs.** "Run this version" and the panel's history ask for `/<id>@<n>/`: the version is in the path because a multi-file app's relative links drop the query. Before, `?v=` only defeated the cache and the current version ran under an older version's name. Without a number the current version is served; a number with no version is 404. The bridge and the app's permissions keep to the artifact id.

## Losing state

Running another card stops the copy and what it held. So does a newer version arriving: before, the old copy went on behind the new one. Change `app-storage` keeps what an app saves.

A used copy that is visible beside the app's own window is still running: the person opened the second one.

## Layers

The interface (`canvas/live-app.ts`), and one command and one event about app windows (`app_windows.rs`). The frame's sandbox and policy do not change.
