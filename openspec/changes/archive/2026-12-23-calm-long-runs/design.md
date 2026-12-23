## Context

`toolPending` tells the page which tool the model is writing a call to. The call's text arrives in fragments that only the engine sees, so a call that takes minutes to write looks frozen. When the call is whole, `coderun.ts` draws the run card with its code open.

`update_plan` sends the whole list each time. Nothing says whether the model still follows it.

## Decisions

### D1. The engine counts lines and sends only the number

`read_stream` counts the line breaks in the argument text of the call being written and sends `toolPending` again with `lines`, at most four times a second and only when the count grew. The page shows the count from five lines on. A provider that sends its calls whole gives no count, and the line stays as it is today.

Alternative considered: streaming the code to the page so that the line opens on what is written so far. Rejected for now: it moves up to a hundred kilobytes in thousands of events for text that few people read at that moment, and personal data in it would have to be restored piece by piece.

### D2. One line for a run, open while it runs only with advanced options

The card's header and the row with the number of lines become one row, the summary of the code. "Show advanced options" decides whether the code starts open while it runs, as today. The output, the pictures and the files stay visible, because they are what the person asked for.

### D3. The plan claims only what the model reported

A step the model ticked is done, so ticks are always shown. "In progress" goes wrong as soon as the model moves on without saying so, and nothing in the app can tell. The current step is therefore marked only when both hold:

- the model has ticked at least one step, which shows that it keeps the plan;
- no more than four calls finished since the last update.

Until the first tick the line reads "Plan · 6 steps", not "0 of 6 done".

Alternative considered: working out the current step from the tools used. Rejected: it would be a guess shown as a fact.

### D4. One list

The chat shows the list under the latest plan of the reply, and earlier updates are one line each. The panel above the chat is one line that opens the same list, for when the chat has scrolled on. It starts closed, and the choice lasts for the session. While it is there, the pinned question above the chat is not shown for the reply that is running, so only one line stays above the text.

### D5. Commands share the run's look

`bash__run` and `run_code` report the same fields, so both use the same row and the same output block. The interface says "Failed" when the exit code is not zero; the code is in the badge's tooltip and in the raw result.

### D6. The view rests on what was made

When a reply ends well, or a chat opens on such a reply, the view goes no further than the top of the last thing the reply made: an app, a document, a sheet, slides or a picture, which all share one card in the chat. If the end of the chat and that top fit on the screen together, the view stays at the end, as today. What is open in the side panel is already in view, so the chat stays at its end until the panel closes.

`FollowBottom`, which already knows whether the person scrolled away, holds this place. A person who scrolled away is never moved. The first scroll, wheel or key after the reply ends the rest, and a new message follows the end again. Questions added under the reply and an app that takes its height a moment later do not count as a move.

Alternative considered: moving the card below the reply's last words. Rejected: the page would change order when the reply ends, and a reply that explains several things it made would lose its thread.

### D7. The sidebar makes room

Below 1200 px, opening something beside the chat folds the sidebar to its icons, and closing it brings the sidebar back. A person who opens the sidebar meanwhile keeps it open. At 1024 px this gives the chat about 440 px and the app 520 px, instead of 350 and 410.

Alternative considered: scaling the app to the panel's width. Rejected: it makes text too small to read, and an app that captures the mouse would need its positions translated.

The changes stay in the `chat` layer of the page and in the turn engine. Nothing new runs, reads files or acts, and no approval rule changes.

## Risks / Trade-offs

A person who follows the code while it runs needs one more click, or advanced options. The step count since the last plan update is a rule of thumb: a model that works long on one step loses the mark, and gets it back with its next update.
