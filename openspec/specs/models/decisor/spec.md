# models/decisor Specification

## Purpose

The Decisor answers choice questions about a piece of state (a message, an action) with a probability per option, from the cheapest source that is confident, so the app can route, escalate or ask with a reason it can show.

## Requirements

### Requirement: Choice questions return a probability per option
A choice question SHALL name a stable id, a question, two or more named options and a confidence threshold. Deciding SHALL return, for every question asked, a probability for each option that sums to 1, the chosen option (the most probable), the tier that answered (heuristics, local model, cloud, or none), a short reason, whether the answer is confident (its probability reaches the threshold) and whether it may act without asking.

#### Scenario: Two questions in one call
- **WHEN** the app asks two questions about the same state
- **THEN** it gets one answer per question, in the order asked, each with a probability for every option of that question

### Requirement: Tiers are tried from cheapest to most capable
The Decisor SHALL try heuristics first, then the local model, then the cloud model, and SHALL stop at the first tier whose answer is confident. A tier that is not set up, not reachable, or cannot read reliable probabilities SHALL be skipped. When no tier is confident, the answer SHALL be the most confident one any tier gave, marked as not confident; when no tier answered, the probabilities SHALL be uniform and the tier none.

#### Scenario: A confident heuristic answers alone
- **WHEN** a heuristic gives an option at or above the question's threshold
- **THEN** that is the answer, and neither the local nor the cloud model is asked

#### Scenario: Low confidence falls through
- **WHEN** the heuristic is below the threshold and the local model is confident
- **THEN** the local model's answer is returned with tier local

#### Scenario: The local model is unavailable
- **WHEN** no local server is running, or it cannot report token probabilities by token id
- **THEN** the cloud model answers, and with no cloud model set up the best answer so far is returned as not confident

### Requirement: Local probabilities are read safely from first-token log probabilities
The local tier SHALL put the question before the state, number the options, prefill the answer, constrain the next token to the option numbers with a grammar, find each number's token id with the server's own tokenizer, read the probabilities by token id rather than by text, and renormalise them over the options. It SHALL refuse a read when the options are not single tokens on that model or when the options hold less than half of the probability at that position.

#### Scenario: Probabilities are renormalised over the options
- **WHEN** the server reports log probabilities for the option tokens and for other tokens
- **THEN** only the option tokens count, matched by token id, and they are scaled to sum to 1

#### Scenario: Formatting tokens take most of the probability
- **WHEN** the option tokens hold less than half of the probability
- **THEN** the local tier gives no answer and the next tier is tried

### Requirement: The cloud tier asks only the model the user set up
The cloud tier SHALL be used only when the caller passes a cloud model from a provider the user set up, and that model SHALL be Claude Haiku 5.5, never a larger model. Its reply SHALL be read as a probability per option and renormalised; a reply that cannot be read gives no answer.

#### Scenario: No cloud model
- **WHEN** the caller passes no cloud model
- **THEN** no request leaves the computer for the cloud tier

### Requirement: Calibration and automation thresholds come from labelled decisions
Decisions the user later confirmed or corrected SHALL be usable as labels to fit a temperature per tier and option count and a bias per option, which correct the model tiers' probabilities. An automation threshold per question SHALL be fitted so that, with 90% confidence over the labels, at most 5% of automated answers are wrong; with too few labels the question's own threshold SHALL apply, and when no level passes the test the question SHALL never act without asking.

#### Scenario: An overconfident model is cooled
- **WHEN** a model reports 99% on answers that are right about 70% of the time
- **THEN** the fitted temperature is above 1 and the corrected probabilities come close to 70%

#### Scenario: A favoured option is corrected
- **WHEN** a model favours one option regardless of the input
- **THEN** the fitted bias lowers that option

### Requirement: Decisions are logged locally, without the state's text
Every decision SHALL be recorded on this computer with the question, the options, the tier, the probabilities before and after calibration, the choice, the reason and a hash of the state, never the state's text; the file SHALL be sealed when encryption at rest is on. A later confirmation or correction SHALL be stored with its decision. Nothing in the log SHALL be sent anywhere.

#### Scenario: A correction is kept
- **WHEN** a decision is recorded and the user later corrects it to another option
- **THEN** reading the log returns the decision with the correction, and the state's text is not in the file

### Requirement: The local tier can use a native decision model
When Laya is downloaded and "Modelo do Decisor" is Laya, the local tier SHALL answer through `/v1/systemone` on Laya's own `llama-server` on the processor, reading each option's probability by its name. A decision SHALL never wait for that server to start: until it is ready, the generative reader on the served chat model SHALL answer. A reply without every option SHALL give no answer.

