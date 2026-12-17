## Why

Roadmap phase **R5** (models), a fix to R5.8 (`models/automatic`, report 05 §8: with Privado nothing goes to the cloud) and R5.10 (`artifacts/classification`, report 09 §6.1: confidential content reaches only a model on this computer). An analysis found that two errands send images to a model outside a turn without either rule: the text of a photo or scan added to a library (OCR) took the default model, and a recording turned into a skill took the model the dialog named. Either may be a cloud model while Privado is on, and the backup model of an errand could take over in the cloud too.

## What Changes

- One module, `chat/models/image_reader.rs`, chooses the model for an image read outside a turn. With Privado on, or when the content's classification stays on this computer, it takes only a model here that reads images (a built-in model with its vision projector, or a local server's model); with none, the errand is refused in one translated sentence that says to download the Equilibrado model in Definições → Modelo (or to turn off Privado). It never falls back to the cloud. Otherwise the asked model reads the image, as before.
- Library OCR and the recording's skill draft both go through it, with the R5.10 gate passed for the image so a backup model may take over only where the image may go.
- An errand's backup model is never a cloud model while Privado is on (`connect::ask_text_gated`), for every errand.
- The window lists the two refusals so they are translated; the library pages translate each error in their toast.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `models/automatic`: a new requirement, "An image read outside a turn follows the same privacy rules".

## Impact

- Rust: new `chat/models/image_reader.rs` and its tests; `chat/commands.rs` loses `ocr`; `commands/libraries_commands.rs`; `multimedia/recorder.rs`; `models/connect.rs`.
- Webview: `chat/route-reason.ts` and its test; `pages/libraries.ts`, `pages/project-files.ts`.
- Two new strings in five languages. No new setting, no new network call, no stored data.

## Out of scope

- A Tika or Docling server the person set up for documents: not a model, and the person chose its address.
- Text-only errands (titles, follow-ups, drafts of agents and workflows) on a concrete cloud default model while Privado is on: they carry no image or document; their backup model is now kept here.
- An explicit cloud model chosen for a chat turn: the turn's own rules apply (`models/automatic`, "An explicit choice is not routed").
