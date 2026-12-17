# Tasks: artifact-classification-policy

## 1. Classification in the store and the gate

- [ ] 1.1 `Classification::stays_here` in `cortex-artifacts` (D1); `Create.classification`, `ArtifactStore::set_classification` and `grant_capability` in `cortex-store`, with tests
- [ ] 1.2 `chat/models/artifact_gate.rs`: `Reader`, `Gate` (`for_model`, `admits`, `pass`, `chat`, `sentence`, `read_confidential`) (D2), with tests
- [ ] 1.3 `decisor/routing.rs`: `stay_here` shared by `enforce` and the classification step; `RouteReason::Confidential` in `cortex-store` (D3)

## 2. Turns

- [ ] 2.1 `turn/engine/routing.rs::classification_route` after `profile_route`: what the turn reads, move to a local rung, or the left-out note, or the stop sentence (D3)
- [ ] 2.2 The turn's gate: canvases in the prompt, the notebook and decisions in a project chat's prompt, mentions expanded in `prepare_request` (D4), the backup model checked; `Conversation.confidential` set from the gate (D6)
- [ ] 2.3 Tool results: the engine sets `_model`; `search_project`, `search_chats` and `read_chat` leave out what the gate refuses (D5)
- [ ] 2.4 Outside turns: notebook consolidation's model, no card for a confidential chat, `chat_improve_text` with the artifact id, `ask_text`'s backup retry (D5)
- [ ] 2.5 Table-driven test over every path with a fake cloud model and a fake local model: a confidential artifact never reaches the cloud, does reach the local model, and a public one is unchanged

## 3. Default and the person's control

- [ ] 3.1 `PrivacySettings.default_classification` and the advanced setting "Classification of new artifacts" in the schema and the Privacy section; new artifacts take it (D6b)
- [ ] 3.2 `chat_set_artifact_classification`; `Canvas` and `GalleryItem` carry the classification
- [ ] 3.3 Panel and gallery menus "Classification ▸", the badge; the composer's mention by reference; CSS on tokens

## 4. Mini-app `model` capability

- [ ] 4.1 `canvas` tool accepts `capabilities: ["model"]` for apps; guidance shows the bridge call (D7)
- [ ] 4.2 `chat_app_model` and `chat_app_grant`: declared, granted for the head, B13 refusal, Rápido only, the app's classification through the gate, limits; tests: denied without approval, Rápido only, classification enforced
- [ ] 4.3 `canvas/app-bridge.ts`: frames registered by `appFrame`, `sampling/createMessage`, the approval dialog, replies; test

## 5. Strings, docs, review and checks

- [ ] 5.1 Strings: `node scripts/ui-strings.mjs` and translations in pt (tu), es, fr, de, ar
- [ ] 5.2 Security review: look for any path around the gate (caches, cards, the notebook, search snippets, exports); write "Revisão de segurança" in the design and fix what it finds
- [ ] 5.3 `docs/architecture.md`, track.md and the plan row R5.10 in progress
- [ ] 5.4 Try it in the app: mark an artifact confidential, ask about it on a cloud model, see the sentence and that the content was not sent; a local model answering if one fits
- [ ] 5.5 Run the checks of CONTRIBUTING.md "Before you push" and `bash scripts/openspec.sh validate artifact-classification-policy --strict`
