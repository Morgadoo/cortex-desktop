## Context

A turn's model goes through R5.8's `enforce` (Automático and Privado) and R5.10's `artifact_gate`. Two errands send images without a turn: `chat_add_documents` read an image's text with `providers.default_model` (or the first model listed), and `chat_record_draft` sent the recording's screenshots to the model the dialog passed. `connect::ask_text` then tried the backup model on failure, wherever it runs.

## Goals / Non-Goals

**Goals:** with Privado on or a confidential source, no image reaches a cloud model on these paths; a model here that reads images is used when there is one; a clear refusal otherwise; unchanged behaviour when the cloud is allowed.

**Non-Goals:** turns on a model the person chose by name; Tika or Docling servers.

## Decisions

### D1. One chooser in the models layer
`chat/models/image_reader.rs` (layer `models`, below `commands` and beside `multimedia`) holds `choose(eyes, class)`, over a small `Eyes` trait (Privado, the asked model, the models here that read images, "runs here") so tests use fake models; `for_image` builds it for the app and returns the model with an `artifact_gate::Gate` that has passed the image. OCR moves here from `chat/commands.rs` as `read_text` (it builds its message with rig directly, so the models layer does not reach into `turn`).

### D2. What "reads images" means here
A built-in model counts when its folder holds `mmproj.gguf` (Equilibrado's projector, R5.4). A local server's model counts, since a server does not say which of its models see; if it cannot, the request fails with "it needs a model that can see images", still on this computer. The asked model is kept when it is one of these.

### D3. The classification of an image
The images these errands read have no classification of their own (a file the person picks, their own screen). They take the one new artifacts get (`privacy.default_classification`, `internal` unless the person chose otherwise under the existing advanced setting "Classification of new artifacts"). So a person who makes new content confidential by default also keeps these images here. No new setting: the existing one is the alternative to the default (owner rule).

### D4. Refusal
Two sentences, one for Privado (it says to download Equilibrado's model or turn off Privado) and one for a confidential image (download Equilibrado's model). Library import says it once, first, without a file name, for all the images of one pick; the window translates it from the list in `chat/route-reason.ts`.

### D5. Backup model
`ask_text_gated` skips a backup model that is not here while Privado is on, for every errand; the gate already keeps it here after confidential content.

### D6. Every errand under Privado
`connect::errand` (layer `models`) is the one rule: without Privado the reference as before; with Privado a model here stays, a model elsewhere (or a profile with no model here) gives way to the model here nearest to Rápido over R5.8's rungs (`stay_here`), and with none the errand gets `PRIVATE_ERRAND`. `ask_text_gated` applies it, so every errand that asks through it follows; the errands that connect themselves (chat cards and the notebook, the instructions preview, the API server, the weekly evals) call it first; the Reviewer is kept to a model here. Background errands (a title, follow-ups, autocomplete, cards, memory extraction) skip quietly on it (`connect::skipped`): a missing title is not worth an error. Errands the person asked for show the sentence, translated. A test lists every source file that asks a model, with why it stays here, and fails on a new one.

## Risks / Trade-offs

- A local server model that cannot see is tried before a built-in one that can when it is the asked model. Accepted: the person chose it, and nothing leaves the computer.
- Linux, macOS and Windows behave the same: the choice has no platform code.
