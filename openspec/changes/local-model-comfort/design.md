## Context

A turn asks `TurnState::context_window` once and sizes everything with it. The catalogue behind it answers 128,000 for a model it does not know, and the maker's maximum for one it does. Both can be far above what the server was started with: Ollama starts with 4,096 tokens on a card under 24 GB.

The built-in server answers one request at a time (`--parallel 1`) and keeps what it has read. Measured on a laptop's processor with 4 threads (Qwen3.5 0.8B, release b13382, 5,969 tokens of real instructions and tools): reading takes 61 s and 114 s of processor time, loading the model 1.6 to 3.8 s and about 2 s of processor time. After that a real message reads only its own 20 or so tokens, also after a title request in between.

## Decisions

### D1: Who is asked, and what

Documentation read on 23/12/2026:

| Server | Request | Field |
|---|---|---|
| Ollama | `GET /api/ps` | `models[].context_length` of the loaded model |
| `llama-server` | `GET /props?model=<id>&autoload=false` | `default_generation_settings.n_ctx`, per slot |
| LM Studio | `GET /api/v1/models` | `loaded_instances[].config.context_length` |

The loaded size counts, never the model's maximum. `autoload=false` keeps a `llama-server` with several models from loading one just because it was asked.

The vendors `ollama` and `llamacpp` are a person's own servers and are asked at their configured address. An OpenAI-compatible address is asked only when it is on this computer, since elsewhere it may be a company's gateway. The request goes through the egress gate (`Purpose::Model`), so Private lets it reach only this computer. It follows no redirect, carries the key saved for that address and no other data, and has one second in total.

### D2: When it is asked

No server says when it started, so "once per server start" is approximated. The answer is kept by address and model, and dropped when a call to that model fails, when a reply reports more tokens than it, after five minutes without use (Ollama unloads a model then), and with the app. A server that has not loaded the model yet cannot say, so it is asked once more after the first reply. After two silences the app stops asking until the answer would be dropped.

The answer lives in the turn layer's state cache. The model layer only asks.

### D3: A context smaller than the instructions

With 4,096 tokens the instructions and tools alone do not fit, and summarising the chat before each message would cost a request and gain nothing. When they take more than the share at which a chat is summarised, the turn does not summarise and works as today.

### D4: What is read ahead

The request is built by the turn's own functions, from the stored chat (or a new one) with a placeholder message, and asks for one token. Whatever the turn sends before the new message is then the same by construction, and a test compares the two bodies.

Four sections depend on the message: related facts, knowledge pages, the project's glossary, and skills when there are more than thirty. They move to the end of the instructions for every model. For a person without them the instructions are read ahead in full, and for the others up to the first of them. This also helps providers that cache a request's beginning.

### D5: When it is read

When the text box of a chat changes for the first time since the last message, the window asks once. The engine then does nothing when:
- the model is not built-in, or Automático has yet to choose it;
- a turn is running on the built-in server;
- the computer is in power saver mode (the desktop portal's `power-saver-enabled`; a desktop that does not say counts as no);
- the server that runs now was already asked to read the same request;
- the chat is due to be summarised, because the request will change.

A model that is not loaded is loaded first, because loading is a small part of what reading costs, but only when nothing else has to leave for it and memory is not short: no other built-in chat model is loaded and the free memory holds the model with 2 GB to spare. Otherwise nothing is read.

### D6: Giving way

Every other use of the built-in model goes through `local_models::connect`, which first drops the read ahead. The server keeps the part it has read, so a message that starts the same loses nothing. A server finishes the batch it is on before it notices: on a processor that batch goes from 2,048 to 512 tokens. With the model of the context above, a message behind a dropped read then waited a median of 2.2 s instead of 13.7 s (ten each), and reading everything took no longer (55.8 s against 57.1 s, five each). A load is never dropped, since the message needs it too.

### D7: No trace

The read ahead saves nothing, emits no event, and writes no usage, trace or activity line. The server is the app's own and on this computer. A failure is only logged.

## Risks / Trade-offs

- [The person writes and does not send] → processor time is spent once per server start and prompt, never in power saver mode.
- [The placeholder changes what the turn would send] → the test compares the bodies, for a new chat, a project chat and a chat with history.
- [Moving four sections changes the instructions of every model] → their text stays the same, only the place changes.

## Security

No approval, sandbox or tool changes. The size is a number from the person's own server and only sizes requests: values under 512 or not a number are ignored.
