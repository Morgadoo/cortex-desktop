## Decisions

- **The address decides, not the vendor's name.** `profiles::runs_here` takes the settings and a model reference. The built-in runtime is here; Ollama, LM Studio and `llama-server` are here while their address is a loopback one or `localhost`. An address on the local network is another machine. The function by vendor alone is removed, so that no code can ask the weaker question.
- **An OpenAI-compatible server stays elsewhere.** It may be a gateway that passes requests on, so a chat treats it as before even at a loopback address. Saying that one is a local model would be a setting of its own.
- **Confidential text is withheld from errands, not redacted.** Routing falls back to the rules and the models on this computer, and a title to the first words of the chat. The passages of a library are split by classification before the request is made, so nothing confidential reaches the code that sends.
- **The gate sits in the client.** An MCP session reconnects, refreshes its token and says goodbye on its own. Its HTTP clients ask the gate before every request, so no path is left to remember. Closing the sessions when Privado is turned on is the tidy part, not the guard.
- **Two kinds of client.** One that carries a key, a file or the person's words follows a redirect on the same origin (scheme, host and port) only, and the caller gets the redirect itself otherwise. One that reads something public may be sent on, and asks the gate for each address.
- **One path for other apps.** Every endpoint of the local API and the `ask` tool go through one type that filters, checks the budget, records and prices. An agent past its budget answers 402 with the sentence a chat shows; the `ask` tool gives the same sentence as the error of its result, since an MCP call answers 200 either way. An agent with a budget is not asked when the cost of the request could not be recorded. The activity log takes no file names from another app's text. A run with no conversation is counted from the traces, with the estimate for a model that nobody prices.
- **Privado wins over the network settings.** The settings stay as they are and count again when Privado is off.
- **The rule for models is where the client is made.** `connect::connect_model` refuses a model elsewhere with the sentence of a chat, so a new caller cannot forget it. Callers still ask first where something better than a refusal is possible: an errand moves to a model here, and a turn stops before anything is saved.
- **The gate is asked at the last moment.** The client of a model carries the gate and asks it before each request, so a client made before Privado was turned on sends nothing after. A turn asks again at each step and ends with the sentence of a chat. A container or a command with the network, an image download and a build ask right before they start.
- **The switch is its own command.** `chat_set_private` changes one field and answers when the sessions elsewhere are closed. Saving the other model settings keeps the switch as it is, and changes to that file are made one at a time, so none writes back an older state.
- **One reading of what a chat holds.** `routing::needs` decides for the router, the turn and every errand. Only a proven "there is no such chat" makes a new chat; any other error keeps the text here, and the file is neither answered as new nor written over.
- **The question is content too.** A search that stays here uses vectors made on this computer, or the words. The turn's gate says so to library search, project search and the choice of tools. A search only in confidential libraries stays here whatever the chat.
- **Vectors made elsewhere go with the change.** Making a library confidential deletes its cached vectors unless the embedding model set up is on this computer. Indexing reads the classification for each document and before each batch.
- **Privacy settings that cannot be read are the stricter ones.** The filter is on and what is new is confidential. Settings says so where they are shown, and changing one saves new settings.
- **This computer is asked without a proxy.** An address here is never reached through the system's proxy, which may be another machine.
- **Settings that cannot be read are not a new profile.** `providers::load` answers with Privado on when the file is there and cannot be read, and with Privado off when there is no file. Every reader of the switch then agrees, the window included. The window says that turning Privado off saves new settings in place of the old ones. A routine's webhook stays stricter: with such settings it posts nothing, not even to this computer.
- **A library's classification covers the reading of its files.** A document goes to an extraction server only when the library may leave or the server is here; the built-in reader reads it otherwise, and what it cannot read is reported. A photo takes the stricter of the library's class and the one for new content.
- **One filter for whole requests.** `privacy::filter` redacts a request with its system text and gives back what restores the answer. The local API, summaries and errands use it; a reply keeps its own, which leaves out tool results the model needs exact. The summary is saved with the person's own data, since later requests go through the filter again.
- **No image is not a failure.** An image already here is used. Without one, commands run under bubblewrap, as they do without Podman, and are refused where they may run only isolated.

## Approval and isolation

Nothing new runs and no approval is removed. Isolated code loses its network while Privado is on, and the approval facts read the same function, so a card never says that a command has a network it will not get. A command that asks to run on this computer is asked about as before.

The rule is in `chat/models` (`egress.rs`, `profiles.rs`); the callers are in `chat/grounding`, `chat/toolkit`, `chat/turn`, `chat/integrations`, the connector layer (`src/tools`) and `src/support/http.rs`. The isolation is Linux only, as today; everything else is the same on Linux, macOS and Windows.

## Limits

Each says what can still happen, and when.

- **A request already sent finishes.** Turning Privado on during a request does not take it back; the next one is not made. A command that already runs with the network keeps it until it ends.
- **The last check and the start are two steps.** When Privado is turned on in the milliseconds between them, a container or a command can still start with the network.
- **Programs of their own connect by themselves.** A local MCP server, a coding agent and Git are started by the app and do not ask its gate. They can connect with Privado on while they run.
- **A command approved to run outside the isolation** has this computer's network.
- **The personal-data filter does not cover everything.** When it is on and Privado is off, the reviewer, the model calls of mini apps and the instructions preview go to a model elsewhere without it.
- **A copy that a service already has stays there.** Making a library confidential stops what is sent from then on and removes its passages from the Qdrant server set up, at the next search or index while that server answers. What an embedding service kept is not in the app's reach.
- **Vectors are judged by the model set up now.** When a library's vectors were made elsewhere and the embedding model was changed to one here before the library became confidential, the old file stays on this computer. It is not sent and not used, since it belongs to the other model.
- **The budget is read before a request and counted after it.** Requests sent side by side to one agent through the local API, or beside a chat of the agent, can each pass the check and together go over it by what they cost. When the disk fails after a request was recorded as started, its cost can be missing from the month.
- **Recording is tried, not guaranteed.** When the activity log cannot be written, a request without a budget is still made; Settings says that the log could not record.
- **Replaced settings lose their explanation.** With model settings that could not be read, saving another field writes a new file in which Privado stays on, and the window no longer says why.
- **Two copies of the app of different versions** share the file of the model settings without the lock when the older one does not know it: a change made in it at the same moment can undo the switch.
- **Not tested:** real Podman, macOS and Windows. The isolation is Linux only.
