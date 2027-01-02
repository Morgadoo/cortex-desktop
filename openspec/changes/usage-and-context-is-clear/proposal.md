## Why

R8, continuous improvement of the interface; report 04 (design and simplification). The window "Usage and context" answers "how full is this chat, and what did it cost?" last, after explanations of prices and budgets. Its bar shows the whole window, so in a short chat every part is a few pixels wide, and in a low window the bar disappears. Up to fifteen parts share eight colours and carry names of the inside ("Tool definitions", "App context"). The mark at 60% is a fixed text that is wrong for models with a large window, a model whose size nobody gives is shown as if it held 128,000 tokens, and a failure opens nothing.

## What Changes

- Two answers come first: how full the chat is, and what it cost, with "Set price" beside a price that is not known.
- "What the next message carries" has a bar of its own for what is used, in at most six groups in everyday words that add up to the total. A group opens to its exact parts; advanced options add the stored names.
- The engine says from how many tokens on it sums up the older part of this chat, whether that happens before the next answer, and whether the size of the model's window is known.
- The window opens at once, and has words for loading, nothing sent, an unknown size, an external agent and numbers that cannot be read, with a way to try again.
- The bar with named parts is a shared piece (`ui/parts-bar.ts`), which the page "Performance" can use later.

Out of scope: summarizing on request, a new chat that carries a summary of this one, "Usage this month", and the page "Performance".

## Capabilities

### Modified Capabilities
- `chat-surface`: what the usage dialog answers, in which order, and its states.

## Impact

`webview/pages/app/chat/context-view.ts` and `usage.ts`, `webview/pages/app/ui/parts-bar.ts`, styles and six tokens; three fields in `Breakdown` (`cortex-kernel/src/context.rs`) and the command that fills them; five translations; the journey `usage-context`. No setting, stored format or network call changes. No difference between Linux, macOS and Windows.
