//! The agent kernel's functional core: the decisions the agent loop makes, with no window, no
//! files and no network. The app's loop (`chat/engine.rs`) calls these and does the rest.
//!
//! - [`agent_loop`]: the loop's control flow: steps, the last step, guidance, cancelling.
//! - [`stuck`]: repeated actions, cycles, stalled work and announcement streaks.
//! - [`finish`]: whether a reply with no tool call really ends the turn.
//! - [`claims`]: whether a reply says that it changed something.
//! - [`approval`]: approval modes, hard-to-undo calls, how a change meets the mode.
//! - [`read_only`]: shell commands that only read, which never ask.
//! - [`tool`]: a tool as offered to the model, and what a call returned.
//! - [`catalog`]: what the model catalog says of a model.
//! - [`context`]: what a request carries, compaction, the context view.
//! - [`clock`]: the shares of a run's time at which the model is told how much is left.
//! - [`clearing`]: when older tool results are cut from a request, a batch at a time.
//! - [`view`]: what the model reads of a shell or file tool's report: plain text.
//! - [`prompt`]: the system prompt as named, budgeted sections.
//! - [`privacy`]: personal data swapped for placeholders before a cloud request.
//! - [`provider_error`]: what a model service's error means, in one sentence.
//! - [`evals`]: what a case expects, grading, comparing runs.
//! - [`lifecycle`]: what to retire, archive or demote, and each artifact's score.
//! - [`diff`]: what changed between two versions.
//!
//! Beside it: `cortex-retrieval` (ranking), `cortex-traces` (the record), `cortex-sandbox` (the
//! WASM sandbox).

pub mod agent_loop;
pub mod approval;
pub mod catalog;
pub mod claims;
pub mod clearing;
pub mod clock;
pub mod context;
pub mod diff;
pub mod evals;
pub mod finish;
pub mod lifecycle;
pub mod privacy;
pub mod prompt;
pub mod provider_error;
pub mod read_only;
pub mod stuck;
pub mod tool;
pub mod verify;
pub mod view;
