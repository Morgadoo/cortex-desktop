//! The tools the assistant works with: the code sandbox and workbench, script tools, OpenAPI servers, computer use, the agents' machines, web pages, the terminal, coding sessions, canvases, answer widgets, presentations, spreadsheets, importing Office files, proposals, the code packages of each repository and the plain-text copy of a project's artifacts.
//!
//! Each module is re-exported from `chat`, so it is also reachable as `crate::chat::<module>`.

pub mod canvas;
pub mod canvas_edits;
pub mod code;
pub mod computer;
pub mod document_export;
pub(crate) mod folder_points;
pub mod gallery;
pub mod highlight;
pub mod machines;
pub(crate) mod mcp_views;
pub mod office_import;
pub mod openapi;
pub mod outputs;
pub(crate) mod packages;
pub mod presentation;
pub mod project_folder;
#[cfg(feature = "self-improvement")]
pub mod proposals;
pub mod sandbox;
pub mod script_tools;
pub mod sheets;
pub mod terminal;
pub mod webpage;
pub mod widgets;
pub mod workbench;
