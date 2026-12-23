## Why

R13.39 (phase R13; `docs/visao-do-dono.md`, "O mesmo modelo, um resultado cada vez melhor"). The same model and the same sentence must give a better result each round, because the engine asks more of the model. A first trial by hand, and the code, show four gaps in an ordinary chat:

- **It stops early.** `judge_reply` accepts any reply without a tool call as the answer when the chat has no folder. A reply that itself lists missing parts ends the work.
- **It cannot see its result.** `browser_view` opens only web addresses, so the assistant cannot open the page or app it just made, read its errors or use it.
- **The request can change unnoticed.** Nothing holds the result against what was asked, and nothing asks the assistant to say when it departs from it.
- **A cut reply ends the work.** One reply spent its whole output limit and came back empty; the turn ended there.
- **The result does not arrive.** In the baseline only two of nine results opened in Cortex. The others were code to copy, a file in a folder the person does not see, or nothing.

## What Changes

Each item is a separate step, measured before the next one starts. An item stays only if it passes the rule in the design; one that does not is removed and recorded there.

- A page the assistant leaves in its reply or in the chat's work folder becomes an app in the chat, and the request says which tool makes one.
- A reply cut at the output limit is finished, in smaller parts.
- The assistant can read back any part of a canvas.
- A short list of what "done" means, for requests to make something, visible to the person. Plain questions never get one.
- The turn goes on when its own answer lists parts it could still make, or the list is not met.
- The assistant opens what it made in the frame Cortex shows it in, sees a picture and the errors, and uses it.
- A review with a clean context names the most important gaps against the request.
- The effort that measures best for each kind of call, and progress shown while a long file is written.
- One setting for how far to insist, with a default that suits a person who never opens it.

## Capabilities

### New Capabilities

- `chat/one-prompt-loop`: how a chat turn that makes something decides it is finished.

## Impact

- App: `chat/turn/engine/` (`finish.rs`, `steps.rs`, `request.rs`, `prompt.rs`) and `chat/toolkit/`. Kernel: `finish.rs`.
- Interface: the list and the progress line, with five translations. No new dependency and no new network destination.

Linux is the target (owner decision of 22 December); the other systems keep compiling.

## Out of scope

- Mouse capture in app frames, retry notices, queued messages, approval scope and sandbox mounts, which have their own changes.
- Any instruction about a game, a genre or a subject used in the measurements.
- Parallel attempts (R13.21).
