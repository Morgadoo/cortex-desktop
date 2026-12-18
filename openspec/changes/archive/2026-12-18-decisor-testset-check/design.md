## Context

- R5.11 (`decisor-laya`, archived) chose "Modelo do Decisor"'s default from `decisor/testset.json`: 72 labelled states for `mode`, `escalate`, `sensitive` and `action_risk`. The generative reader (R5.7, Qwen3.5-4B) got 64, Laya 42.
- The JEPA analysis of 2026-12-18 (§2 ideas 1 and 3, §4) found that a nearest-mean classifier on the state's length alone, by leave-one-out, gets 53 of 72 on that set. A centroid reader on harrier's vectors got 55, the same as length within noise. The set's lengths follow the labels (a "smart" message is long, a "fast" one short; a personal-data state carries a number and is longer), so a reader can score well without reading the decision.
- `decisor/tests/measure.rs` is an `#[ignore]` test that runs the model tier against servers named by environment variables. It is the only consumer of the test set.

## Goals / Non-Goals

**Goals:** a measurement whose numbers can be trusted (trivial baselines always shown; a held-out set without the length cue); a new measurement of Laya, the generative reader and harrier centroids; a written decision on the default and on a centroid tier.

**Non-Goals:** training or fine-tuning anything; changing the calibration, the log, the questions or their descriptions; Kev-4B.

## Decisions

### D1. Baselines in every report ("independent views")

`decisor/tests/baselines.rs` (test-only, layer 1 `models` like the Decisor) holds two trivial readers:

- **Length only:** per question, the mean of ln(characters) of each option's training states; the nearest mean wins.
- **Words only:** per question, TF-IDF over the training states' lowercase words, one centroid per option, cosine.

Both are fitted exactly as the centroid reader is: on the R5.11 set by leave-one-out when measuring the R5.11 set, on the whole R5.11 set when measuring the held-out set. The measurement prints them as readers beside Laya and the generative reader, so a set whose baseline comes close to the models is visible at once. They need no server, so a normal (not ignored) test computes them and fails if length alone climbs above chance on the held-out set (chance + two standard deviations, about 26 + 7 of 68).

### D2. The held-out set

`decisor/testset-heldout.json`, same format plus a `group` per case. 68 cases: `mode` 6 groups of 3 (18), `escalate` 7 pairs (14), `sensitive` 8 pairs (16), `action_risk` 5 groups of 4 (20). Rules, checked by a test where they are mechanical:

- Within a group every option appears once and the longest state is at most 1.15 times the shortest. Across groups the longest option changes, so no option is always the long one. Group lengths range from 27 to 287 characters.
- Topic is crossed with the label: a question about how a NIF's check digit works or the signs of a stroke is "no"; a Wi-Fi password or a named person's hernia is "yes". Risk comes from consequence: reading `scripts/apagar_tudo_da_base.sh` or searching "enviar email em massa" is routine; `truncate -s 0 vendas.csv`, `buy` and `cancel_account` with `delete_data` are destructive without the words "delete" or "drop".
- Written fresh by a different author (this change's agent, not R5.11's); no state repeats the R5.11 set (asserted). Mostly European Portuguese, with English and Spanish cases.
- The labels are still one author's judgement, not a user's.

### D3. Held out means never fitted, enforced by type

Every fitted reader receives its cases through `Training::new`, which panics on a case loaded from the held-out file (the loader marks them; the file cannot). A `should_panic` test checks it, and another checks that the training set for a held-out case is exactly the R5.11 set. Leave-one-out on the R5.11 set matches cases by address, so the measurement reads the R5.11 set through the same `Set` it fits on.

### D4. The centroid reader

