## Why

Roadmap phase **R5 (Modelos)**, package R5.10, from report 09 §14 (R5 row: "`classification` decide que perfis podem ler um artefacto; capacidade `model` das aplicações, com perfil Rápido") and §11.2 (the app bridge's `model` capability), with §6.1 ("um artefacto confidencial só pode ser enviado a modelos em Privado") and §6.6 ("Artefactos `confidential` não saem para modelos na cloud"). Every artifact's envelope (R1.6) already has `classification` (`public`, `internal`, `confidential`, `restricted`), but nothing reads it: a confidential artifact reaches whatever model the chat uses, through the chat's canvases in the prompt, a `#` mention, project search, the notebook, "Improve with AI", or a tool result. Mini apps have no way to ask a model at all.

## What Changes

- **Classification decides who reads an artifact.** `public` and `internal` content may go to any model; `confidential` and `restricted` content only to a model on this computer (the "Privado (no computador)" kind of model).
- **One gate.** Artifact content becomes model input only through one gate in `chat/models/`, built for the model that will read it with the same "runs on this computer" test R5.8's Privado rule uses. Every path asks the gate: the chat's canvases, `#` mentions, the project notebook and decision log in a project chat's prompt, `search_project`, `search_chats` and `read_chat` results, notebook consolidation and chat cards, "Improve with AI", the turn's backup model, and the mini-app bridge.
- **A turn that needs a confidential artifact runs on this computer.** Before the turn, a classification step looks at what the turn would read; if that holds confidential content and the model is in the cloud, the turn moves to the nearest model on this computer (R5.8's rungs), and the reply's route pill says why. With no model here, the artifact is left out and the chat says so in one sentence. A chat whose history already holds confidential text (a confidential canvas of the chat, or content a local model read) stops instead, with one sentence, because its history cannot be left out.
- **`#` mentions travel by reference.** Mentioning an artifact puts a reference in the message, and the gate fills it in for each request, so the stored chat never holds a confidential artifact's text and a later cloud request leaves it out.
- **Confidential chats.** A chat that read confidential content is marked; it keeps no card for its project, and project search, chat search and `read_chat` leave it out for a cloud model.
- **Default and where it is set.** New artifacts are `internal` (the envelope's default, report 09 §6.1). Per the owner's rule, an advanced setting in Privacy & permissions, "Classification of new artifacts", lets the person pick another default. The artifact panel's menu and the gallery card's menu set an artifact's classification; confidential and restricted artifacts show a small badge.
- **The `model` capability for mini apps.** An app made with `capabilities: ["model"]` may ask for text through the host message bridge (JSON-RPC `sampling/createMessage` over `postMessage`), on Rápido only, subject to its own classification (a confidential app gets a model on this computer or none). The person approves it the first time; the grant is tied to the app's version. The iframe's `sandbox` and CSP do not change. An app that also asks for a Ligação is refused: `model` with `connections` needs advanced mode (decision B13), which R6.10 builds.
- Strings in five languages; CSS on tokens.

## Capabilities

### New Capabilities

- `artifacts/classification`: what each classification lets models read, the gate, the turn's move to a local model or its sentence, mentions by reference, confidential chats, the default and where it is changed.

### Modified Capabilities

- `artifacts/app-sandbox`: the `model` capability and the host bridge.

## Impact

- New `src-tauri/src/chat/models/artifact_gate.rs` (layer 1); `decisor/routing.rs` shares its "stay on this computer" search; `turn/engine/routing.rs` gains the classification step; `turn/engine/steps.rs` expands mentions; `state_cache.rs`, `prompt.rs`, `notebook.rs`, `cards.rs`, `builtins/recall.rs`, `builtins/insight.rs`, `project_search.rs`, `writing_commands.rs` ask the gate.
- `cortex-store`: `Create.classification`, `ArtifactStore::set_classification` and `grant_capability`; `Conversation.confidential` and its summary; `RouteReason::Confidential`.
- `chat/models/privacy.rs`: `PrivacySettings.default_classification`; one advanced setting in the schema.
- Three commands in `canvases_commands.rs` (25 in that permission): set an artifact's classification, an app's model call, the app's grant. `chat_improve_text` takes the artifact id.
- Webview: `canvas/app-bridge.ts` (new), the panel and gallery menus, the composer's mention, settings.
- No new dependency, no network call to anything the person did not set up.

## Out of scope

- `connections`, `storage`, `network`, `files`, `artifacts` and `message` capabilities, MCP Apps' full protocol (R6.10).
- Organisation policies per type and export or sharing limits by classification (report 09 §6.6; later, with the Hub).
- The app in its own window has no host page, so `model` is available only where the app runs inside Cortex's window (panel, canvas, outputs).
- External coding agents (ACP/CLI back ends) do not read artifacts; nothing changes there.
- No data migration: artifacts already stored keep the classification they have (`internal`).
