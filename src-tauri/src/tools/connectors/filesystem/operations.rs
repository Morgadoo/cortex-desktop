//! The filesystem tools themselves: search, read, write and edit within the allowed folders.

use super::*;
use crate::support::folder::{Entry, Folder};
use crate::support::names::plain;

/// The most lines one read returns; a longer file is read in windows.
const MAX_READ_LINES: usize = 2_000;
/// Leave space for the path and range metadata. A single oversized line still advances
/// the page and goes through the turn's recoverable head-and-tail cut.
const CODE_PAGE_BYTES: usize = 10_000;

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
pub(super) fn is_build_folder(folder: &Folder, entry: &Entry) -> bool {
    entry.depth > 0
        && entry.kind.is_dir()
        && (entry
            .relative
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| SKIPPED_FOLDERS.contains(&name))
            || folder
                .hold(&entry.relative.join("CACHEDIR.TAG"))
                .is_ok_and(|tag| tag.is_file()))
}

/// The texts of a query such as `def test_|assert\(`, which models write as they would for grep;
/// none for a query of one text. What a pattern escapes is taken as the character itself.
fn alternatives(query: &str) -> Vec<String> {
    if !query.contains('|') {
        return Vec::new();
    }
    query
        .split('|')
        .map(|part| part.replace('\\', "").trim().to_string())
        .filter(|part| !part.is_empty())
        .collect()
}

