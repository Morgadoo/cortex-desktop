## Decisions

- **Two turn events, like compaction.** `retrying` carries a reason, the next attempt, the number of attempts and the moment it starts; `retryEnded` takes it back. They travel on the existing chat event channel and are kept in its replay, so a window that opens during the wait shows the same line. The moment is absolute, so the count does not start over. `chat/base/events.rs` holds them; the engine (`chat/turn/engine`) sends them.
- **The end is the first thing the service sends, not the first word.** A model can think in silence for a while after it accepted the request. A switch to the backup model also ends it. An error or a stop ends the turn, which clears it in the page.
- **Three reasons.** Unreachable (no connection, a dropped or silent one, a gateway without an answer), busy (rate limit or overload) and failing (the service answered with its own failure). The event carries no provider text and no address; those stay in the log and behind Details on the error card.
- **One place to look.** The notice takes the place of "Thinking…" in the existing disclosure, which keeps its focus and stays open, or of the status line between steps. Activity and Today use the detail that their rows already have. The sidebar keeps its loader: the chat is still working.
- **Sub-agents.** A worker's retry shows on its own row, which then returns to what the worker was doing.

## Trade-offs

The first attempt gives no sign until it fails. For an address that drops packets that takes 30 seconds, the HTTP client's limit on Linux. A shorter limit for connecting alone would help and is left for a separate decision.

No command, file access or model action is added, so there is nothing new to approve or sandbox.
