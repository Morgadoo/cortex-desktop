//! The filesystem tools themselves: search, read, write and edit within the allowed folders.

use super::*;

/// The most lines one read returns; a longer file is read in windows.
const MAX_READ_LINES: usize = 2_000;

/// The lines a read asked for, 1-based and inclusive as the model writes them. `start`, `offset`
/// and `line` are taken for `start_line`, and `end` for `end_line`: weaker models write the
/// names other tools use, and a number they meant as a line must never be read as a byte.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LineWindow {
    start: usize,
    end: Option<usize>,
    limit: Option<usize>,
}

impl LineWindow {
    const FIRST: Self = Self {
        start: 1,
        end: None,
        limit: None,
    };

    fn from_input(input: &Value) -> Result<Option<Self>, ToolError> {
        let number = |names: &[&str]| {
            names
                .iter()
                .find_map(|n| input.get(*n).and_then(Value::as_u64))
                .map(|n| n as usize)
        };
        let start = number(&["start_line", "start", "offset", "line"]);
        let end = number(&["end_line", "end"]);
        let limit = number(&["limit", "max_lines"]);
        if start.is_none() && end.is_none() && limit.is_none() {
            return Ok(None);
        }
        let start = start.unwrap_or(1).max(1);
        if end.is_some_and(|end| end < start) {
            return Err(ToolError::InvalidInput(
                "end_line must be at least start_line".into(),
            ));
        }
        Ok(Some(Self { start, end, limit }))
    }

    /// The 0-based lines to return, `to` excluded, within the file and the per-read cap.
    fn range(self, total: usize) -> (usize, usize) {
        let from = (self.start - 1).min(total);
        let wanted = match (self.end, self.limit) {
            (Some(end), _) => end + 1 - self.start,
            (None, Some(limit)) => limit.max(1),
            (None, None) => MAX_READ_LINES,
        };
        (from, (from + wanted.min(MAX_READ_LINES)).min(total))
    }
}

/// Folders a search walks past unless it starts inside one: dependencies, virtual environments
/// and build output, which a code task's worktree now gets from its main checkout
/// (`dogfood-fixes-1`) and which would bury the project's own files and take minutes to read.
const SKIPPED_FOLDERS: &[&str] = &[".git", "node_modules", ".venv", "venv", "__pycache__"];

/// Whether `entry` is a folder [`SKIPPED_FOLDERS`] names, or one marked as a cache (Cargo's
/// `target` has a `CACHEDIR.TAG`), below the search's root.
fn is_build_folder(entry: &walkdir::DirEntry) -> bool {
    entry.depth() > 0
        && entry.file_type().is_dir()
        && (entry
            .file_name()
            .to_str()
            .is_some_and(|name| SKIPPED_FOLDERS.contains(&name))
            || entry.path().join("CACHEDIR.TAG").is_file())
}

impl FilesystemCore {
    pub(super) async fn fs_search(&self, input: Value, reach: &Reach) -> Result<Value, ToolError> {
        let query = input
            .get("query")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::InvalidInput("query is required".into()))?;

        // Content by default: a model looking for `this.runs` means the text, and a name search
        // that finds nothing read as "it is not there" (change `dogfood-fixes-1`).
        let mode = input
            .get("mode")
            .and_then(Value::as_str)
            .unwrap_or("content");

        let max_results = input
            .get("max_results")
            .and_then(Value::as_u64)
            .map(|n| n as usize)
            .unwrap_or(20)
            .min(self.max_results);

        let root = input.get("root").and_then(Value::as_str);
        let search_roots = self.search_roots(root, reach)?;

