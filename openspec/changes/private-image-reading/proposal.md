## Why

Roadmap phase **R5** (models), a fix to R5.8 (`models/automatic`, report 05 §8: with Privado nothing goes to the cloud) and R5.10 (`artifacts/classification`, report 09 §6.1: confidential content reaches only a model on this computer). An analysis found that two errands send images to a model outside a turn without either rule: the text of a photo or scan added to a library (OCR) took the default model, and a recording turned into a skill took the model the dialog named. Either may be a cloud model while Privado is on, and the backup model of an errand could take over in the cloud too.

## What Changes

- One module, `chat/models/image_reader.rs`, chooses the model for an image read outside a turn. With Privado on, or when the content's classification stays on this computer, it takes only a model here that reads images (a built-in model with its vision projector, or a local server's model); with none, the errand is refused in one translated sentence that says to download the Equilibrado model in Definições → Modelo (or to turn off Privado). It never falls back to the cloud. Otherwise the asked model reads the image, as before.
- Library OCR and the recording's skill draft both go through it, with the R5.10 gate passed for the image so a backup model may take over only where the image may go.
- Every errand outside a turn follows Privado (`connect::errand`): titles, follow-ups, autocomplete, chat cards and the notebook, memory extraction, agent routing, drafts, rewrites, translations, search answers, the instructions preview, the API server and the weekly evals. With Privado on a cloud model gives way to the model here nearest to Rápido; with none, a background errand is skipped quietly and one the person asked for says so in one translated sentence. The backup model and the Reviewer are never a cloud model while Privado is on. A test lists every place in the code that asks a model and why it stays here.
- Runs nobody watches (scheduled tasks, Telegram, the command line, another agent's message) use the model here nearest to Equilibrado with Privado on, or stop with a clear status; never the cloud.
- With Privado on, a chat message to a cloud model picked by name is refused before sending, with "Usar o modelo local" and "Desligar o Privado". No setting bypasses it.
- The window lists the two refusals so they are translated; the library pages translate each error in their toast.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `models/automatic`: new requirements for images read outside a turn, an errand's backup model, the classification of such images, and every errand under Privado.

## Impact

- Rust: new `chat/models/image_reader.rs` and its tests; `models/connect.rs` (`errand`) and its tests; `turn/engine/cards.rs`, `turn/engine/handlers/review.rs`, `commands/conversations_commands.rs`, `commands/knowledge_commands.rs`, `integrations/api_server/mod.rs`, `automation/tasks/scheduler.rs`; `chat/commands.rs` loses `ocr`; `commands/libraries_commands.rs`; `multimedia/recorder.rs`; `models/connect.rs`.
- Webview: `chat/route-reason.ts` and its test; `pages/libraries.ts`, `pages/project-files.ts`.
- Six new strings in five languages. No new setting, no new network call, no stored data.

## Out of scope

- A Tika or Docling server the person set up for documents: not a model, and the person chose its address.
