# Design

## What is there

`trial/webkit.rs` opens the app in an offscreen view of 1280 x 800. While a click, key, press or move is made it already takes a picture every 150 ms, to tell how much changed. `probe.js` makes the step inside the page. Nothing reaches the window before the call ends.

## Decisions

### An event of its own, not part of the turn's record

The pictures go to the window as `chat://trial`, with the chat and the call. `ChatState::record` keeps the turn's events for a window that opens late, up to 5,000; pictures do not belong there. The state keeps only the last picture and step of a running trial, and drops them when it ends. A chat opened in the middle asks for that one.

### The picture is the one already taken

Each picture taken to compare is also shown, so a trial with somebody watching takes no more of them during those steps. A `wait` takes pictures too while it is watched. `run` and `type` get one after the step. Making the JPEG leaves the main thread, which only copies the points. While the one before is being made or was not drawn yet, only the newest one waits and those between are left out, so what is shown last is how the app is now. The trial never waits for it. While the app loads, a picture is taken every 0.7 s if somebody watches.

Nothing is made or sent when no window shows that step. The step says that it is there every two seconds and when it goes, and one that said nothing for five seconds counts as gone. A trial that starts under a view already there is the same call, so the first picture is not missed.

### The pointer is drawn by the chat

There is no pointer in the copy. `probe.js` reports where the step lands before it makes it: the middle of the element that is clicked, or of the page for a press or a move. The chat draws a pointer over the picture at that place, so the app under test is not changed and the pictures the assistant gets have no pointer. It stays where it was during a key, a wait or a text, as a hand would leave it, and is not shown while code runs. With "reduce motion" it appears there instead of moving.

The chat follows its end while a reply grows, and the live view is tall. An app that the person is using in the chat stays where it is: the chat does not move while they are in it.

A click on an element outside the visible part is said in words, without a pointer at a wrong place.

### Words

The line is made in the window from the step, so it is translated: "Step 3 of 8: click “Start”", "hold W for 2 s", "wait", "write in “Name”". A `run` step is code. It is shown as "read or change a value in the app", with the code only under the advanced options, because nothing of it is seen on the picture and a person could take a value that was set for one that was reached.

What the page or the model wrote, such as the name of a button, is shown as text and not translated.

### Afterwards

The steps and how each went are in the call's arguments and result, which the chat saves already. The list is made from those, so old chats get it too. A step whose line in the result is missing, there twice or about another step is listed without how it went.

## Risks

- **Time.** The trial has a limit for all of its steps. Measured before and after: the same trial, watched and not watched. If watching adds more than 5 %, the pictures are taken less often. Measured on 2026-12-30, on a computer in use: nine steps over a real page, six times each, 22.8 s watched and 23.0 s not (medians); eight steps in the app, five times each, 11.8 s and 12.0 s, with 25 to 29 pictures and none.
- **Memory.** One picture waits at a time, at most.
- **What it shows.** Only the app's own page, which the person has in the chat anyway.