        let search = |mode: &str| match mode {
            "name" => self.search_names(query, &search_roots, reach, max_results),
            "content" => Ok(self.search_contents(query, &search_roots, reach, max_results)),
            other => Err(ToolError::InvalidInput(format!(
                "unsupported search mode: {other}; use content or name"
            ))),
        };
        let results = search(mode)?;
        let mut answer = json!({ "results": results, "count": results.len(), "mode": mode });
        // Never a silent zero: say what the other kind of search finds.
        if results.is_empty() {
            let other = if mode == "name" { "content" } else { "name" };
            let found = search(other).map(|r| r.len()).unwrap_or(0);
            answer["note"] = json!(match (mode, found) {
                (_, 0) => format!("Nothing matches `{query}`, in file names or in file contents."),
                ("name", n) => format!(
                    "No file name matches, but {n}{} lines contain the text: search again with \
                     mode: content.",
                    if n >= max_results { "+" } else { "" }
                ),
                (_, n) => format!(
                    "No file contains the text, but {n}{} file names match: search again with \
                     mode: name.",
                    if n >= max_results { "+" } else { "" }
                ),
            });
        }
        Ok(answer)
    }

    /// Files and folders under `roots` whose name matches `query` (a glob, or a part of the name).
    fn search_names(
        &self,
        query: &str,
        search_roots: &[PathBuf],
        reach: &Reach,
        max_results: usize,
    ) -> Result<Vec<Value>, ToolError> {
        let protected = self.protected_paths();
        let mut results = Vec::new();
        let pattern = if query.contains('*') || query.contains('?') {
            query.to_string()
        } else {
            format!("*{query}*")
        };
        let glob = Pattern::new(&pattern)
            .map_err(|e| ToolError::InvalidInput(format!("invalid glob pattern: {e}")))?;

        'outer: for root in search_roots {
            for entry in WalkDir::new(root)
                .into_iter()
                .filter_entry(|e| {
                    // Nor a file the session is kept from, nor a link or hard link to one.
                    !FilesystemCore::is_protected(&protected, e.path())
                        && !is_build_folder(e)
                        && (e.file_type().is_dir() || !reach.hidden.covers(e.path()))
                })
                .filter_map(|e| e.ok())
            {
                if results.len() >= max_results {
                    break 'outer;
                }
                let path = entry.path();
                let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if glob.matches(file_name) {
                    results.push(json!({
                        "path": path.display().to_string(),
                        "name": file_name,
                    }));
                }
            }
        }
        Ok(results)
    }

    /// Lines under `roots` that contain `query`, ignoring case.
    fn search_contents(
        &self,
        query: &str,
        search_roots: &[PathBuf],
        reach: &Reach,
        max_results: usize,
    ) -> Vec<Value> {
        let protected = self.protected_paths();
        let mut results = Vec::new();
        let needle = lowercase(query);
        'outer: for root in search_roots {
            for entry in WalkDir::new(root)
                .into_iter()
                .filter_entry(|e| {
                    // Nor a file the session is kept from, nor a link or hard link to one.
                    !FilesystemCore::is_protected(&protected, e.path())
                        && !is_build_folder(e)
                        && (e.file_type().is_dir() || !reach.hidden.covers(e.path()))
                })
                .filter_map(|e| e.ok())
            {
                if results.len() >= max_results {
                    break 'outer;
                }
                // A symlink can point outside the root, and its contents would leak
                // through the snippet without the root check fs_read applies.
                if entry.path_is_symlink() {
                    continue;
                }
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                if let Ok(meta) = path.metadata() {
                    if meta.len() > self.max_file_size_bytes {
                        continue;
                    }
                }
                if let Ok(file) = std::fs::File::open(path) {
                    let mut reader = BufReader::new(file);
                    let mut header = vec![0u8; 512];
                    let n = reader.read(&mut header).unwrap_or(0);
                    if is_binary(&header[..n]) {
                        continue;
                    }
                    reader.seek(SeekFrom::Start(0)).ok();
                    for (line_no, line) in reader.lines().enumerate() {
                        if results.len() >= max_results {
                            break 'outer;
                        }
                        // Not UTF-8 (Latin-1 and the like): skip the file, not the search.
                        let Ok(line) = line else { break };
                        if let Some(start) = find_ignoring_case(&line, &needle) {
                            results.push(json!({
                                "path": path.display().to_string(),
                                "line": line_no + 1,
                                "snippet": snippet_around(&line, start),
                            }));
                        }
                    }
                }
            }
        }
        results
    }

    pub(super) async fn fs_read(&self, input: Value, reach: &Reach) -> Result<Value, ToolError> {
        let path_str = input
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::InvalidInput("path is required".into()))?;

        sanitize_user_path(path_str)?;
        let path = self.resolve_allowed_path(path_str, reach)?;

        if !path.is_file() {
            return Err(ToolError::InvalidInput(format!(
                "not a file: {}",
                path.display()
            )));
        }

        let meta = path
            .metadata()
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        let window = LineWindow::from_input(&input)?;
        let mut file =
            std::fs::File::open(&path).map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        let mut header = [0; 16];
        let header_len = file
            .read(&mut header)
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        let mime_type = image_mime_type(&header[..header_len]);
        let format = input.get("format").and_then(Value::as_str).unwrap_or("raw");
        if !matches!(format, "raw" | "file") {
            return Err(ToolError::InvalidInput("format must be raw or file".into()));
        }
        if format == "file" {
            if window.is_some() {
                return Err(ToolError::InvalidInput(
                    "File processing reads a whole file; omit the line numbers.".into(),
                ));
            }
            if meta.len() > self.max_file_size_bytes {
                return Err(ToolError::InvalidInput(
                    "File exceeds the 5 MiB desktop read limit.".into(),
                ));
            }
            file.rewind()
                .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
            let mut bytes = Vec::new();
            file.take(self.max_file_size_bytes + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
            if bytes.len() as u64 > self.max_file_size_bytes {
                return Err(ToolError::InvalidInput(
                    "File grew beyond the 5 MiB limit.".into(),
                ));
            }
            // Transport only: the client's attachment service owns format detection
            // and conversion. Signature hints also support extensionless images/PDFs.
            let mime_type = mime_type.unwrap_or(if bytes.starts_with(b"%PDF-") {
                "application/pdf"
            } else {
                "application/octet-stream"
            });
            return Ok(json!({
                "type": "cortex_file",
                "file_id": uuid::Uuid::new_v4().to_string(),
                "path": path.display().to_string(),
                "name": path.file_name().unwrap_or_default().to_string_lossy(),
                "size": bytes.len(),
                "mime_type": mime_type,
                "binary": is_binary(&bytes) || std::str::from_utf8(&bytes).is_err(),
                "data": STANDARD.encode(&bytes),
            }));
        }
        file.rewind()
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        let mut buffer = Vec::new();
        file.take(self.max_file_size_bytes)
            .read_to_end(&mut buffer)
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        let binary = is_binary(&buffer);
        if binary {
            if window.is_some() {
                return Err(ToolError::InvalidInput(
                    "This is a binary file: it has no lines. Use format: file.".into(),
                ));
            }
            return Ok(json!({
                "path": path.display().to_string(),
                "size": meta.len(),
                "binary": true,
                "content": { "encoding": "base64", "content": STANDARD.encode(&buffer) },
            }));
        }
        let text = String::from_utf8_lossy(&buffer);
        let lines = text_edits::lines_of(&text);
        let total = lines.len();
        let mut result = json!({
            "path": path.display().to_string(),
            "size": meta.len(),
            "binary": false,
            "total_lines": total,
        });
        // A whole file that fits comes back as it is; lines asked for, or a file too long to send
        // whole, come back numbered, with where to go on.
        match window.or((total > MAX_READ_LINES).then_some(LineWindow::FIRST)) {
            None => {
                result["content"] = json!({ "encoding": "utf-8", "content": text });
            }
            Some(window) => {
                let (from, to) = window.range(total);
                result["content"] = json!({
                    "encoding": "utf-8",
                    "content": text_edits::numbered(&lines, from, to),
                });
                result["start_line"] = json!(from + 1);
                result["end_line"] = json!(to);
                result["numbered"] = json!(true);
                if to < total {
                    result["next_line"] = json!(to + 1);
                }
            }
        }
        Ok(result)
    }

    pub(super) async fn fs_write(&self, input: Value, reach: &Reach) -> Result<Value, ToolError> {
        // Each root says whether it may be written: the account's switch for the folders open to
        // every chat, the grant for a session's own.
        if !reach.roots.iter().any(|root| root.write) {
            return Err(ToolError::AccessDenied(
                "file editing is disabled in Cortex settings".into(),
            ));
        }

        let path_str = input
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::InvalidInput("path is required".into()))?;
        let content = input
            .get("content")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::InvalidInput("content is required".into()))?;

        if content.len() as u64 > self.max_file_size_bytes {
            return Err(ToolError::InvalidInput(format!(
                "content exceeds {} byte limit",
                self.max_file_size_bytes
            )));
        }

        sanitize_user_path(path_str)?;
        let path = self.resolve_within_roots(path_str, true, reach, Access::Write)?;

        if path.exists() && !path.is_file() {
            return Err(ToolError::InvalidInput(format!(
                "not a file: {}",
                path.display()
            )));
        }

        // The folders a new file needs are made with it; the path was checked against the
        // allowed folders as it will be, new folders included.
        if let Some(parent) = path.parent() {
            if !parent.is_dir() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    ToolError::ExecutionFailed(format!(
                        "could not create the folder {}: {e}",
                        parent.display()
                    ))
                })?;
            }
        }

        let created = !path.exists();
        // The text it replaces, so the result can say what changed.
        let previous = if created {
            None
        } else {
            std::fs::read_to_string(&path).ok()
        };
        std::fs::write(&path, content).map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        let mut result = json!({
            "path": path.display().to_string(),
            "bytes_written": content.len(),
            "created": created,
        });
        if let Some(previous) = previous {
            result["diff"] = json!(compact_diff(&previous, content));
        }
        Ok(result)
    }

    pub(super) async fn fs_edit(&self, input: Value, reach: &Reach) -> Result<Value, ToolError> {
        // Each root says whether it may be written: the account's switch for the folders open to
        // every chat, the grant for a session's own.
        if !reach.roots.iter().any(|root| root.write) {
            return Err(ToolError::AccessDenied(
                "file editing is disabled in Cortex settings".into(),
            ));
        }

        let path_str = input
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::InvalidInput("path is required".into()))?;
        let old_string = input
            .get("old_string")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::InvalidInput("old_string is required".into()))?;
        let new_string = input
            .get("new_string")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::InvalidInput("new_string is required".into()))?;
        let replace_all = input
            .get("replace_all")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        sanitize_user_path(path_str)?;
        let path = self.resolve_within_roots(path_str, false, reach, Access::Write)?;

        if !path.is_file() {
            return Err(ToolError::InvalidInput(format!(
                "not a file: {}",
                path.display()
            )));
        }

        let meta = path
            .metadata()
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        if meta.len() > self.max_file_size_bytes {
            return Err(ToolError::InvalidInput(format!(
                "file exceeds {} byte limit",
                self.max_file_size_bytes
            )));
        }

        let original = std::fs::read_to_string(&path)
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        // An ambiguous `old_string` is refused, never applied at its first place: the model may
        // have meant another (change `dogfood-fixes-1`). A miss says what is closest.
        let found = text_edits::matches(&original, old_string);
        if found.is_empty() {
            return Err(ToolError::InvalidInput(text_edits::miss_hint(
                &original, old_string, new_string,
            )));
        }
        if found.len() > 1 && !replace_all {
            return Err(ToolError::InvalidInput(text_edits::ambiguous(
                &original, &found,
            )));
        }
        let (updated, replacements) = if replace_all {
            (original.replace(old_string, new_string), found.len())
        } else {
            let mut edited = original.clone();
            edited.replace_range(found[0]..found[0] + old_string.len(), new_string);
            (edited, 1)
        };

        if updated.len() as u64 > self.max_file_size_bytes {
            return Err(ToolError::InvalidInput(format!(
                "edited content exceeds {} byte limit",
                self.max_file_size_bytes
            )));
        }

        std::fs::write(&path, &updated).map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        // The lines around the (first) change, so the model checks it without reading again.
        Ok(json!({
            "path": path.display().to_string(),
            "replacements": replacements,
            "bytes_written": updated.len(),
            "snippet": text_edits::snippet(&updated, found[0], new_string),
        }))
    }
}
