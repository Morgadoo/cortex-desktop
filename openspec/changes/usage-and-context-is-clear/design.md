## Decisions

- **The engine's rule, not a copy.** Two things sum up a chat: between messages at 60% of the window (`compaction_point`), and a fold of the steps, by the app itself past 95% of the window counted as 200,000 tokens at most (`fold.rs`). So the mark is 19% for a model that reads 1,000,000, and 95% of 200,000 for one long request. `summarizes_past`, beside `due`, gives the earliest that is true for the chat, or nothing when neither has anything older, and a test compares it with `due` just at the mark and just past it. Instructions past 60% leave no room, and then no mark is shown. The model can also ask for a fold earlier, which nobody can foresee, so the window does not speak of it. When a summary happens does not change. The sentence says what happens, and not that it will work: the summary is a request that can fail.
- **Groups in the interface.** The engine keeps its exact parts; `usage.ts` maps each to one of six groups. A name that is not in the table goes to "What Cortex needs to work" as "Other instructions", so a part added later is counted and seen.
- **The groups add up.** The parts are estimates of four characters a token, and the total is what the service measured. Each part is fitted to that total by its running sum, so rounding loses nothing.
- **An unknown size has no percentage.** A share of an assumed 128,000 would look measured. The window says what Cortex assumes and shows the tokens.
- **No colour alone.** A row under the bar has the words, value and share of each part, and a screen reader skips the bar. A group keeps its colour whatever its place. The colours are the tokens of the artifact types, which reach 3:1 in both themes.
- **The next step is a new chat.** The app has no action that summarizes now, and a branch copies the whole chat, so neither would make room.

## Layers

`ui/parts-bar.ts` is in the interface's shared layer and imports only formatting. `chat/context-view.ts` takes the window out of `chat-settings.ts`. In Rust the rule stays in the kernel crate, and the command only adds whether the size is known.

Nothing runs a command, reads a file of the person or lets a model act, so there is nothing to approve or sandbox.
