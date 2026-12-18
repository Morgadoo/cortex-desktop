## ADDED Requirements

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
