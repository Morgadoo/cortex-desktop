//! What the model is told about the filesystem tools, naming the folders the user allowed.

use super::*;

pub(super) fn display_root_path(path: &Path) -> String {
    path.canonicalize()
        .unwrap_or_else(|_| path.to_path_buf())
        .display()
        .to_string()
}

pub(super) fn format_allowed_roots_block(roots: &[String]) -> String {
    if roots.is_empty() {
        return "No allowed directories are configured yet.".into();
    }
    let listed = roots
        .iter()
        .map(|root| format!("- {root}"))
        .collect::<Vec<_>>()
        .join("\n");
    format!("Allowed directories:\n{listed}")
}

pub(super) fn fs_search_description(roots: &[String]) -> String {
    format!(
        "Search file contents for text (the default, ignoring case), or file names with `mode: \
         name` (a part of the name or a glob such as `*.ts`). Content results give the path and \
         line number; read around it with fs_read and start_line. Dependency and build folders \
         (node_modules, target, .git) are skipped unless `root` is inside one. {}\n\
         Use `root` to limit the search to a subdirectory of one allowed root. \
         Paths may be absolute (under an allowed root) or relative to the first allowed root.",
        format_allowed_roots_block(roots)
    )
}

pub(super) fn fs_read_description(roots: &[String]) -> String {
    format!(
        "Open and read a local file on the user's computer, including files found by fs_search. \
         Use this tool for local files, rather than knowledge-base lookup or analysis tools, which cannot open local filesystem paths. \
         Supports text, code, PDF, documents, CSV, spreadsheets and images, up to 5 MiB per file. \
         Set `format` to `file` for whole-file processing of documents and images. \
         For text and code, `start_line` and `end_line` (1-based, inclusive) or `limit` read a \
         window of lines, returned numbered like `cat -n` (at most 2000 lines; `next_line` says \
         where to go on). The number and tab before each line are not part of the file: leave \
         them out of an fs_edit old_string. {}\n\
         The `path` must be absolute under one of these roots, or relative to the first allowed root.",
        format_allowed_roots_block(roots)
    )
}

pub(super) fn fs_search_root_property_description(roots: &[String]) -> String {
    if roots.is_empty() {
        return "Sub-path within an allowed root. Omit to search all roots.".into();
    }
    format!(
        "Optional subdirectory to search within. Must be under one of: {}. Omit to search all allowed directories.",
        roots.join(", ")
    )
}

pub(super) fn fs_read_path_property_description(roots: &[String]) -> String {
    if roots.is_empty() {
        return "File path under an allowed root.".into();
    }
    format!(
        "File path under one of the allowed directories: {}. \
         Absolute paths must stay within an allowed root; otherwise they are resolved relative to {}.",
        roots.join(", "),
        roots[0]
    )
}

pub(super) fn fs_write_description(roots: &[String]) -> String {
    format!(
        "Create or overwrite a text file under an allowed directory. {}\n\
         Existing files are replaced entirely. Parent directories must already exist.",
        format_allowed_roots_block(roots)
    )
}

pub(super) fn fs_edit_description(roots: &[String]) -> String {
    format!(
        "Edit a text file by replacing exact text. `old_string` must match the file exactly, \
         spaces and line breaks included, and only once: if it is in several places nothing \
         changes and the error lists their lines (add surrounding lines to make it unique, or set \
         `replace_all`); if it is nowhere, the error shows the closest lines. To change several \
         places of one file, put them all in `edits` (each with its own old_string and \
         new_string): one call instead of one for each place. On success the \
         result shows the changed lines numbered, so there is no need to read the file again. {}",
        format_allowed_roots_block(roots)
    )
}

/// What the read and search tools say about the files a session is kept from: that they exist
/// outside its folders, so the model neither looks for them nor keeps trying.
pub(super) fn hidden_note(names: &[String]) -> String {
    if names.is_empty() {
        return String::new();
    }
    format!(
        " This task's local settings files ({}) are not in its folder: the app keeps them for the \
         commands the user starts, and they are kept from these tools. Ask the user for any value \
         you need from them.",
        names.join(", ")
    )
}
