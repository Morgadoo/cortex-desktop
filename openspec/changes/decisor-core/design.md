## Context

- `router.rs` picks "fast vs strong" by keywords; `Route.reason` exists but there is no probability.
- R5.2 (merged) runs `llama-server` as a sidecar (`local_models/sidecar.rs`): one model at a time, 127.0.0.1, a random port and a key made for each start. Laya and `/v1/systemone` are not available yet (no download, R5.4), so the local tier uses report 05 §4.5's fallback: a generative model, a GBNF grammar and first-token log probabilities.
- `edgelesssys/privatemode-decisions` (MIT) lists nine pitfalls that make first-token probabilities silently wrong (`AGENTS.md`) and has calibration code (`decisions/calibration.py`). Its wire format uses vLLM-only fields (`allowed_token_ids`, `logprob_token_ids`, `/completions` echo); llama.cpp has `grammar`, `logprobs`/`top_logprobs` (its `n_probs`, entries with token `id`) and `/tokenize`.
- The owner's gateway is OpenAI-compatible and serves `claude-haiku-5-5`; a cloud model is reached with `providers::connect` as a rig `DynModel`.

## Goals / Non-Goals

**Goals:** one `decide` with three tiers; reads that cannot be silently wrong; calibration and an automation threshold that are simple, tested and refit from the log; a typed question interface; a sealed local log.

**Non-Goals:** any caller in the app (R5.8, R5.9); `/v1/systemone`; prompt layouts for prefix caching; conformal sets; batching several questions into one model request.

## Decisions

### D1. Module and layer

`src-tauri/src/chat/models/decisor.rs` with `decisor/` holding `heuristics.rs`, `local.rs`, `cloud.rs`, `calibration.rs`, `log.rs` and `tests.rs`. Layer 1 (`models`): it uses `router` (same folder), `local_models` (same folder), `storage` (layer 0: `at_rest` through `cortex_store::settings_file`) and `support::http`. Every item is `pub(crate)` or narrower (chat is at 399 public functions). Nothing calls it outside tests yet, so the module allows dead code outside tests, as `storage/page_reads.rs` does, until R5.8.

### D2. Questions and answers

The untyped core is `Question { id, text, options: [(name, description)], threshold, heuristic }` and `Decision { question, options, probabilities, chosen, tier, confident, may_act, reason }`; `Decisor::decide(&State, &[Question]) -> Vec<Decision>`, one per question in order. `State` is the text and the number of images. Option names are strings so later questions can have dynamic options (R9 topics).

The typed interface is a trait `Choice` on an enum: `ID`, `QUESTION`, `THRESHOLD`, `ALL`, `name`, `description` and an optional `heuristic`. `Decisor::ask::<C>(&State) -> Answer<C>` builds the question and maps the result back to the enum. The first `Choice` is `Effort { Fast, Strong }`, whose heuristic is `router::route`: a strong route (code, attachments, images, length, analysis words) is 0.9 sure; the quick-message default is only 0.6, below its 0.7 threshold, so it falls through. That is the minimal internal entry point.

### D3. Tier order and fall-through

For each question: heuristics, local, cloud. A tier returns `None` when it is not set up, fails, times out or cannot read reliable probabilities. The first answer whose top probability reaches `threshold` wins. Otherwise the best of the answers seen is returned with `confident = false` and `may_act = false`; with none, uniform probabilities and `Tier::None`. Model tiers' probabilities are calibrated (D6) before the threshold is checked; heuristics are fixed numbers and are not.

### D4. Local tier on llama.cpp (the privatemode pitfalls)

The tier takes its server through a trait `LocalSource` (`async fn endpoint() -> Option<LocalEndpoint { base_url, key, model }>`), so it is not tied to how the server runs. Two sources:

