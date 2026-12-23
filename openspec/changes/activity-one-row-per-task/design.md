## Decisions

- **Fold after the list is built.** `activityList` still returns every attempt, and its tests stay as they are. A second step, `foldAttempts`, moves an ended attempt into the row of the same work. Nothing is dropped: the tests of this step count that every attempt is still there once.
- **The conversation decides.** An attempt carries the conversation it ran in. If that conversation is one of a code task's, the task owns the attempt; otherwise the conversation does. A title is never compared, since two tasks can have the same one.
- **Which row is the owner.** The first row, from "Needs you" to "Ended", that stands for the task or the chat. Without one, the newest attempt, which keeps its place in time.
- **The reply the row is about is not said again.** A task remembers the run of its last reply, so a row that says how that reply ended does not repeat it. A chat's row says how its newest reply ended; when the registry agrees, the same holds. When it says something else (the person stopped it), the line stays, because it is news.
- **Only the app's own replies.** A run in the terminal is work that someone started elsewhere, and can be stopped from its own page. It keeps its row even when it used the same conversation.
- **Closed by default, and it stays as left.** The list redraws with every event; an open fold stays open.
- **A confidential chat says nothing more.** Inside a fold there is only how the reply ended and when, never a title.

## Trade-offs

"Ended" is shorter, so the number beside it now counts pieces of work and not replies. The replies are one press away.

No command, file access or model action is added, so there is nothing new to approve or sandbox. The change stays in the interface layer.
