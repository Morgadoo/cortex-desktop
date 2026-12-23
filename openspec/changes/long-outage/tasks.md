## 1. Engine

- [x] 1.1 Tell failures that may pass from those that need the person, in `provider_error`; unit test over the known answers.
- [x] 1.2 The long wait: when, how long, sleep, Try now, Stop, a reply that breaks off. Engine tests with paused time.
- [x] 1.3 Leave the wait out of the time budget, for sub-agents too, and keep a headless time limit. Tests.
- [x] 1.4 The setting, with its default for files written before it. Test.
- [x] 1.5 How the last real call to each provider ended. Test an answer, a silence, a refusal and an answer after them.

- [x] 1.6 At most two new starts in a step after a reply that had begun, counted apart from calls nobody answered. Engine tests with paused time: breaks off every time, breaks off once and then silence, a backup model.
- [x] 1.7 Count what a broken reply cost, as an estimate every limit sees. Tests of the chat's total, of a limit it reaches and of a model with a known price.
- [x] 1.8 `Retry-After` feeds the quick attempts, the long wait and errands; 12 seconds to connect (R2.43). Tests of both, of a slow reply and of the answer's headers.

## 2. Interface

- [x] 2.1 The waiting line: since when, the next try, Try now and Stop. Unit tests, five languages.
- [x] 2.2 The setting's row and the honest status with Test. Unit tests, five languages.
- [x] 2.3 One journey step: work done, the service goes away, Try now, the answer. Light and dark pictures.
- [x] 2.4 Close Cortex during the wait and open it again, in the same journey as the queued messages.
- [x] 2.5 The card's details say how often the connection broke off, a dropped connection offers another model, and an estimated cost shows as "≈". Unit tests, five languages.

## 3. Checks

- [x] 3.1 Run the checks listed in CONTRIBUTING.md under Before you push.
