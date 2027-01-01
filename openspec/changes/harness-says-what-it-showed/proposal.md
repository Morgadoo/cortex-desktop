# An app is handed over as its last trial left it

Roadmap phase R13, after `harness-final-answer-and-trials`. It comes from the second measurement of 2026-12-31: five requests, two runs each.

## Why

Three of ten answers promised what no trial had shown, or handed over a fault that the last trial had shown. One app froze for good after a win: its last trial said so, the check of the app had used its replies, and the model could only write that it may freeze.

Trials also misled the model. A step with `press` and `wait` only waited, and its report said that the press did nothing. An app that loaded itself again lost what it had saved, which does not happen to the person, so an answer said that progress is lost.

The check of answers with figures never ran with a model that has no `medium` effort: the request was refused before it left, and nobody was told.

## What changes

- A step of a trial that also waits is made as two steps. A step with two actions, or with a point that its action does not take, is refused with the reason.
- An app that loads itself again during a trial finds what it saved in that trial.
- A request asks for the nearest effort that the model takes, as the catalog lists it.
- A trial whose steps wait longer than a trial lasts says so, and no longer says that the app hangs.
- A click on a text that the app writes again while it is pressed is reported as lost, as it is for the person.
- When the last trial of an app shows an error and nothing was changed since, the model gets one more chance to mend it before the answer.

## Out of scope

- Telling the model at the end which steps were made by code. Measured on saved chats, it also sent right answers back to work.
- Running an app's rules in a program first, checking that figures add up, another address for a service that refuses `/responses`.
- Windows and macOS for the trials, where apps cannot be tried yet. The effort is the same on the three systems.

## Impact

`canvas/trial`, `canvas/storage.rs`, `models/providers.rs`, `turn/engine/steps/pages/looks.rs`, and the list of steps in the window. No new dependency, network address, setting or string, and one string says it more generally. The fixed context does not grow.
