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

### D3. Where an exchange starts

Continue stores a "Continue." of the engine's own, without a time, and the window draws what follows as the same reply. `exchange_range` uses the rule of that drawing (`is_nudge`): such a message neither starts nor ends an exchange, unless there is no reply before it. A "Continue." that the person sent has a time and is a message of its own. `is_prompt` stays as it was, because Regenerate writes only the last part again. Ticking a box looks for it in the same range.

When a reply fails again after Continue, the part drawn above the failed one has a number that no stored message has. Selecting messages sends, for each number, the first stored message at that number or after it, once.

The window keeps a failed reply in memory until the next message. Both deletions go through `onDeleted`, which clears it once the program has deleted: the saved chat then says what is left, with the card of the failure if its question is still there. A refused deletion, a reply that is running and other chats keep what they have.

### D4. With open editors, sync and what stays on this computer

An open editor follows its message when an earlier one is deleted (`open-edits.ts`). Before it saves, the window reads the chat again and takes the number and the time that the message has now; the program then compares them with the change. Where the message is gone or has other words, the editor closes and what was typed goes to the message box.

A deletion is a change of the chat, and sync treats it as one:

| On the other device | Result |
|---|---|
| The chat did not change | The messages go there too |
| It went on, and the last exchange was deleted here | The longer chat stays, so the deleted exchange comes back |
| It went on, and an earlier exchange was deleted here | Both versions are kept, the second as "(2)" |
| The chat is answering | It waits for the next sync |

Deleting messages does not take back what the chat's tools read or that it read confidential content: those marks are of the chat. What only a deleted message referred to no longer counts.

## Layers

`cortex-store::store::editing` (store), `commands` (commands), `webview/pages/app/chat/shown.ts` (interface).

## Limits

- Two messages without a saved time and with the same text are taken for the same one if one is at the number of the other.
- While a reply goes on after a failure, the part of it that is drawn above the live one cannot be rated, bookmarked or edited: it is not a message of its own. If the reply fails again, this lasts until the next message is sent. The sentence shown says that the chat has changed, although it has not.
- A failed reply that is deleted in one window stays on screen in another one that was showing it, until the next message or until that window is opened again.
- The reason typed for a bad rating is lost if the chat changes while it is being typed.
- The other versions of an answer keep no times. In a version that was chosen again, and in an imported chat without times, a "Continue." that the person sent after a reply is drawn and deleted as the engine's. Comparing versions shows a reply only up to the place where it went on.
- With an edit that answers again, a change that arrives between the check and the start of the reply is not seen.
