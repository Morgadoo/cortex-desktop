## Decisions

- **Hidden, not deleted.** `chat/simple-mode.ts` names the preparation steps and answers whether one shows. The saved reply keeps them, so turning advanced options on in an open chat brings them back. The transcript, the live line and the line that groups finished steps ask the same function.
- **What is hidden never leaves a hole.** Two runs of steps that only a hidden step separated stay one run. A reply that has nothing but hidden steps shows no line. While a hidden step is the newest, the live line says that Cortex is thinking or working.
- **One table for the names.** `chat/tool-labels.ts` holds, per tool, what it did and what it is doing. A test reads the engine's own table of tools and fails when one has no name, no translation, or the same words for both moments.
- **An error is not a detail.** Raw input and result are for people who asked for them. The reason a step failed is not raw: it stays for everyone, without the input.
- **The icon stands where the arrow was.** A step with nothing to open keeps its place and its look, but is not a control: the keyboard skips it and nothing promises an answer to a click.
- **A tool the app does not know.** A connection's tool keeps the name its connection gave it, with the connection's name in front. A sub-agent's row says "Working" instead of a stored name.

## Trade-offs

Someone who wonders why a reply waited sees "A trabalhar…" where "Ferramentas encontradas" stood. It is less exact and says more to most people; the exact line is one setting away.

No command, file access or model action is added, so there is nothing new to approve or sandbox. The changes stay in the interface layer, except for one sentence in `chat/turn`.
