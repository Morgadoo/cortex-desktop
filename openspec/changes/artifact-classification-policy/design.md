## Context

- The envelope (R1.6/R1.7, `cortex-artifacts/src/envelope.rs`) has `classification: Classification { Public, Internal (default), Confidential, Restricted }` and, for apps, `capabilities { requested, granted, grantedForVersion }` with `Capability { Storage, Model, Connection(id) }`. Nothing in the app reads either.
- The store (R2.11, `cortex-store/src/artifacts.rs`) creates artifacts with the default classification and has no way to change envelope metadata other than a title.
- R5.8 (`chat/models/decisor/routing.rs`) keeps personal data off cloud models in Automático: `enforce` replaces a cloud model with the nearest rung on this computer (`Rungs::local`, `nearest`) or stops the turn with a sentence; `profiles::runs_here` is the one test of "on this computer". The reply's route (`RouteNote`, `RouteReason`) shows why in the window.
- Artifact content reaches models today through (mapped in full before this design): the chat's own canvases in the system prompt (`state_cache::canvases_for` → `canvas::prompt`); `#` mentions, which the composer inlines as text (`chat_get_canvas`); the project notebook and decision log in a project chat's prompt (`project_context`); `search_project` (notebook and decision excerpts, and other chats); `search_chats` and `read_chat` (other chats' text, which may quote an artifact); notebook consolidation and chat cards (`cards::ask_model`); "Improve with AI" (`chat_improve_text`, with a silent backup-model retry in `ask_text`); and the turn's backup model (`steps.rs`), which reuses the same request on another model without a check.
- Mini apps run in an iframe (`sandbox="allow-scripts allow-forms allow-modals"`, opaque origin, `connect-src 'none'`); there is no host bridge yet.

## Goals / Non-Goals

**Goals:** a confidential or restricted artifact never reaches a cloud model by any path; the turn moves to a local model when it can, and says so in one sentence when it cannot; public and internal artifacts behave exactly as before; the person sets the default and each artifact's classification; mini apps can ask Rápido for text, approved once, under their own classification.

**Non-Goals:** organisation policies, export and sharing limits by classification, the other app capabilities, MCP Apps in full (R6.10), the app's own window.

## Decisions

### D1. What each level lets a model read

| Classification | Cloud model | Model on this computer |
|---|---|---|
| `public` | yes | yes |
| `internal` | yes | yes |
| `confidential` | no | yes |
| `restricted` | no | yes |

`Classification::stays_here()` (in `cortex-artifacts`, the leaf crate that owns the enum) is the table. `restricted` is the stricter label of report 09 §6.1 for sharing and export (later); for models it is the same as `confidential`, since a model on this computer is as private as the store itself. The levels keep the envelope's names; the window shows them translated (Público, Interno, Confidencial, Restrito).

### D2. One gate (`chat/models/artifact_gate.rs`, layer 1 `models`)

```rust
pub(crate) enum Reader { Here, Cloud }
pub(crate) struct Gate { reader, withheld: Mutex<Vec<String>>, read_confidential: AtomicBool }
impl Gate {
    fn for_model(reference) -> Gate          // profiles::runs_here, as R5.8
    fn admits(&self, Classification) -> bool // the D1 table, nothing else
    fn pass<T>(&self, title, Classification, content: T) -> Option<T>
    fn chat(&self, confidential: bool) -> bool
    fn sentence(&self) -> Option<String>     // "Left out: …"
}
```

Every path that turns artifact content into model input holds a `Gate` built for the model that will read it and puts the content through `pass` (or `chat` for a confidential chat). `pass` is the only code that decides; the paths only say what they have. Withheld titles are collected for the one sentence; a confidential content passed to a reader `Here` sets `read_confidential`, which the turn stores on the conversation (D6). The test of locality is `profiles::runs_here`, the same one R5.8's Privado rule and routing use, so there is one answer to "is this model on this computer".

Outside a turn (consolidation, cards, "Improve with AI", the app bridge) the caller builds the gate for the model it is about to call. In a turn the engine builds one gate after routing and passes it to the prompt, the tool handlers (as the turn's model, `_model`, set by the engine like `_project`, never by the model) and the request builder.

### D3. The turn moves to this computer, or leaves the artifact out

`turn/engine/routing.rs::classification_route` runs after `auto_route` and `profile_route`, on the concrete model:

1. It collects what the turn would read: the chat's canvases, the project's notebook and decision log (project chats), the artifacts the message mentions, and whether the chat is already confidential (D6).
2. If any of it is confidential or restricted and the model is a cloud model, it asks R5.8's rungs for the nearest model on this computer (`routing::stay_here`, the part of `enforce` that searches the rungs, now shared by both). Found: the turn runs on it, with a route note `RouteReason::Confidential` ("a confidential artifact stays on this computer"), shown by the reply like Automático's reasons.
3. None: when the chat's history holds confidential text (a confidential canvas of this chat, whose tool calls are in the history, or a chat marked confidential), the turn stops with "Not sent: this chat holds a confidential artifact, which stays on this computer, but there is no model here to answer it. Set one up under Settings → Model." Otherwise the turn runs on the cloud model, the gate leaves the artifacts out, and the chat shows "Left out: “Title” is confidential and stays on this computer, and there is no model here to read it." as a notice before the reply (one sentence, titles joined).

An artifact found mid-turn (a `search_project` hit) cannot move the model any more: the gate leaves it out of the tool result and the result says so in the same sentence.

The turn's backup model (`steps.rs`) is used only when the gate admits it too: after a confidential read on this computer, a cloud backup is not tried. `ask_text`'s backup retry takes the same check (`backup_allowed`).

### D4. Mentions by reference

The composer's `#` mention of an artifact adds `<artifact id="…" title="…"/>` to the message instead of its text. `steps.rs::prepare_request`, after `request_messages` and before redaction, expands each reference in the request through the turn's gate (the artifact's head text, clipped like a canvas in the prompt, 12,000 characters); one the gate refuses becomes `(left out: "Title" is confidential)`. The stored message keeps only the reference, so a later request on a cloud model, or a title or card made from the message, never carries the text. This also stops large mentions going to the Uploads library.

### D5. Paths and their gate

| Path | Where the gate is asked |
|---|---|
| Chat's canvases in the prompt | `canvas::prompt` takes the gate; `Canvas` carries its classification |
| `#` mentions | D4 |
| Notebook and decisions in a project chat's prompt | `notebook::project_context` takes the gate (the artifacts' own classification) |
| `search_project` | notebook/decision excerpts and other chats' excerpts pass the gate built from `_model` |
| `search_chats`, `read_chat` | a confidential chat is left out for a cloud `_model` |
| Notebook consolidation | `notebook_model` keeps a cloud model only if the gate admits the notebook; else a local one or the extract (no model) |
| Chat cards | a confidential chat keeps no card (its text would reach the project's other chats and the notebook) |
| "Improve with AI" | `chat_improve_text(text, artifactId)` builds the gate for the chosen model; refused with the sentence |
| Turn backup model, `ask_text` backup | D3 |
| Mini-app `model` | D7 |

### D6. Confidential chats

`Conversation.confidential: bool` (and on `ConversationSummary`, so search filters without opening files) is set when a turn's gate let confidential content through to a model here: the chat's history may now quote it. It stays set. It routes the chat's next turns as in D3, removes the chat's card (D5), and the gate leaves the chat out of searches and `read_chat` for cloud readers. Nothing new is shown for the chat itself; the reply's route reason and the sentences say why a turn stayed here or stopped.

### D6b. Default classification and where it is changed

- Default `internal` (envelope default; report 09 §6.1 example; report 09 §10 "privado por omissão" is about visibility, which stays private). Several defaults are valid (a cautious person wants `confidential`), so per the owner's rule there is an advanced setting in Privacy & permissions, "Classification of new artifacts" (Public · Internal · Confidential · Restricted, default Internal), stored as `PrivacySettings.default_classification` in `chat/privacy.json`. `Create.classification` carries it to the store for canvases, imports, notebooks and decision logs.
- `ArtifactStore::set_classification(id, c)` rewrites the manifest without a new version (like a title). Command `chat_set_artifact_classification`. The artifact panel's "…" menu and the gallery card's "…" menu have "Classification ▸" with the four levels (the current one checked); a confidential or restricted artifact shows a small badge in the panel header and on its gallery card.

### D7. The `model` capability for mini apps

- **Declared**: the `canvas` tool accepts `capabilities: ["model"]` for an `app`; it is written to `capabilities.requested`. The tool's guidance shows the bridge call. An undeclared capability is refused without asking.
- **Bridge**: the app calls `parent.postMessage({jsonrpc: "2.0", id, method: "sampling/createMessage", params: {messages: [{role: "user", content: {type: "text", text}}], maxTokens}}, "*")` (MCP's sampling shape, so R6.10's MCP Apps host can take it over). `canvas/app-bridge.ts` listens in the main window, accepts a message only when `event.source` is the `contentWindow` of a frame it registered for that artifact (`appFrame`), and replies to that window with `{jsonrpc, id, result: {role: "assistant", content: {type: "text", text}, model}}` or `{error: {code, message}}`. The iframe's `sandbox` attribute and the app CSP are unchanged; `postMessage` needs neither network nor same origin.
- **Approval**: `chat_app_model(id, text, maxTokens)` refuses with code `needs-approval` unless `capabilities.granted` has `model` and `grantedForVersion` is the head. The bridge then asks the person once ("“Title” wants to ask the Rápido model for text. What it sends can include the data in the app."). Allow → `chat_app_grant(id, "model")` records the grant for the head version, then the call is retried; Don't allow → the app gets an error and is not asked again until reload. A new version of the app asks again.
- **Model**: Rápido only (`profiles::resolve(Fast)`). The app's classification goes through the same gate: confidential/restricted → R5.8's local rung for Rápido (`stay_here`), else refused ("no model on this computer"). No backup model. No tools. At most 4,000 tokens out, 16,000 characters in, 50 calls per hour per app (report 09 §11.2), counted in a `ChatState` part.
- **B13**: an app that also requests a `connection:` capability is refused `model` ("needs advanced mode") until R6.10 builds that.
- **Where**: the panel, the canvas and the outputs view (main window). The app's own window has no host page; there the call gets no answer, and the guidance says so.

### D8. Layers

`artifact_gate.rs` is in `models/` (layer 1) and uses `profiles` (same layer) and `cortex-artifacts`. `classification_route` is in `turn/` (layer 2). Commands are thin in `commands/` (layer 3). The bridge is in `webview/pages/app/canvas/`.

## Approval and sandbox

Nothing new runs commands or reads files. The model call from an app is approved once per app version by the person and is limited (D7). The sandbox does not change. The gate only removes or reroutes content; it never sends anything new anywhere.

## Platforms

Linux, macOS and Windows alike: no platform code. On Windows the app frame's origin is `http://cortexapp.localhost`; the bridge checks the frame's window, not its origin.

## Risks / Trade-offs

- A chat that needs a confidential artifact and has no local model loses that artifact's help; that is the point.
- A chat marked confidential cannot return to cloud models; to use one, the person starts a new chat. Simple and safe; a later package may offer "forget".
- Mention text is read at every request (a cache hit in the store); the cost is one blob read per step.

## Revisão de segurança

A review after the implementation looked for every way artifact content, or text a model here derived from it, could reach a model elsewhere without the gate. Each finding was fixed in this change unless marked otherwise.

| # | Path found | Risk | Fix |
|---|---|---|---|
| 1 | The turn's backup model (`steps.rs`) reused the same request on another model | A local turn that read a confidential canvas fails, and the cloud backup gets the whole request | `Gate::fallback_allowed`: after a confidential read, only a backup here |
| 2 | `ask_text`'s silent backup retry | "Improve with AI", titles, follow-ups and translations of confidential text fall over to a cloud backup | `ask_text_gated`, used by every errand on artifact or chat text |
| 3 | Chat titles, follow-up suggestions, translations of a reply, an agent's reflection | They send a confidential chat's opening, last exchange or reply to the errand model (Rápido, often cloud) | `artifact_gate::for_chat`: refused (title falls back to the first words) unless the model is here |
| 4 | Chat cards and the notebook built from them | A confidential chat's card reaches the project's other chats and the notebook writer | A confidential chat keeps no card; a confidential notebook is consolidated only here, else by the extract |
| 5 | `#` attach of another chat (`chat_conversation_text`) and of an artifact | The text was inlined in the message, stored, and sent to whatever model answered later; large ones went to the Uploads library and its embedder | Both travel by reference (`<artifact …/>`, `<chat …/>`), filled in per request through the gate; `chat_conversation_text` refuses a confidential chat |
| 6 | "Ask about this" on a canvas selection | The selected words went into the message as a quote | For a confidential or restricted canvas the message gets the reference, not the words |
| 7 | Global search's "answer from results" (`chat_answer_from_results`) | Snippets of confidential chats sent to the chosen model | Chat cards pass `Gate::chat`; the gated ask has no cloud backup |
| 8 | Project search's semantic step | A confidential chat last set to a cloud model would be sent to a cloud embedder | `sendable` treats a confidential chat as local whatever its model |
| 9 | The `canvas` tool on a confidential canvas from a cloud model | An edit's "found 0/1/several times" and a sheet error's sheet names let a model probe the text | The tool refuses a canvas the gate does not admit |
| 10 | Sinks after a confidential read here: `remember`, `knowledge_write`, `propose_decision`, `save_skill`, `web_search` | The model could copy the content into memory, knowledge, decisions or skills, which every chat (and cloud models) read, or into a search query | Refused for the rest of that chat ("nothing from it is saved where other chats read it") |
| 11 | Delegated workers, `message_agent`, the independent reviewer | Model-written task text could carry the content to an agent's own cloud model | After a confidential read, workers and the reviewer use a model here; a message to an agent on a cloud model is refused, and the new chat is marked confidential |
| 12 | The project folder's plain-text copy (R4.6) | Any file tool, coding agent or model given the folder reads it | Confidential and restricted artifacts are not copied |
| 13 | Caches: `TurnStateCache` keeps canvases, notebook and decisions | A cached copy could bypass a reclassification | The gate runs after the cache on every turn, and `set_classification` rewrites the manifest, which the cache keys on |
| 14 | A chat that read confidential content, later switched to a cloud model | Its history (local replies quoting the artifact) would go out | `Conversation.confidential`; the turn moves here or stops; the in-turn gate stops it again as a backstop, before pipes and external agents too |

Not changed, and why:

- **Ligações and other connector tools** the model calls with text it wrote (an email, an MCP call) can carry what it read. They already go through R5.9's approval and risk rules (sending asks the person); tracking text through tool arguments is beyond this package.
- **A copy made before a reclassification** (a project folder copy, an export file, an existing card) stays where it is; only new reads are gated. Marking an artifact confidential does not reach back.
- **Hooks and the local API** run what the person configured; they are the person's own outputs.
- **The app's own window** has no host bridge, so an app there cannot call a model at all.
