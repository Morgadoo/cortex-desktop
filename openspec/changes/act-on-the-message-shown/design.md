## Decisions

### D1. What identifies a message

`store::Shown` has the number, the time and the text. The time is the one that the chat keeps, sent back as it was received. A message without a saved time, such as some imported ones, is compared by its text. The text is not compared when there is a time, because ticking a box in an answer changes it. `check_shown` reads the chat with the function that draws it for the window, so both see the same messages.

The program refuses with one sentence, `CHAT_CHANGED`. The window knows it, loads the chat again and shows the sentence translated.

### D2. What uses it

| Action | Now |
|---|---|
| Delete one or several, rate, the reason of a rating, bookmark, "Should have used" | Checked with the change, under one lock |
| Rewrite | Checked on the chat that is read and then saved |
| Edit and answer again | Checked before the reply starts |
| Branch from here | Checked on the chat that is copied |
| Tick a box | Not changed: it already compares the text |
| Regenerate, Continue | Not changed: they act on the last message, without a number |
| Choose another version, compare versions | Not checked: the number is of the place where the versions part, and the window has no time for it |
| Remove a file or an image from the list of uploads | Not checked: that list has no text of the message. A file is found by its name; "Image 1" can be of another message |
| A decision taken from a chat, "copied" and "opened a source" in the statistics | Not checked: they change nothing in the chat |

## Layers

`cortex-store::store::editing` (store), `commands` (commands), `webview/pages/app/chat/shown.ts` (interface).

## Limits

- Two messages without a saved time and with the same text are taken for the same one if one is at the number of the other.
- While a reply goes on after a failure, the part of it that is drawn above the live one cannot be rated or bookmarked until it ends: it is not a message of its own yet.
- With an edit that answers again, a change that arrives between the check and the start of the reply is not seen.
