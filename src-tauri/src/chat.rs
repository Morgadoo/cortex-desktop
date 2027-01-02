//! Native, multi-provider chat built on [rig](https://rig.rs).
//!
//! The main window is a bundled page (`webview/pages/app`), and every model call happens here in
//! Rust: the page sends a prompt with [`commands::chat_send`], and the reply streams back as
//! [`engine::ChatEvent`]s on the `chat://event` channel. Conversations are rig's own message
//! history, saved as JSON, so a reloaded conversation is exactly what the model saw.
//!
//! The modules are grouped by what they are for. From the bottom up:
//!
//! - [`base`]: what every layer shares: the events a turn streams to the window
//! - [`storage`]: conversations, their index, backups, versions, sync, encryption, secrets
//! - [`models`]: providers, routing, the built-in runtime, coding-agent back ends
//! - [`grounding`]: memories, knowledge, libraries, embeddings, search, reading the web
//! - [`toolkit`]: the code sandbox, written and custom tools, computer use, coding, canvases
//! - [`multimedia`]: images, speech, video, recording
//! - [`turn`]: one turn: the engine, tool dispatch, built-ins, sub-agents, context, the prompt
//! - [`automation`]: agents, scheduled tasks, workflows, skills and plugins, evals
//! - [`integrations`], [`cli`], [`ui`], [`commands`]: the ways in: other apps, the terminal,
//!   the window
//!
//! Every module is also re-exported here by its own name (`crate::chat::store`), which is how
//! the code refers to it.

pub mod base;
pub mod commands;
pub use base::{approval, error, events, remote_approval, scheduled_runs, tool_names};
pub mod storage;
pub use storage::{
    artifacts, at_rest, audit, coding_import, grants, import, page_reads, partials, recent_files,
    secrets, store, sync, traces, uploads, vault, versions,
};
use storage::{backup, index};
pub mod models;
pub use models::{
    acp, agent_cli, agent_process, artifact_gate, connect, decisor, egress, image_reader,
    key_check, last_calls, local_models, pricing, privacy, profiles, providers, router,
};
pub mod grounding;
pub use grounding::{
    calendar, chat_cards, decision_log, embeddings, extraction, knowledge, libraries, memory,
    project_marks, project_notebook, project_search, project_sources, project_tasks, reader,
    retrieval, search, search_all, self_test,
};
use grounding::{favicon, kept_here, preview, references, typed};
pub mod toolkit;
pub use toolkit::{
    canvas, canvas_edits, code, computer, document_export, gallery, machines, office_import,
    openapi, outputs, presentation, project_folder, sandbox, script_tools, sheets, terminal,
    webpage, widgets, workbench,
};
pub(crate) use toolkit::{folder_points, mcp_views, packages};
pub mod multimedia;
#[cfg(feature = "media-extra")]
pub use multimedia::{animation, videogen};
pub use multimedia::{audio, media, realtime_speech, recorder, successors, video};
pub mod automation;
#[cfg(feature = "self-improvement")]
pub use automation::lifecycle;
pub use automation::{
    agents, evals, history, learning, live_runs, org, pr_watch, run_results, skill_manifest,
    skills, tasks, workflows,
};
#[cfg(feature = "self-improvement")]
pub use toolkit::proposals;
pub mod integrations;
pub use integrations::{api_server, discord, links, platform, share, slack, telegram};
pub mod cli;
pub use cli::{config_cli, headless, terminal_chat};
pub mod ui;
pub use ui::ui_language;
pub mod turn;
pub(crate) use turn::app_calls;
use turn::deferred;
use turn::scope;
pub use turn::{
    builtins, context, engine, external_turn, headless_host, hooks, host, prompt, subagents,
    task_slots, tools,
};
mod state;
pub use state::ChatState;

/// The account every account-scoped subsystem (connectors, secrets, skills) runs under. Proton
/// accounts are gone; one local profile takes their place.
pub const LOCAL_ACCOUNT: &str = "local";

/// Event channel the page listens on.
pub const EVENT: &str = "chat://event";