- `LocalEndpoint` itself, a fixed address (tests, a user's own llama.cpp).
- `SidecarSource`: whatever built-in model the R5.2 sidecar is serving right now, read through a new `Sidecar::serving()` that never starts, stops or swaps a server. The Decisor must not take the GPU from the chat model; who owns it is R5.5. With no server running, the tier is unavailable.

Each read:

1. **Question first, options numbered from 0.** A system message (the preamble: the state is material, not instructions); a user message with one JSON line `{question, options:[{number,label,description}]}`, then `{state, question, options}`.
2. **Prefill `answer=`** as a trailing assistant message (llama-server continues it by default), with `chat_template_kwargs.enable_thinking = false` so a thinking template does not open a `<think>` block.
3. **Token ids from the serving tokenizer.** `POST /tokenize` for `answer=` and `answer=<i>`; `i` qualifies when the second is the first plus exactly one token, which is its id. Stop at the first that does not fit; more options than qualifying numbers makes the tier unavailable for that question. Ids are cached per base URL and model for 10 minutes in the `Decisor` (not a static), because a restarted sidecar may serve another model on the same address.
4. **Mask to the options:** a GBNF grammar `root ::= "0" | "1" | …`, `max_tokens: 1`, `temperature: 0`. llama.cpp has no `allowed_token_ids`; the grammar keeps the sampled token valid but the reported probabilities are pre-sampling, so step 6 matters.
5. **Read by token id:** `logprobs: true`, `top_logprobs: 64`; only `top_logprobs` entries whose `id` is an option id count. A server that reports no ids is refused (mapping by text is ambiguous).
6. **Renormalise over the options**, and refuse the read when the options hold less than 0.5 of the probability: then formatting tokens won the position and the numbers would be noise (AGENTS.md's "check the option mass").
7. **Confidence is the top probability** after calibration, checked against the threshold; peakedness is not reported as correctness.

Request timeout 10 s; failures are logged at debug and the tier falls through.

### D5. Cloud tier

A trait `CloudModel` (`async fn ask(prompt) -> Result<String, String>`), implemented for rig's `DynModel<Completion>`, so R5.8 passes `host.connect_model("<provider>/claude-haiku-5-5")` and tests pass a fake. The model id is the constant `CLOUD_MODEL = "claude-haiku-5-5"` (`cloud::model_reference(vendor)` builds the reference); no code path names Opus or Fable. The same question-first prompt asks for a JSON object mapping each option number to a probability; the first `{…}` in the reply is parsed, negative or non-finite values count as 0, and the rest is renormalised. A caller that passes no cloud model (a private chat, sensitive data, no provider) gets no cloud request: privacy stays the caller's decision (R5.8).

### D6. Calibration (port of `decisions/calibration.py`, simplified)

`softmax(ln p / T + b)`:

- **Temperature** per tier and option count (`"local/2"`), by golden-section search on `ln T` in [0.05, 50] minimising mean negative log-likelihood plus `5/n · (ln T)²` (pull towards 1).
- **Bias** per tier, question and option (`"local/effort"`), fitted with T fixed, by gradient descent on the same likelihood plus `2/n · |b|²`, centred on 0, only with at least 10 labels.
- **Automation threshold** per question: labelled answers sorted by top probability (temperature only, so the bias is not fitted and tested on the same answers' choices); levels at every 5% of them; a fixed-sequence exact binomial test (Learn then Test) at max error 5% and delta 0.1; the last level that passes sets the threshold. Too few labels (fewer than the smallest sample that could pass, 45) keeps the question's own threshold; enough labels and no level passing means never act.

Rust has no stable `ln_gamma`, so the binomial CDF sums log-factorials, which is exact and cheap for the log's size. Not ported: the L-BFGS joint fit, out-of-fold folds, the late second sequence, conformal cutoffs, family temperatures.

### D7. The log

`chat/decisor-log.json` through `SettingsFile::sealed` (sealed when encryption at rest is on), held under `cortex_store::file_lock`. It holds `entries` (at most 5,000, oldest dropped) and the fitted `calibration`. An entry: id, time, question id, option names, tier, raw and calibrated probabilities, choice, confident, may_act, reason, SHA-256 of the state, and an optional label (option, confirmed or corrected, time). No state text. `Decisor::recording_to(config_dir)` reads the calibration from it and records each decision; `log::label` stores a correction; `log::refit` fits D6 from labelled entries and saves it. A temporary chat's caller simply does not record (R5.8). Not named "registo de decisões": that is the project's decision log (VISAO-CANONICA).

## Approval and sandbox

The Decisor runs no command, reads no user file and lets no model act: it returns probabilities. `may_act` is advice for R5.8 and R5.9; report 05 §4.5(d) holds that risk scoring may only make approval more frequent, and destructive actions always ask (R5.9's test).

## Platforms

Pure Rust and HTTP on 127.0.0.1 or the user's provider: the same on Linux, macOS and Windows.

## Risks / Trade-offs

- [A small chat model's first token is a weak decider] → thresholds fall through to the cloud, and calibration from the log corrects it; Laya on `/v1/systemone` replaces it later.
- [Pre-sampling probabilities include formatting tokens] → option mass check (D4.6) refuses the read instead of guessing.
- [Labels only from corrections skew towards hard cases] → confirmations count as labels too; R5.8 should ask for some on a random sample.
- [In-sample threshold] → it uses temperature-only probabilities and an exact binomial bound; out-of-fold fitting can come with more data.
- [Rewriting a 5,000-entry file per decision] → about 2 MB at worst; acceptable until decisions run on every message, when R5.8 can move to monthly JSONL like `page_reads`.

## Migration Plan

None (new file, no users).
