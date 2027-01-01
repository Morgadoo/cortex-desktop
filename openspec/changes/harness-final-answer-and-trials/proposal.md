# A readable last answer, and trials that act as a person does

Roadmap phase R13, beside `one-prompt-loop`. It comes from a comparison of Cortex's harness with another one on 2026-12-31: five requests, three runs on each side, the same model.

## Why

Three of nine turns that made an app ended with a tool call written as text. The window hides such text, so the person got no answer. It happens when the last request offers no tools: the earlier calls are then in it as text, and the model copies their form. The engine only recognised it at the start of an answer, and did nothing about it.

Two apps passed their trial with buttons that a person cannot press, because the page draws them again while the mouse is down. A third passed with a name box that loses the focus after one letter. The trial clicked by code and wrote the whole text at once.

## What changes

- An answer that is a tool call written as text is asked for once more, and is never what the person is left with.
- A trial presses, lets go and writes as a person does, and says which steps used code instead.
- The report of a trial says that the app started afresh.
- One `~` stands for itself in what the app shows and exports; only `~~` strikes text through.
- `run_code` says which common Python packages are there.
- An edit whose text is not found shows the closest passage, and a canvas call may leave out the `id` where only one canvas can be meant.

## Out of scope

- Running an app's rules in a program before it is tried, checking what changes with the period or the page, checking that figures add up, and another address for a service that refuses `/responses`.
- Windows and macOS: apps cannot be tried there yet. The rest is the same on the three systems.

## Impact

`turn/engine/verification.rs` and `steps`, `canvas/trial`, `canvas_edits.rs`, `sandbox.rs`, the Markdown of the window and of exports. No new dependency, network call or setting. The model's context grows by one sentence in the description of `run_code`.
