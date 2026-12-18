## Context

- R5.7 (`decisor-core`) built the Decisor with three tiers behind `decide(state, questions)`. Its local tier takes an endpoint through the trait `LocalSource`; the app's source, `SidecarSource`, reads whatever chat model the R5.2 sidecar is serving and never starts one. It reads first-token log probabilities under a grammar (design D4 of R5.7).
- R5.8 (routing), R5.9 (approval risk) and R6.7 (the agent wizard) all build the tier with `SidecarSource`; none of them changes here.
- `llama-server` b13382 (pinned in `llama-release.json`) serves `POST /v1/systemone` (llama.cpp PR #29818, merged 2026-10-02). Request: `{state, questions: {id: {type: "choice", instructions, criteria: {option: description}}}}`. Reply: `answers[id].probabilities` maps each option to a probability that sums to 1, scaled by the temperatures stored in the GGUF. For laya the whole prompt must fit in one `--ubatch-size`; the prompt cache is off for decision models.
- Checked by hand on this PC with the pinned binary and `Laya-Q8_0.gguf`: the reply is as documented.
- `gpu::Owner::Decisor` already exists (R5.5 planned it); retrieval models already run on their own processor-only sidecars (`serve_retrieval`).

## Goals / Non-Goals

**Goals:** Laya as the local tier's first reader behind the same interface; R5.7's reader as the fallback; a per-computer setting; a hard guarantee that the local tier talks only to this computer; a measured comparison on a labelled test set.

**Non-Goals:** Kev-4B or lev in the app; `noul`/`score` questions; fine-tuning; starting a download on its own.

## Decisions

### D1. Catalogue: a Decision kind

`Kind::Decision` joins `Chat`, `Speech`, `Embedding`, `Reranker`. One entry, `laya-multilingual` ("Laya (Decisor)"), one file saved as `model.gguf`: `ggml-org/Laya-GGUF` `Laya-Q8_0.gguf` at revision `83d83a173ecc9a04c5360f3a051e82d498c19b69`, SHA-256 `ac6a51fd7a7907bc9dd61e85f7e6b989f57a635e2232a8f0345f5c51ca6cb3ea`, 449,397,728 bytes (read from the Hugging Face API, not from memory). Q8 rather than BF16 (844 MB): the report budgets 0.45 GB and the encoder is small enough that Q8 keeps the probabilities (the PR's worst difference was 8e-4 with its reference). Downloading it brings the runtime, as for the retrieval models. Layer 1 (`models`).

### D2. The Decisor's own server

A fourth sidecar in `LocalModels`, `decisor_sidecar` (a field, not a new static), in a new `sidecar::Mode::DECISION`: context 4,096, `--batch-size` and `--ubatch-size` 4,096 (laya evaluates the whole prompt in one micro-batch), registered with the card's manager as `Owner::Decisor` on `Wanted::Processor` (report 05 §6.4 and §8: Laya runs on the processor, beside any chat model, never taking the card).

It is never started by a decision waiting for it: approvals wait at most 400 ms for the Decisor, and loading takes longer. `local_models::decisor_server()` returns the server when it is ready; otherwise it starts it in the background (`tokio::spawn`) and returns `None`, so this decision uses the fallback and the next ones use Laya. A start that fails is not tried again for 10 minutes (kept in `LocalModels`, beside the sidecar). Nothing starts unless Laya is downloaded and this computer has `llama-server`. `shutdown` and deleting the model stop it, as for the other sidecars.

### D3. Reading `/v1/systemone`

New `decisor/systemone.rs`. One request per question (the Decisor already asks one at a time): `state` is the state's text, cut to its first 6,000 characters so the prompt fits the micro-batch (laya was trained at 1,024 tokens; the cut keeps what it reads best); `questions` holds one `choice` question keyed by the question id, with `instructions` = the question's English text and `criteria` mapping each option name to its description. The reply's `probabilities` are read by option name into the question's order; a missing option, a non-number or a status other than 200 makes the read unreliable and the tier gives no answer. The guess's reason names the model and the probability, as R5.7's does. The images of a state are not sent (Laya reads text only).

The endpoint carries which API it speaks: `LocalEndpoint { base_url, key, model, api: Api }`, `Api::Grammar` (R5.7) or `Api::SystemOne`. `LocalTier::read` picks the reader by `api`; the token-id cache is used only by the grammar reader.

### D4. Which reader: the setting "Modelo do Decisor"

The owner's rule (several valid behaviours: a default and a setting); the default comes from the measurement (D9). Per computer, stored in `models/device.json` beside the device and the profile choices (`Stored.decisor`), because the model is downloaded per computer:

| Setting | `SidecarSource` gives |
|---|---|
| Generative (default, D9) | the served chat model through R5.7's reader (R5.7's behaviour) |
| Laya | Laya's server when ready; else the served chat model through R5.7's reader (while Laya starts, or when it is not downloaded) |
| Off | nothing: the local tier is skipped; heuristics and, where the caller allows, the cloud remain |

`ThisComputer` carries the setting and whether Laya is downloaded; `chat_set_decisor_model` saves it. The advanced card "Decisor model" (Settings → Modelo, advanced, schema id `decisor-model`, a `Choice` of `laya`/`generative`/`off`) shows the three choices and, when Laya is not downloaded, says where to download it. Strings in five languages.

### D5. Never the cloud (Privado, #135)

The local tier SHALL send nothing off this computer. `LocalTier::guess` refuses an endpoint whose host is not a loopback address (`127.0.0.0/8`, `::1`, `localhost`) before any request; both app sources only ever give `127.0.0.1`. This holds whatever the setting and whether Privado is on; the cloud tier stays the caller's choice (R5.8 passes none with Privado on). A test runs the tier against a non-loopback address and checks that nothing is sent, and another checks that with Privado on the router's Decisors have no cloud tier while the local tier is Laya.

### D6. Same questions, calibration and log

The questions are the existing `Choice` types; Laya reads their English text and option descriptions. Laya's answers come back as `Tier::Local` and go through the same calibration (`local/<n>` temperature, per-question bias) and the same log. Trade-off: when the setting changes, the fitted local calibration was learnt from the other reader. Accepted: one reader answers almost all the time for a given setting, and the calibration refits from every new label; a separate key per reader can come with more labels.

### D7. Kev-4B: measured, not shipped

Kev-4B is Apache-2.0 and runs on the same endpoint, but its card says English only, it is 3.03 GB at Q4_K_M, and the canon puts it on the "doubts" path after Laya. It is measured on the same test set (D8) for the record; adding it as a tier is a later package if the numbers justify it.

### D8. Test set and measurement

`decisor/testset.json`: labelled states for the app's questions (`mode`, `escalate`, `sensitive`, `action_risk`), mostly European Portuguese, some English, each with the option its author expects. The labels are the author's judgement, not a user's. A normal test checks the set is well formed (every question known, every label an option). An `#[ignore]` test, `measure_local_readers`, runs the model tier alone (no heuristics) against the servers named by environment variables, and prints per question: accuracy, agreement between the readers, and latency p50/p95. Results and the load on the PC during the run go to `docs/modelos-locais-medicoes.md`.

### D9. What the measurement found, and the default (2026-12-17)

On the 72 labelled states, with a request timeout long enough that a busy computer slows the readers without dropping answers: R5.7's reader on Qwen3.5-4B got **64** right (p50 5.2 s), Laya **42** (p50 0.5 s). A cascade (Laya alone when its top probability reaches a threshold, else R5.7's reader; personal-data questions always to R5.7's reader, an unsure answer there counted as personal) got 58 at 0.50 (Laya alone on 28 of 72), 59 at 0.60 (19), 63 at 0.75 and 0.90 (6 and 1). No threshold reaches R5.7's reader alone, and where the cascade is close Laya handles almost nothing, so it saves no time (p50 5.4 s). An earlier run with the app's 10 s timeout on a busier computer gave R5.7 only 53 because of timeouts; that number measured the load, not the reader.

So the **default is the local chat model** (R5.7's reader), and Laya is the advanced choice "faster, less accurate". The table in D4 still holds for the Laya choice; with the default, Laya is never started. The cascade is not shipped. Kev-4B (54 of 72 in an earlier run, English only, 3 GB) is a follow-up.

## Approval and sandbox

The Decisor still runs no command, reads no file and lets no model act: it returns probabilities. Its server is a `llama-server` on 127.0.0.1 with a random port and a key per start (R5.2). The risk answer can only add an approval card (R5.9).

## Platforms

The same `llama-server` binary on Linux, macOS and Windows, on the processor; the loopback check is the same everywhere.

## Risks / Trade-offs

- [Laya's zero-shot quality on the app's own questions] → measured (D8, D9): lower than R5.7's reader, so it is an advanced choice, not the default.
- [Another ~0.5 GB of RAM while the app runs] → only once Laya is downloaded and chosen; measured.
- [The first decisions after start use the fallback] → by design (D2), so no caller waits.
- [State cut at 6,000 characters] → the routing questions read the message; a longer one is hard anyway and the heuristic marks it Inteligente first.

## Migration Plan

None (no users; the stored file gains a field with a default).
