//! What answers are grounded in: project chats' cards, the project notebook, a project's tasks, project search, the rules of a project's sources, memories, knowledge pages, libraries, embeddings and extraction, retrieval, web and chat search, the retrieval self-test, the messages typed before, reading pages, what a text or a chat refers to, link previews, favicons, learning and calendars.
//!
//! Each module is re-exported from `chat`, so it is also reachable as `crate::chat::<module>`.

pub mod calendar;
pub mod chat_cards;
pub mod decision_log;
pub mod embeddings;
pub mod extraction;
pub(super) mod favicon;
pub(crate) mod kept_here;
pub(crate) mod kept_notes;
pub mod knowledge;
pub mod libraries;
pub mod memory;
pub(crate) mod notes;
pub(super) mod preview;
pub mod project_marks;
pub mod project_notebook;
pub(crate) mod project_rules;
pub mod project_search;
pub mod project_sources;
pub mod project_tasks;
pub mod reader;
pub(crate) mod references;
pub mod retrieval;
pub mod search;
pub mod search_all;
pub mod self_test;
pub(crate) mod typed;
