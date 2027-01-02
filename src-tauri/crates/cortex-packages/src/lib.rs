//! Code packages (`openspec/changes/trusted-packages/design.md`): which ones a project uses and
//! what is reported against them (V1.8), and the store that isolated commands get them from
//! (V1.9). There is no network, window or clock here, and [`files`] is all that touches the disk,
//! in the folder it is given.
//!
//! What is not understood is said as not known, with why. It is never an empty list, which would
//! read as "nothing to report".

pub mod answer;
pub mod checksum;
pub mod files;
pub mod list;
pub mod lockfile;
pub mod manifest;
pub mod name;
pub mod ranges;
pub mod request;
pub mod rules;
mod tree;
pub mod version;

pub use name::Ecosystem;
pub use version::Version;
