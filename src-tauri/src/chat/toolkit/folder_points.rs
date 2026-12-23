//! Restore points of a folder that is not a code task's worktree: what each request changed in
//! it, so that the person can go back (change `code-folder-restore-point`).
//!
//! The copies are in Cortex's data folder and never in the person's. [`objects`] keeps contents,
//! each once and in pieces; [`state`] says what a path was; [`picture`] looks at a whole folder;
//! [`record`] is what one request found and left; [`store`] holds the records of one folder, and
//! [`request`] writes them while a chat works. [`plan`] compares them with the folder, and
//! [`back`] puts back what the person picked.

mod back;
mod ignored;
mod moments;
mod objects;
mod picture;
mod place;
mod plan;
mod record;
mod request;
mod state;
mod store;

pub(crate) use request::{NotSaved, Request};

/// How big a folder may be for a whole picture, and how long and how much is kept.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Settings {
    limits: picture::Limits,
    keeping: store::Keeping,
}

#[cfg(test)]
mod measure_tests;