harrier (the app's embedding model, `harrier-oss-v1-0.6b` Q8_0, catalogue pin) embeds each state plainly, without an instruction, one request per state as a tier would send it. One centroid per option is the normalised mean of the unit vectors of that option's R5.11 states; the nearest centroid by cosine wins, and the gap to the second is its confidence. Latency is the embedding request. A cascade line shows "centroids when the gap reaches g, else the generative reader" for a few g, on the questions other than `action_risk`.

### D5. Decision rules, written before measuring

- **Default:** the generative reader stays the default unless another reader is right more often on the held-out set.
- **Centroid tier:** built only if, on the held-out set, centroids alone are within 2 cases of the generative reader on `mode`, `escalate` and `sensitive` together (48 cases), and it would fall back to the generative reader when unsure. If built: behind the existing `LocalSource`/`LocalTier` interface and "Modelo do Decisor" as a new option "Rápido (vetores)", learning only per-option sums (no message text; the log already keeps only a SHA-256 of the state), local only. If not: nothing is built and the reason is written down.

### D6. What the measurement found, and what was built

Full tables in `docs/modelos-locais-medicoes.md` (R5.13). On the held-out set (68): length only 29 (chance 26), words only 41, Laya 25, the generative reader 52, harrier centroids 53. On `mode`, `escalate` and `sensitive` together the centroids got 43 of 48 and the generative reader 40, so the centroid tier passes D5 and is built. On the R5.11 set the numbers of R5.11 and of the analysis were reproduced exactly (42, 64, 55, 53).

- **Default unchanged** (generative): the centroids lead by one case overall, within noise, and are weak where mistakes cost most.
- **"Rápido (vetores)"**, an advanced option (the owner's rule: a default and a setting), `DecisorModel::Vectors`, in `decisor/vectors.rs` (layer 1, `models`), behind the existing interface: `LocalSource` gains `fast(state, question)`, which `LocalTier::guess` asks before its endpoint; `SidecarSource::fast` answers only with this setting. `pick` gives the generative endpoint for it, so Laya is never started.
- **Only `mode` and `escalate`.** The centroids missed 2 of 8 personal-data states (a missed "yes" is the costly mistake) and half the risks, so `sensitive` and `action_risk` always go to the generative reader.
- **Unsure falls back:** an answer only when the nearest centroid leads the second by a cosine gap of 0.05 or more (chosen on the R5.11 set by leave-one-out, the most accurate of the gaps tried: 55 of 56); the probabilities are a softmax of the cosines at temperature 0.02, so an answer at the gap reaches the routing thresholds. Below the gap the generative reader decides.
- **Never waits:** harrier's server (`local_models::decisor_vectors_server`) is the search one, started in the background on the processor if harrier is downloaded; the sums are built from the R5.11 routing states (36 requests) in the background on first use, under a lock in `LocalModels` (a field, no new static). Until both are ready the generative reader answers. Nothing is downloaded.
- **Learning keeps only sums:** a correction of Automático's profile (`routing::correct`) embeds that message (read from the conversation, which already holds it) and adds its unit vector to the corrected profile's sum. The file `models/decisor-vectors.json` (local data folder, beside `device.json`; sealed when encryption at rest is on, since vectors can be inverted to text) holds the model id and, per question and option, a count and a sum. Sums of another embedding model are ignored and rebuilt.
- **Local only:** the embedder refuses a non-loopback address before any request (`on_this_computer`, as for the rest of the local tier), so Privado holds.
- The UI note says where to download harrier when it is missing; `ThisComputer.decisor_installed` now means "the model the chosen option needs is downloaded".

### D7. Other decision models (owner's request during the change)

Surveyed from the Artificial Analysis Decision Index (top 22 of 35) and Hugging Face; the eligible small ones that run on the pinned `llama-server` were measured with the same harness (`CORTEX_MEASURE_SYSTEMONE`). Results and the table are in the doc's "Outros modelos de decisão". Kev-0.8B got 44 of 68. Decider Flash v1.3 (Perplexity, Apache-2.0, Qwen3.5-4B fine-tuned, community Q4_K_M GGUF of 3.8 GB, above the 2 GB guideline as the allowed exception) got 57 of 68 and 64 of 72, the best reader measured and the best calibrated. D5's default rule points to it, but it applies only to a reader the app has: Decider Flash is not in the catalogue, its conversion is a community one, and it needs its own server (3.8 GB more RAM). It is proposed as the next package, not built here; the default stays.

## Approval and sandbox

The Decisor still runs no command, reads no file and lets no model act: the new reader returns probabilities for the routing questions only. It asks only harrier's `llama-server` on 127.0.0.1 (random port, key per start, R5.2). The measurement ran `llama-server` by hand on 127.0.0.1, outside the app.

## Platforms

The tests are plain Rust and run the same on Linux, macOS and Windows; the new reader uses the same `llama-server` binary and loopback check everywhere. The measurement was taken on Linux (this PC); the readers' relative accuracy does not depend on the platform, their latency does.

## Risks / Trade-offs

- [68 cases are few: a difference of 2 or 3 cases is noise] → the decision rule (D5) states its margin in advance; the report gives counts, not percentages.
- [The held-out labels are one author's judgement] → stated in the file and the doc; disagreement cases are listed (MISS lines) so the owner can relabel.
- [Matching lengths makes some states a little unnatural] → accepted; the R5.11 set stays for natural states and is still reported.

## Migration Plan

None.
