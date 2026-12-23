//! The tools a worker may use: a subset of its parent's.

use crate::chat::builtins;
use crate::chat::tools::ChatTool;

/// Tools a worker gets: reading and searching only.
const WORKER_TOOLS: &[&str] = &[
    builtins::WEB_SEARCH,
    builtins::USE_SKILL,
    "browser__navigate",
    "browser__fetch",
    "filesystem__fs_search",
    "filesystem__fs_read",
];

/// The tools one task's worker gets: those workers may use, that its agent allows, and, when the
/// task names some, only those (the kernel's `spawn(role, task, tools)`).
pub(in crate::chat::turn) fn task_tools(
    worker_tools: &[ChatTool],
    agent: Option<&crate::chat::agents::Agent>,
    wanted: &[String],
) -> Vec<ChatTool> {
    worker_tools
        .iter()
        .filter(|t| agent.is_none_or(|a| crate::chat::agents::allows(a, &t.name)))
        .filter(|t| wanted.is_empty() || wanted.contains(&t.name))
        .cloned()
        .collect()
}

pub(in crate::chat::turn) fn worker_tools(offered: &[ChatTool]) -> Vec<ChatTool> {
    offered
        .iter()
        .filter(|t| WORKER_TOOLS.contains(&t.name.as_str()))
        .cloned()
        .collect()
}
