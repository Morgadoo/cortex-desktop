//! Which code packages a project uses and what is reported against them (V1.8 `package-watch`,
//! `openspec/changes/trusted-packages/design.md`), without files, network, window or clock.
//!
//! What is not understood is said as not known, with why. It is never an empty list, which would
//! read as "nothing to report".

pub mod list;
pub mod lockfile;
pub mod manifest;
pub mod name;
mod tree;
pub mod version;

pub use name::Ecosystem;
pub use version::Version;
