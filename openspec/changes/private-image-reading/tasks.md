## 1. Chooser

- [x] 1.1 `chat/models/image_reader.rs`: `Eyes`, `choose`, `for_image`, `read_text` (OCR moved from `chat/commands.rs`), the two refusals (design D1–D4)
- [x] 1.2 Library OCR (`chat_add_documents`) and the recording's draft (`recorder::draft`) go through it, with the gate; the refusal is said once
- [x] 1.3 `connect::ask_text_gated`: no cloud backup model while Privado is on (design D5)

## 2. Window and strings

- [x] 2.1 List the refusals in `chat/route-reason.ts`; the library pages translate each error in their toast
- [x] 2.2 Translate the two sentences into pt (with "tu"), es, fr, de and ar

## 3. Tests

- [x] 3.1 Rust, over fake models: Privado refuses with none here and keeps a model here; confidential content likewise without Privado; public and internal content keep the cloud model; a cloud model listed as here by mistake is not used
- [x] 3.2 Rust, over fake cloud and local servers on both paths: Privado with none here sends nothing; Privado with a server here reads there only; a confidential image never reaches the cloud; a public one goes to the cloud model as before
- [x] 3.3 Webview: the refusals are translated

## 4. Checks

- [x] 4.1 Run the checks of CONTRIBUTING.md "Before you push", `LC_ALL=C scripts/generate-types.sh --check` and `openspec validate private-image-reading --strict`; check in the app with Privado on and no model here that adding an image shows the refusal and no request leaves