#### Scenario: Laya answers
- **WHEN** the setting is Laya, Laya's server is ready and a question is asked
- **THEN** the local tier sends one `choice` question to `/v1/systemone` and returns its probabilities in the question's option order, with tier local

#### Scenario: Laya is not ready yet
- **WHEN** the setting is Laya and Laya is downloaded but its server has not started
- **THEN** the server is started in the background, and this decision uses the served chat model's generative reader, or no local answer if none is served

#### Scenario: Laya is not downloaded
- **WHEN** the setting is Laya and the model is not on this computer
- **THEN** nothing is downloaded or started, and the generative reader is used

### Requirement: The person chooses the Decisor's local model
An advanced setting "Modelo do Decisor", kept per computer, SHALL offer the local chat model (default, the generative reader, which was right more often on the measured test set), Laya (faster, less accurate) and off. The generative choice SHALL use only the generative reader; off SHALL skip the local tier, leaving the heuristics and, where the caller allows it, the cloud tier.

#### Scenario: Off
- **WHEN** the setting is off
- **THEN** no local model is asked, and decisions come from the heuristics or the cloud tier

#### Scenario: Default
- **WHEN** nothing was chosen and Laya's server could run
- **THEN** Laya is not started and the served chat model answers through the grammar reader

### Requirement: The local tier never leaves this computer
The local tier SHALL send requests only to a loopback address (`127.0.0.0/8`, `::1` or `localhost`) and SHALL refuse any other endpoint before sending anything, whatever the setting. With Privado on, a decision SHALL therefore reach no cloud service through the local tier, and the router's Decisors SHALL have no cloud tier.

#### Scenario: A remote endpoint
- **WHEN** the local tier is given an endpoint on another host
- **THEN** no request is sent to it and the tier gives no answer

#### Scenario: Privado on
- **WHEN** Privado is on and a message is routed
- **THEN** the local tier asks only a server on 127.0.0.1, and no cloud tier is built

### Requirement: Readers are measured on a held-out set against trivial baselines
The choice of the local tier's reader SHALL rest on a measurement that reports, beside each model reader, a reader using only the state's length and a reader using only its words (TF-IDF), fitted the same way. The measurement SHALL include a held-out set whose groups have matched lengths across options, written apart from the set readers are fitted on, and no reader SHALL be fitted on a held-out case.

#### Scenario: A held-out case reaches a fit
- **WHEN** a held-out case is passed to the training of any fitted reader
- **THEN** the measurement fails instead of fitting on it

#### Scenario: Length alone on the held-out set
- **WHEN** the length-only reader, fitted on the other set, reads the held-out set
- **THEN** it is right no more often than chance plus two standard deviations

### Requirement: A fast vector reader answers routing when it is clearly sure
With "Modelo do Decisor" set to "Rápido (vetores)", the local tier SHALL first answer `mode` and `escalate` from one centroid per option over harrier's vectors, only when the nearest centroid leads the second by at least a fixed gap; otherwise, and always for personal data and an action's risk, the generative reader SHALL answer. No decision SHALL wait for harrier to start or for the centroids to be built.

#### Scenario: A clear routing answer
- **WHEN** the setting is "Rápido (vetores)", the centroids are built and a message is much nearer one profile's centroid than the others
- **THEN** that profile is the local tier's answer and the generative reader is not asked

#### Scenario: Unsure or not a routing question
- **WHEN** the gap is below the threshold, or the question is about personal data or an action's risk
- **THEN** the generative reader answers, as with the default setting

### Requirement: The vector reader learns and stores only sums, on this computer
The centroids SHALL start from the labelled set readers may be fitted on, never the held-out set, and SHALL learn from the person's profile corrections by adding the message's vector to that profile's sum. Only per-option counts and sums SHALL be stored, sealed when encryption at rest is on, and harrier SHALL be asked only on this computer.

#### Scenario: A correction is learnt without the text
- **WHEN** the person corrects Automático's profile for a message
- **THEN** the message's vector is added to that profile's sum, and the stored file holds no text of the message

#### Scenario: Not on this computer
- **WHEN** the embedding address is not a loopback address
- **THEN** no request is sent and the generative reader answers

### Requirement: Optional Flash reader
Advanced Decisor settings SHALL offer Decider Flash v1.3 with its measured 57 of 68 result. The local chat reader SHALL remain the default.

#### Scenario: Explicit selection
- **WHEN** Flash is selected and its server is ready
- **THEN** the local tier reads from Flash through the local decision endpoint

#### Scenario: Unavailable reader
- **WHEN** Flash is selected but missing, starting or fails to answer
- **THEN** the local tier tries the local chat reader