/// The times a write starts again when another program puts a file in its place meanwhile.
const WRITE_TRIES: usize = 5;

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

        let search_for = |mode: &str, queries: &[String]| match mode {
            "name" => self.search_names(queries, &search_roots, reach, max_results),
            "content" => Ok(self.search_contents(queries, &search_roots, reach, max_results)),
            other => Err(ToolError::InvalidInput(format!(
                "unsupported search mode: {other}; use content or name"
            ))),
        };
        // `a|b` is looked for as it is written, and then as either of the two.
        let either = alternatives(query);
        let search = |mode: &str| {
            let found = search_for(mode, &[query.to_string()])?;
            if found.is_empty() && !either.is_empty() {
                return search_for(mode, &either);
            }
            Ok(found)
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

    /// What a search goes through in `root`: not the app's own files, nor build output, nor a file
    /// the session is kept from, nor a link or hard link to one.
    fn searched<'a>(
        &'a self,
        root: &'a Target,
        reach: &'a Reach,
    ) -> impl Iterator<Item = Entry> + 'a {
        let protected = self.protected_paths();
        root.folder.walk(&root.relative, move |entry| {
            let path = root.folder.path_of(&entry.relative);
            !Self::is_protected(&protected, &path)
                && !is_build_folder(&root.folder, entry)
                && (entry.kind.is_dir() || !reach.hidden.covers(&path))
        })
    }

    /// Files and folders under `roots` whose name matches one of `queries` (a glob, or a part of
    /// the name), ignoring case and accents.
    fn search_names(
        &self,
        queries: &[String],
        search_roots: &[Target],
        reach: &Reach,
        max_results: usize,
    ) -> Result<Vec<Value>, ToolError> {
        let mut results = Vec::new();
        // As the search in contents: the person says "readme" and the file is README.md.
        let mut globs = Vec::new();
        let mut parts = Vec::new();
        for wanted in queries.iter().map(|query| plain(query)) {
            if wanted.contains(['*', '?']) {
                globs.push(
                    Pattern::new(&wanted).map_err(|e| {
                        ToolError::InvalidInput(format!("invalid glob pattern: {e}"))
                    })?,
                );
            } else {
                // Not a glob: a name such as `Budget [final].csv` is taken as it is written.
                parts.push(wanted);
            }
        }
        let matches = |name: &str| {
            globs.iter().any(|glob| glob.matches(name)) || parts.iter().any(|p| name.contains(p))
        };

        'outer: for root in search_roots {
            for entry in self.searched(root, reach) {
                if results.len() >= max_results {
                    break 'outer;
                }
                let path = root.folder.path_of(&entry.relative);
                let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if matches(&plain(file_name)) {
                    results.push(json!({
                        "path": path.display().to_string(),
                        "name": file_name,
                    }));
                }
            }
        }
        Ok(results)
    }

    /// Lines under `roots` that contain one of `queries`, ignoring case.
    fn search_contents(
        &self,
        queries: &[String],
        search_roots: &[Target],
        reach: &Reach,
        max_results: usize,
    ) -> Vec<Value> {
        let mut results = Vec::new();
        let needles: Vec<_> = queries.iter().map(|query| lowercase(query)).collect();
        'outer: for root in search_roots {
            for entry in self.searched(root, reach) {
                if results.len() >= max_results {
                    break 'outer;
                }
                // Links too are passed over: one can point outside the root, and its contents
                // would leak through the snippet without the root check fs_read applies.
                if !entry.kind.is_file() {
                    continue;
                }
                let path = root.folder.path_of(&entry.relative);
                let Ok(held) = root.folder.hold(&entry.relative) else {
                    continue;
                };
                let fits = |meta: std::fs::Metadata| {
                    meta.is_file() && meta.len() <= self.max_file_size_bytes
                };
                if !held.metadata().is_ok_and(fits) || reach.hidden.holds(&held) {
                    continue;
                }
                if let Ok(mut file) = held.read() {
                    let mut header = vec![0u8; 512];
                    let n = file.read(&mut header).unwrap_or(0);
                    if is_binary(&header[..n]) || file.rewind().is_err() {
                        continue;
                    }
                    // As far as the limit, also where the file has grown since.
                    let text = BufReader::new(file.take(self.max_file_size_bytes));
                    for (line_no, line) in text.lines().enumerate() {
                        if results.len() >= max_results {
                            break 'outer;
                        }
                        // Not UTF-8 (Latin-1 and the like): skip the file, not the search.
                        let Ok(line) = line else { break };
                        let found = needles.iter().filter_map(|n| find_ignoring_case(&line, n));
                        if let Some(start) = found.min() {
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
        let target = self.resolve_allowed_path(path_str, reach)?;
        let path = target.path();
        let held = target.hold_file(&reach.hidden)?;

        let meta = held
            .metadata()
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        let window = LineWindow::from_input(&input)?;
        let mut file = held
            .read()
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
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
        let long = total > MAX_READ_LINES || (reach.code && text.len() > CODE_PAGE_BYTES);
        match window.or(long.then_some(LineWindow::FIRST)) {
            None => {
                result["content"] = json!({ "encoding": "utf-8", "content": text });
            }
            Some(window) => {
                let (from, mut to) = window.range(total);
                if reach.code {
                    let mut bytes = 0;
                    for (i, line) in lines[from..to].iter().enumerate() {
                        bytes += line.len() + 8; // number, tab and newline
                        if i > 0 && bytes > CODE_PAGE_BYTES {
                            to = from + i;
                            break;
                        }
                    }
                }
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
        let target = self.resolve_within_roots(path_str, true, reach, Access::Write)?;
        let path = target.path();

        // Once, unless another program saves or removes the file at the same moment: then what
        // was written is no longer what has this name, and the write starts again.
        for _ in 0..WRITE_TRIES {
            let Some(held) = target.hold(&reach.hidden)? else {
                // The folders a new file needs are made with it; the path was checked against
                // the allowed folders as it will be, new folders included.
                if !target.create(content)? {
                    continue;
                }
                return Ok(json!({
                    "path": path.display().to_string(),
                    "bytes_written": content.len(),
                    "created": true,
                }));
            };
            if !held.is_file() {
                return Err(not_a_file(&path));
            }
            // The text it replaces, so the result can say what changed, when it is not too long.
            let mut previous = Vec::new();
            let read = held.read().and_then(|file| {
                file.take(self.max_file_size_bytes + 1)
                    .read_to_end(&mut previous)
            });
            held.rewrite(content.as_bytes())
                .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
            if !target.still_has(&held) {
                continue;
            }
            let mut result = json!({
                "path": path.display().to_string(),
                "bytes_written": content.len(),
                "created": false,
            });
            if previous.len() as u64 > self.max_file_size_bytes {
                result["note"] = json!(format!(
                    "No diff: the file it replaced was over {} bytes.",
                    self.max_file_size_bytes
                ));
            } else if let (Ok(_), Ok(previous)) = (read, String::from_utf8(previous)) {
                result["diff"] = json!(compact_diff(&previous, content));
            }
            return Ok(result);
        }
        Err(ToolError::ExecutionFailed(format!(
            "{} is being replaced by another program; read it before writing it again",
            path.display()
        )))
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
        // One change, or several to the same file in `edits`, made in order and all or none.
        let edits = text_edits::wanted(&input).map_err(ToolError::InvalidInput)?;

        sanitize_user_path(path_str)?;
        let target = self.resolve_within_roots(path_str, false, reach, Access::Write)?;
        let path = target.path();
        let held = target.hold_file(&reach.hidden)?;

        let mut original = Vec::new();
        held.read()
            .and_then(|file| {
                file.take(self.max_file_size_bytes + 1)
                    .read_to_end(&mut original)
            })
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        if original.len() as u64 > self.max_file_size_bytes {
            return Err(ToolError::InvalidInput(format!(
                "file exceeds {} byte limit",
                self.max_file_size_bytes
            )));
        }
        let original = String::from_utf8(original)
            .map_err(|_| ToolError::ExecutionFailed("stream did not contain valid UTF-8".into()))?;

        // An ambiguous `old_string` is refused, never applied at its first place: the model may
        // have meant another (change `dogfood-fixes-1`). A miss says what is closest.
        let (updated, replacements, places) =
            text_edits::apply_all(&original, &edits).map_err(ToolError::InvalidInput)?;

        if updated.len() as u64 > self.max_file_size_bytes {
            return Err(ToolError::InvalidInput(format!(
                "edited content exceeds {} byte limit",
                self.max_file_size_bytes
            )));
        }

        held.rewrite(updated.as_bytes())
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        if !target.still_has(&held) {
            return Err(ToolError::ExecutionFailed(format!(
                "{} was replaced or removed by another program while it was being edited, and the \
                 edit is not in it; read it again",
                path.display()
            )));
        }

        // The lines around each change, so the model checks them without reading again.
        let snippet = places
            .iter()
            .map(|(at, new)| text_edits::snippet(&updated, *at, new))
            .collect::<Vec<_>>()
            .join("\n   ...\n");
        Ok(json!({
            "path": path.display().to_string(),
            "replacements": replacements,
            "bytes_written": updated.len(),
            "snippet": snippet,
        }))
    }
}
