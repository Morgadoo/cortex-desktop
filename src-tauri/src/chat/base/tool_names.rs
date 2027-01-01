//! The names of the tools the app provides itself, in the bottom layer: the built-ins answer to
//! them, and written tools may not take them.

pub const WEB_SEARCH: &str = "web_search";
pub const VIDEO_EVIDENCE: &str = "video_evidence";
pub const REMEMBER: &str = "remember";
pub const FORGET: &str = "forget";
pub const USE_SKILL: &str = "use_skill";
pub const UPDATE_PLAN: &str = "update_plan";
/// An answer widget: a chart, a timer, a clock, a countdown or key figures (`toolkit/widgets.rs`).
pub const SHOW: &str = "show";
/// Run by the engine, which holds the model the workers need.
pub const DELEGATE: &str = "delegate";
/// The tool an agent (or the assistant) uses to write to another agent (OpenBot's messages
/// between agents): the other agent answers in a chat of its own, which the user can open.
pub const MESSAGE_AGENT: &str = "message_agent";
/// Run by the engine, which knows the conversation the canvas belongs to.
pub const CANVAS: &str = "canvas";
pub const SCHEDULE_TASK: &str = "schedule_task";
pub const SEARCH_LIBRARY: &str = "search_library";
pub const READ_DOCUMENT: &str = "read_document";
pub const SAVE_SKILL: &str = "save_skill";
pub const KNOWLEDGE_WRITE: &str = "knowledge_write";
pub const KNOWLEDGE_READ: &str = "knowledge_read";
pub const KNOWLEDGE_SEARCH: &str = "knowledge_search";
pub const SEARCH_CHATS: &str = "search_chats";
pub const READ_CHAT: &str = "read_chat";
pub const RULES_CHECK: &str = "rules_check";
/// One project's chats, cards and files; offered only in a chat that belongs to a project.
pub const SEARCH_PROJECT: &str = "search_project";
pub const NOTES_SEARCH: &str = "notes_search";
pub const NOTES_READ: &str = "notes_read";
pub const NOTES_CREATE: &str = "notes_create";
pub const NOTES_APPEND: &str = "notes_append";
pub const NOTES_PATCH: &str = "notes_patch";
pub const NOTE_TOOLS: &[&str] = &[
    NOTES_SEARCH,
    NOTES_READ,
    NOTES_CREATE,
    NOTES_APPEND,
    NOTES_PATCH,
];
/// A decision for the project's log, which waits for the person (R4.4); offered with
/// `search_project`.
pub const PROPOSE_DECISION: &str = "propose_decision";
/// The tasks of the chat's project, or the person's own outside one (R4.9). Named "todo" so no
/// model confuses them with `schedule_task`, which runs the assistant later.
pub const LIST_TODOS: &str = "list_todos";
pub const ADD_TODO: &str = "add_todo";
pub const COMPLETE_TODO: &str = "complete_todo";
pub const UPDATE_TODO: &str = "update_todo";
/// Tasks that wait for the person to accept them.
pub const PROPOSE_TODOS: &str = "propose_todos";
pub const DELETE_TODO: &str = "delete_todo";
/// The tools that change a task list.
pub const TODO_WRITES: &[&str] = &[
    ADD_TODO,
    COMPLETE_TODO,
    UPDATE_TODO,
    PROPOSE_TODOS,
    DELETE_TODO,
];
pub const NOTIFY: &str = "notify";
pub const CALENDAR_EVENTS: &str = "calendar_events";
pub const FIND_CONTACT: &str = "find_contact";
pub const MEMORY_SEARCH: &str = "memory_search";
pub const RECALL: &str = "recall";
/// The assistant's recent runs, filtered.
pub const QUERY_TRACES: &str = "query_traces";
/// One run in full: its model and tool calls, and what it had in front of it and used.
pub const GET_RUN: &str = "get_run";
/// The assistant's own run history: what it used and what it cost.
pub const USAGE_STATS: &str = "usage_stats";
/// What failed in the assistant's recent runs, most often first.
pub const FAILURE_SUMMARY: &str = "failure_summary";

/// The built-ins `builtins::run` answers.
pub const NAMES: &[&str] = &[
    QUERY_TRACES,
    GET_RUN,
    MEMORY_SEARCH,
    RECALL,
    USAGE_STATS,
    FAILURE_SUMMARY,
    WEB_SEARCH,
    VIDEO_EVIDENCE,
    CALENDAR_EVENTS,
    FIND_CONTACT,
    REMEMBER,
    FORGET,
    USE_SKILL,
    UPDATE_PLAN,
    SHOW,
    SCHEDULE_TASK,
    SEARCH_LIBRARY,
    READ_DOCUMENT,
    SAVE_SKILL,
    KNOWLEDGE_WRITE,
    KNOWLEDGE_READ,
    KNOWLEDGE_SEARCH,
    SEARCH_CHATS,
    READ_CHAT,
    SEARCH_PROJECT,
    NOTES_SEARCH,
    NOTES_READ,
    NOTES_CREATE,
    NOTES_APPEND,
    NOTES_PATCH,
    RULES_CHECK,
    PROPOSE_DECISION,
    LIST_TODOS,
    ADD_TODO,
    COMPLETE_TODO,
    UPDATE_TODO,
    PROPOSE_TODOS,
    DELETE_TODO,
];
