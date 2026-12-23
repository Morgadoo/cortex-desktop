## Why

R5.20, phase R5 (local models), from the first trial with a real local model (`docs/ensaio-modelo-local.md`, sections 2, 3 and "Visto de passagem").

- The app sizes a chat for 128,000 tokens on any model it does not know. A person's own Ollama, LM Studio or `llama-server` usually holds far less, so a long chat is refused, or silently cut, long before the app would summarise it.
- The first answer of a built-in model waits for about 6,000 tokens of instructions and tools to be read. In the trial that took 28.7 seconds on a busy card, and by arithmetic about two and a half minutes on a processor alone. The person spends that time typing, and the model spends it idle.
- When the model on this computer stops, the card blames "the provider's service". There is no provider. The result of the routine tool calls the page "Scheduled" to a person who sees "Agendado".

## What Changes

- **The size of a person's own server.** The app asks the server for the context the model is loaded with, at the address the person configured, and uses that size for summarising, for clearing old results and for the context view. A server that does not say keeps today's behaviour.
- **Read ahead.** When the person starts to write to a built-in model, its server reads what the message will start with: the same instructions, tools and earlier messages. A real message takes over at once. Text that depends on the message moves to the end of the instructions, so everything before it stays the same.
- **Words.** The failure card of a model on this computer says that the model stopped and what to do, and the line before it no longer speaks of a service. The routine tool names the page as the person sees it.

Out of scope: sending fewer tools to a built-in model, a limit for a reply that never ends, telling the person that their server's context is too small, asking vLLM, and changing the context a server was started with.

## Capabilities

### New Capabilities
- `models/own-server`: how the app learns the context size of a server the person connected.

### Modified Capabilities
- `models/local-runtime`: reading ahead on the built-in server.
- `performance/turn`: what comes first in the instructions.
- `chat/model-recovery`: the card of a model on this computer.

## Impact

`src-tauri/src/chat/models` (new `own_server.rs`, `local_models/`), `src-tauri/src/chat/turn` (window, instructions, read ahead), `src-tauri/crates/cortex-kernel` (order of the prompt's sections), one new command, and `webview/pages/app/chat` (composer, failure card) with new strings in five languages. New local requests, listed in `docs/network.md`: to the address of a server the person configured, and to the built-in server. Nothing goes to any other address and no setting is added.
