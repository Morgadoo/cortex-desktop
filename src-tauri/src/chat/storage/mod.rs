//! Where chat data lives: conversations and their index, backups, versions, sync, encryption at rest, the vault and the keychain, uploads and outputs, imports, the activity and page-read logs, and "Always allow" grants.
//!
//! Each module is re-exported from `chat`, so it is also reachable as `crate::chat::<module>`.

pub mod at_rest;
pub mod audit;
pub mod coding_import;
pub mod grants;
pub mod import;
pub mod page_reads;
pub mod recent_files;
pub mod secrets;
pub mod sync;
pub mod traces;
pub mod uploads;
pub mod vault;

// The artifact store, the conversation store, its index, backups and trash, version history and
// the partial-answer checkpoints live in the cortex-store crate; they are re-exported where the
// app's code expects them.
pub use cortex_store::{artifacts, partials, store, versions};
pub(super) use cortex_store::{backup, index};
