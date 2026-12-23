## Decisions

- **What is known is enough to choose.** The window keeps the profiles as last read, because the composer names the model that answers. The menu draws from it and asks again behind it. When the answer is the same nothing is redrawn, so no entry moves under the pointer; when it differs, the list is drawn again with the focus on the same entry.
- **One read, shared.** `private-badge.ts` already reads this when a chat opens. It now keeps the read under way, and the card, the menu and the chat's opening share it. After a change made in the window (Private switched) another read follows, because the one under way may be from before it.
- **Unknown stays careful.** Until who answers here is known, a list offers only models on this computer, as when Private is on. The menu then says that it is looking, instead of offering a model that Private would refuse.
- **Servers together.** `providers.rs` joins the requests to the servers on this computer. The order of the list stays that of the table of providers. Each server keeps its own limit of two seconds, so the wait is at most that.
- **One row for every card.** The row is a rule of `.error-card`, not of one card, so the cards for a stopped reply, a limit and a held message follow it.

No command, file access or model action is added, so there is nothing new to approve or sandbox.
