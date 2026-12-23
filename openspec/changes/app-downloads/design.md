## Context

The app frame is sandboxed without `allow-downloads` and without an origin. The host already takes messages only from the frame it made.

## Decisions

**D1. The bridge, not `allow-downloads`.** The flag would let the engine decide what happens with a file, including one the app starts by itself; Cortex could not require a click or clean the name. A script before the app's own catches links with `download` (clicked by the person, by `click()` or by a click event, in the page or not) whose address is a `blob:` the app made or a `data:` address, and posts the name and bytes to the host.

**D2. The click is the engine's word.** A real click in a frame activates its ancestors too (`navigator.userActivation`), which a script cannot forge. A click in Cortex itself activates the host as well, so it also requires the focus to be in the frame that asks. WebKit leaves the focus on a Cortex button or text field when a button in a frame is pressed, and no script inside the frame can move it. The script therefore says when the pointer is over the app, and the host lets go of its focus (not from a text field someone is typing in), giving it back if the pointer leaves without a press. In WebKitGTK 2.52 (Ubuntu 24.04, so CI; 2.50 of Ubuntu 22.04 and 2.54 do not need it) `blur()` alone can leave `activeElement` on the control; the host then focuses its own window and lets go again, only when that window already has the focus, so nothing is raised and nothing moves into the app. An app can send that by itself and gains nothing: only a press moves the focus into the frame. The host opens a dialog only then, and after a dialog closes waits for that activation to end, so each dialog needs a new click. One dialog at a time, also checked by the host's command.

**D3. The name.** The last path part, without control or text-direction characters, leading dots or characters file systems refuse, at most 150 characters; `download` when nothing is left. A name that runs on a double click (`.desktop`, `.sh`, `.exe` and the like) gets `.txt` added, which the person sees in the dialog and may remove. Alternative: a second warning dialog, rejected as one more question that ordinary people click through.

**D4. Size.** 25 MB per file; above it the person is told (in the app's own window nothing happens, as it has no messages).

## Risks

- A download made some seconds after a click (after slow work) finds the activation gone and does nothing.
- Links to other addresses and `window.open` still do nothing.
