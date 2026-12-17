## 1. Chooser

- [x] 1.1 `chat/models/image_reader.rs`: `Eyes`, `choose`, `for_image`, `read_text` (OCR moved from `chat/commands.rs`), the two refusals (design D1–D4)
- [x] 1.2 Library OCR (`chat_add_documents`) and the recording's draft (`recorder::draft`) go through it, with the gate; the refusal is said once
- [x] 1.3 `connect::ask_text_gated`: no cloud backup model while Privado is on (design D5)

- [x] 1.4 `connect::errand` for every errand outside a turn; background ones skip quietly; cards, preview, API server, weekly evals and the Reviewer follow it (design D6)

- [x] 1.5 `connect::for_run` for scheduled tasks, Telegram, the command line and another agent's message (design D7)
- [x] 1.6 `connect::refuses_turn` in the engine, and the turn's backup model kept here (design D8)

## 2. Window and strings

- [x] 2.1 List the refusals in `chat/route-reason.ts`; the library pages translate each error in their toast
- [x] 2.1b The error card for a refused chat message, with "Use the local model" and "Turn off Private"
- [x] 2.2 Translate the new sentences and buttons into pt (with "tu"), es, fr, de and ar

## 3. Tests

- [x] 3.1 Rust, over fake models: Privado refuses with none here and keeps a model here; confidential content likewise without Privado; public and internal content keep the cloud model; a cloud model listed as here by mistake is not used
- [x] 3.2 Rust, over fake cloud and local servers on both paths: Privado with none here sends nothing; Privado with a server here reads there only; a confidential image never reaches the cloud; a public one goes to the cloud model as before
- [x] 3.3 Webview: the refusals are translated
- [x] 3.5 Rust: with Privado on a turn on a cloud model picked by name is refused and its model gets no request; a model here answers; without Privado unchanged; a run nobody watches never reaches a fake cloud server
- [x] 3.4 Rust: every source file that asks a model is listed with why it stays here; `errand` over fake rungs; with Privado on, `ask_text` never reaches a fake cloud server and reaches the fake server here

## 4. Checks

- [x] 4.1 Run the checks of CONTRIBUTING.md "Before you push", `LC_ALL=C scripts/generate-types.sh --check` and `openspec validate private-image-reading --strict`; check in the app with Privado on and no model here that adding an image shows the refusal and no request leaves
