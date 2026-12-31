## Decisions

- **The address decides, not the vendor's name.** `profiles::runs_here` takes the settings and a model reference. The built-in runtime is here; Ollama, LM Studio and `llama-server` are here while their address is a loopback one or `localhost`. An address on the local network is another machine. The function by vendor alone is removed, so that no code can ask the weaker question.
- **An OpenAI-compatible server stays elsewhere.** It may be a gateway that passes requests on, so a chat treats it as before even at a loopback address. Saying that one is a local model would be a setting of its own.
- **Confidential text is withheld from errands, not redacted.** Routing falls back to the rules and the models on this computer, and a title to the first words of the chat. The passages of a library are split by classification before the request is made, so nothing confidential reaches the code that sends.
- **The gate sits in the client.** An MCP session reconnects, refreshes its token and says goodbye on its own. Its HTTP clients ask the gate before every request, so no path is left to remember. Closing the sessions when Privado is turned on is the tidy part, not the guard.
- **Two kinds of client.** One that carries a key, a file or the person's words follows a redirect on the same origin (scheme, host and port) only, and the caller gets the redirect itself otherwise. One that reads something public may be sent on, and asks the gate for each address.
- **One path for other apps.** Every endpoint of the local API and the `ask` tool go through one type that filters, checks the budget, records and prices. An agent past its budget answers 402 with the sentence a chat shows. A run with no conversation is counted from the traces, with the estimate for a model that nobody prices.
- **Privado wins over the network settings.** The settings stay as they are and count again when Privado is off. Settings that cannot be read count as Privado on.
- **No image is not a failure.** An image already here is used. Without one, commands run under bubblewrap, as they do without Podman, and are refused where they may run only isolated.

## Approval and isolation

Nothing new runs and no approval is removed. Isolated code loses its network while Privado is on, and the approval facts read the same function, so a card never says that a command has a network it will not get. A command that asks to run on this computer is asked about as before.

The rule is in `chat/models` (`egress.rs`, `profiles.rs`); the callers are in `chat/grounding`, `chat/toolkit`, `chat/turn`, `chat/integrations`, the connector layer (`src/tools`) and `src/support/http.rs`. The isolation is Linux only, as today; everything else is the same on Linux, macOS and Windows.
