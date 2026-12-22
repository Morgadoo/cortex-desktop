use crate::account::AccountId;
use crate::settings::load_account_settings;
use crate::tools::auth::{AuthMechanism, Readiness};
use crate::tools::connector_state::ToolPolicy;
use crate::tools::error::ToolError;
use crate::tools::icons::bundled_icon_data_uri;
use crate::tools::registry::{Connector, ConnectorDescriptor, ToolDefinition};
use crate::tools::session_scope::SessionScope;
use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine};
use glob::Pattern;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::RwLock;
use tauri::{AppHandle, Manager};
use walkdir::WalkDir;

const MAX_FILE_SIZE_BYTES: u64 = 5 * 1024 * 1024;
const DEFAULT_MAX_RESULTS: usize = 50;
const CONTENT_CONTEXT_CHARS: usize = 500;

struct FilesystemCore {
    allowed_roots: RwLock<Vec<PathBuf>>,
    /// Cortex's own settings, credentials metadata and web storage, out of reach even inside an
    /// allowed folder, so injected instructions cannot repoint a connector or lift a session.
    protected: Protected,
    write_enabled: RwLock<bool>,
    max_file_size_bytes: u64,
    max_results: usize,
}

/// Whether `path` is one of the files Git keeps for a repository under `root`: its settings and
/// hooks run programs later, on this computer.
fn in_git_folder(path: &Path, root: &Path) -> bool {
    path.strip_prefix(root).is_ok_and(|inside| {
        inside
            .components()
            .any(|part| part.as_os_str().eq_ignore_ascii_case(".git"))
    })
}

impl FilesystemCore {
    fn new(allowed_roots: Vec<PathBuf>, protected: Vec<PathBuf>, write_enabled: bool) -> Self {
        Self {
            allowed_roots: RwLock::new(allowed_roots),
            protected: Protected {
                dirs: protected,
                open: Vec::new(),
            },
            write_enabled: RwLock::new(write_enabled),
            max_file_size_bytes: MAX_FILE_SIZE_BYTES,
            max_results: DEFAULT_MAX_RESULTS,
        }
    }

    /// The folders a call in `scope` may reach: the session's own first (a relative path starts
    /// in its Code folder), then the ones open to every chat, which write only when the account
    /// allows writing. A session folder that no longer exists is left out rather than failing
    /// every call.
    fn roots_for(&self, scope: &SessionScope) -> Vec<Root> {
        let mut roots: Vec<Root> = scope
            .roots
            .iter()
            .filter(|root| root.path.exists())
            .map(|root| Root {
                path: root.path.clone(),
                write: root.write,
            })
            .collect();
        if scope.global_roots {
            let write = *self
                .write_enabled
                .read()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            roots.extend(
                self.allowed_roots
                    .read()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .iter()
                    .map(|path| Root {
                        path: path.clone(),
                        write,
                    }),
            );
        }
        roots
    }

    /// What a call in `scope` may reach: its roots, less the files it is kept from.
    fn reach(&self, scope: &SessionScope) -> Reach {
        Reach {
            code: scope.roots.iter().any(|root| root.shell),
            roots: self.roots_for(scope),
            hidden: Hidden::new(&scope.hidden),
        }
    }

    fn readiness(&self, scope: &SessionScope) -> Readiness {
        if self.roots_for(scope).is_empty() {
            Readiness::blocked("Add a folder to grant access")
        } else {
            Readiness::Ready
        }
    }

    /// Resolved per operation: a directory created after startup canonicalizes differently
    /// (on Windows, with a `\\?\` prefix) from the path it was configured as.
    fn protected_paths(&self) -> Protected {
        let canonical = |paths: &[PathBuf]| {
            paths
                .iter()
                .map(|path| path.canonicalize().unwrap_or_else(|_| path.clone()))
                .collect()
        };
        Protected {
            dirs: canonical(&self.protected.dirs),
            open: canonical(&self.protected.open),
        }
    }

    fn is_protected(protected: &Protected, canonical: &Path) -> bool {
        protected.dirs.iter().any(|dir| canonical.starts_with(dir))
            && !protected.open.iter().any(|dir| canonical.starts_with(dir))
    }

    fn resolve_allowed_path(&self, path: &str, reach: &Reach) -> Result<PathBuf, ToolError> {
        self.resolve_within_roots(path, false, reach, Access::Read)
    }

    /// `access` says whether the call writes: then only a root that allows writing will do, and
    /// a path under a read-only one is refused as read-only rather than as outside. A file the
    /// session is kept from is refused whichever way it is named.
    fn resolve_within_roots(
        &self,
        path: &str,
        allow_missing_leaf: bool,
        reach: &Reach,
        access: Access,
    ) -> Result<PathBuf, ToolError> {
        let roots = &reach.roots;
        let candidate = sanitize_user_path(path)?;
        let Some(first) = roots.first() else {
            return Err(ToolError::AccessDenied(
                "no allowed directories configured".into(),
            ));
        };

        let resolved = if candidate.is_absolute() {
            candidate
        } else {
            first.path.join(candidate)
        };

        let leaf_is_symlink = std::fs::symlink_metadata(&resolved)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false);

        let canonical = if allow_missing_leaf && !resolved.exists() && !leaf_is_symlink {
            new_path(&resolved)?
        } else {
            resolved
                .canonicalize()
                .map_err(|e| ToolError::AccessDenied(format!("invalid path: {e}")))?
        };

        if reach.hidden.covers(&resolved) || reach.hidden.covers(&canonical) {
            return Err(ToolError::AccessDenied(format!(
                "{} is a copy of this task's local settings, such as keys, that the app keeps \
                 for the commands the user starts; tools may not open or list it. Do not try \
                 another way; ask the user for any value you need",
                resolved.file_name().map_or_else(
                    || resolved.display().to_string(),
                    |n| n.to_string_lossy().into_owned()
                )
            )));
        }

        let mut read_only = false;
        for root in roots {
            let canonical_root = root
                .path
                .canonicalize()
                .map_err(|e| ToolError::AccessDenied(format!("invalid root: {e}")))?;
            if canonical.starts_with(&canonical_root) {
                if Self::is_protected(&self.protected_paths(), &canonical) {
                    return Err(ToolError::AccessDenied(
                        "Cortex's own settings and data are not available to tools".into(),
                    ));
                }
                if access == Access::Write && !root.write {
                    read_only = true;
                    continue;
                }
                if access == Access::Write && in_git_folder(&canonical, &canonical_root) {
                    return Err(ToolError::AccessDenied(
                        "Git's own files (.git) are changed with git commands, not by editing them"
                            .into(),
                    ));
                }
                return Ok(canonical);
            }
        }

        if read_only {
            return Err(ToolError::AccessDenied(format!(
                "this folder is read-only here: {}",
                canonical.display()
            )));
        }
        Err(ToolError::AccessDenied(format!(
            "path outside allowed roots: {}",
            canonical.display()
        )))
    }

    fn search_roots(&self, root: Option<&str>, reach: &Reach) -> Result<Vec<PathBuf>, ToolError> {
        let roots = &reach.roots;
        if roots.is_empty() {
            return Err(ToolError::AccessDenied(
                "no allowed directories configured".into(),
            ));
        }

        if let Some(sub) = root {
            let resolved = self.resolve_allowed_path(sub, reach)?;
            if !resolved.is_dir() {
                return Err(ToolError::InvalidInput(format!(
                    "search root is not a directory: {}",
                    resolved.display()
                )));
            }
            return Ok(vec![resolved]);
        }

        // Canonical, so the walk's paths can be compared with the protected ones.
        Ok(roots
            .iter()
            .map(|root| {
                root.path
                    .canonicalize()
                    .unwrap_or_else(|_| root.path.clone())
            })
            .collect())
    }
}

/// The app's own folders, out of reach of every call, and the places inside them that are not
/// the app's data but work it keeps for the user: code tasks' worktrees. Paths are compared
/// canonical, so a link from an open place back into the app's data is still refused.
struct Protected {
    dirs: Vec<PathBuf>,
    open: Vec<PathBuf>,
}

/// A folder one call may reach, and whether it may write there.
struct Root {
    path: PathBuf,
    write: bool,
}

/// What one call may reach: its folders, and the files in them it is kept from.
struct Reach {
    code: bool,
    roots: Vec<Root>,
    hidden: Hidden,
}

/// Files a session's tools are kept from (a code task's copied `.env`, in the app's data), with
/// what identifies each however it is named: its path, the real file it resolves to (so a link
/// to it is known) and, on Unix, its device and inode, so a hard link to it is known too.
#[derive(Default)]
struct Hidden(Vec<HiddenFile>);

struct HiddenFile {
    path: PathBuf,
    real: Option<PathBuf>,
    id: Option<(u64, u64)>,
}

impl Hidden {
    fn new(paths: &[PathBuf]) -> Self {
        Self(
            paths
                .iter()
                .map(|path| HiddenFile {
                    path: path.clone(),
                    real: path.canonicalize().ok(),
                    id: file_id(path),
                })
                .collect(),
        )
    }

    /// Whether `path` is one of the files, or leads to one.
    fn covers(&self, path: &Path) -> bool {
        if self.0.is_empty() {
            return false;
        }
        let real = path.canonicalize().ok();
        let id = file_id(path);
        self.0.iter().any(|hidden| {
            hidden.path == path
                || real
                    .as_ref()
                    .is_some_and(|r| *r == hidden.path || hidden.real.as_ref() == Some(r))
                || (id.is_some() && id == hidden.id)
        })
    }

    /// The files' names, without their folder, for the tools' descriptions.
    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for name in self
            .0
            .iter()
            .filter_map(|hidden| hidden.path.file_name())
            .map(|n| n.to_string_lossy().into_owned())
        {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }
}

/// A file's device and inode, following links; `None` where the platform has no stable id.
fn file_id(path: &Path) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        std::fs::metadata(path).ok().map(|m| (m.dev(), m.ino()))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Access {
    Read,
    Write,
}

pub struct FilesystemConnector {
    core: FilesystemCore,
}

impl FilesystemConnector {
    #[cfg(test)]
    pub fn new(allowed_roots: Vec<PathBuf>, write_enabled: bool) -> Self {
        Self::with_protected(allowed_roots, Vec::new(), Vec::new(), write_enabled)
    }

    /// As [`Self::from_settings`] lays it out with nothing open to every chat: the app's data in
    /// `data` is refused, except its `worktrees` folder, where code tasks work.
    #[cfg(test)]
    pub(crate) fn in_app_data(data: &std::path::Path) -> Self {
        let protected = data.canonicalize().unwrap_or_else(|_| data.to_path_buf());
        Self::with_protected(
            Vec::new(),
            vec![protected],
            vec![data.join("worktrees")],
            false,
        )
    }

    fn with_protected(
        allowed_roots: Vec<PathBuf>,
        protected: Vec<PathBuf>,
        open: Vec<PathBuf>,
        write_enabled: bool,
    ) -> Self {
        let mut core = FilesystemCore::new(allowed_roots, protected, write_enabled);
        core.protected.open = open;
        Self { core }
    }

    /// A connector for a run with no window (`cortex-desktop -p --code`, change
    /// `harness-bench`): `allowed_roots` open to every session, writable when `write_enabled`,
    /// and the run's own data folder (`protected`) refused.
    pub(crate) fn headless(
        allowed_roots: Vec<PathBuf>,
        protected: Vec<PathBuf>,
        write_enabled: bool,
    ) -> Self {
        Self::with_protected(allowed_roots, protected, Vec::new(), write_enabled)
    }

    pub fn from_settings(app_handle: &AppHandle, account: &AccountId) -> Self {
        let (allowed_roots, write_enabled) = load_filesystem_settings(app_handle, account);
        // Code tasks' worktrees are inside the app's local data, but they are the user's work.
        let open = crate::settings::worktrees_dir(app_handle)
            .into_iter()
            .collect();
        Self::with_protected(
            allowed_roots,
            app_directories(app_handle),
            open,
            write_enabled,
        )
    }
}

/// Every directory Cortex keeps state in, including the webview's cookies and storage.
fn app_directories(app_handle: &AppHandle) -> Vec<PathBuf> {
    let path = app_handle.path();
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut dirs: Vec<PathBuf> = [
        path.app_config_dir(),
        path.app_data_dir(),
        path.app_local_data_dir(),
        path.app_cache_dir(),
        path.app_log_dir(),
    ]
    .into_iter()
    .filter_map(Result::ok)
    .collect();
    // WebKit keeps a macOS app's web storage outside the app's own directories.
    #[cfg(target_os = "macos")]
    if let Ok(home) = path.home_dir() {
        let identifier = &app_handle.config().identifier;
        let library = home.join("Library");
        dirs.push(library.join("WebKit").join(identifier));
        dirs.push(library.join("HTTPStorages").join(identifier));
        dirs.push(
            library
                .join("Cookies")
                .join(format!("{identifier}.binarycookies")),
        );
    }
    dirs
}

fn load_filesystem_settings(app_handle: &AppHandle, account: &AccountId) -> (Vec<PathBuf>, bool) {
    let settings = load_account_settings(app_handle, account).unwrap_or_default();
    let roots = settings
        .filesystem_allowed_roots
        .into_iter()
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .collect();
    (roots, settings.filesystem_write_enabled)
}

fn is_binary(data: &[u8]) -> bool {
    data.iter().take(512).any(|&b| b == 0)
}

fn image_mime_type(header: &[u8]) -> Option<&'static str> {
    if header.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if header.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if header.starts_with(b"GIF87a") || header.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if header.starts_with(b"RIFF") && header.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else if header.starts_with(b"BM") {
        Some("image/bmp")
    } else {
        None
    }
}

/// Per character, so it lines up with `find_ignoring_case`; `str::to_lowercase` treats a final
/// sigma differently.
fn lowercase(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).collect()
}

/// Byte offset in `line` of the first case-insensitive match of `needle`, which must already be
/// lowercase. Lowercasing can change a character's length (`İ` becomes `i̇`), so an offset into the
/// lowercased copy can't index `line` directly.
fn find_ignoring_case(line: &str, needle: &str) -> Option<usize> {
    let mut lowered = String::with_capacity(line.len());
    let mut origins = Vec::with_capacity(line.len());
    for (offset, c) in line.char_indices() {
        lowered.extend(c.to_lowercase());
        origins.resize(lowered.len(), offset);
    }
    lowered
        .find(needle)
        .map(|at| origins.get(at).copied().unwrap_or(line.len()))
}

/// About `CONTENT_CONTEXT_CHARS` bytes of `line` around `start`, cut on character boundaries.
fn snippet_around(line: &str, start: usize) -> &str {
    let from = line.floor_char_boundary(start.saturating_sub(CONTENT_CONTEXT_CHARS / 2));
    let to = line.ceil_char_boundary((from + CONTENT_CONTEXT_CHARS).min(line.len()));
    &line[from..to]
}

/// Refuses `..`, and any path that isn't on a local drive. Must run before the path reaches the
/// OS: on Windows, merely resolving `\\host\share` connects to the host over SMB and offers the
/// user's NTLM credentials, and the host name lookup alone carries data out.
/// The canonical form of a path that does not exist yet, whose folders may not either (change
/// `harness-uplift-1`: a new file in a new folder is one call, not a refusal and a `mkdir`).
/// The deepest folder that exists is resolved, links and all, and the rest is joined to it, so
/// the roots are checked against where the file would really be. `..` never gets here
/// ([`sanitize_user_path`]).
fn new_path(resolved: &Path) -> Result<PathBuf, ToolError> {
    if resolved.file_name().is_none() {
        return Err(ToolError::InvalidInput("path has no file name".into()));
    }
    let mut existing = resolved
        .parent()
        .ok_or_else(|| ToolError::InvalidInput("path has no parent directory".into()))?;
    while !existing.exists() {
        // A link that points nowhere is not a folder to create things under.
        if std::fs::symlink_metadata(existing).is_ok() {
            return Err(ToolError::InvalidInput(format!(
                "parent directory does not exist: {}",
                existing.display()
            )));
        }
        existing = existing
            .parent()
            .ok_or_else(|| ToolError::InvalidInput("path has no parent directory".into()))?;
    }
    let rest = resolved
        .strip_prefix(existing)
        .map_err(|e| ToolError::InvalidInput(format!("invalid path: {e}")))?;
    let base = existing
        .canonicalize()
        .map_err(|e| ToolError::InvalidInput(format!("parent directory does not exist: {e}")))?;
    if !base.is_dir() {
        return Err(ToolError::InvalidInput(format!(
            "not a directory: {}",
            base.display()
        )));
    }
    Ok(base.join(rest))
}

pub(crate) fn sanitize_user_path(path: &str) -> Result<PathBuf, ToolError> {
    let remote = || ToolError::AccessDenied("network and device paths are not allowed".into());
    let path = Path::new(path);
    for component in path.components() {
        match component {
            Component::ParentDir => {
                return Err(ToolError::AccessDenied("path traversal not allowed".into()))
            }
            // `\\?\C:\` is how canonical paths come back on Windows, so it has to stay usable.
            Component::Prefix(prefix) => match prefix.kind() {
                Prefix::Disk(_) | Prefix::VerbatimDisk(_) => {}
                _ => return Err(remote()),
            },
            Component::RootDir | Component::Normal(_) | Component::CurDir => {}
        }
    }
    // Windows reads `\\host` and `//host` as shares whatever the platform parser above saw.
    let text = path.as_os_str().to_string_lossy();
    let is_separator = |c: char| matches!(c, '/' | '\\');
    let starts_like_a_share = text.starts_with(is_separator) && text[1..].starts_with(is_separator);
    let has_disk_prefix = matches!(path.components().next(), Some(Component::Prefix(_)));
    if starts_like_a_share && !has_disk_prefix {
        return Err(remote());
    }
    Ok(path.to_path_buf())
}

#[async_trait]
impl Connector for FilesystemConnector {
    fn id(&self) -> &str {
        "filesystem"
    }

    fn descriptor(&self) -> ConnectorDescriptor {
        ConnectorDescriptor {
            id: "filesystem".into(),
            display_name: "Filesystem".into(),
            description: None,
            version: "1.0.0".into(),
            icon: bundled_icon_data_uri("filesystem"),
            auth: AuthMechanism::None,
        }
    }

    fn readiness(&self) -> Readiness {
        self.core.readiness(&SessionScope::global())
    }

    fn readiness_in(&self, scope: &SessionScope) -> Readiness {
        self.core.readiness(scope)
    }

    fn tools(&self) -> Vec<ToolDefinition> {
        self.tools_in(&SessionScope::global())
    }

    fn tools_in(&self, scope: &SessionScope) -> Vec<ToolDefinition> {
        let reach = self.core.reach(scope);
        let kept = hidden_note(&reach.hidden.names());
        let reachable = reach.roots;
        let roots: Vec<String> = reachable
            .iter()
            .map(|root| display_root_path(&root.path))
            .collect();
        let write_enabled = reachable.iter().any(|root| root.write);
        let mut tools = vec![
            ToolDefinition {
                name: "fs_search".into(),
                read_only: Some(true),
                title: Some("Search Files".into()),
                description: fs_search_description(&roots) + &kept,
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "query": { "type": "string" },
                        "root": {
                            "type": "string",
                            "description": fs_search_root_property_description(&roots),
                        },
                        "mode": { "type": "string", "enum": ["content", "name"], "default": "content" },
                        "max_results": { "type": "integer", "default": 20 }
                    },
                    "required": ["query"]
                }),
                ..Default::default()
            },
            ToolDefinition {
                name: "fs_read".into(),
                read_only: Some(true),
                title: Some("Read File".into()),
                description: fs_read_description(&roots) + &kept,
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": fs_read_path_property_description(&roots),
                        },
                        "start_line": { "type": "integer", "description": "First line to read, from 1" },
                        "end_line": { "type": "integer", "description": "Last line to read, included" },
                        "limit": { "type": "integer", "description": "Lines to read from start_line, instead of end_line" },
                        "format": {
                            "type": "string",
                            "enum": ["raw", "file"],
                            "default": "raw",
                            "description": "Use file for whole-file processing of documents and images. Use raw for text and code."
                        }
                    },
                    "required": ["path"]
                }),
                ..Default::default()
            },
        ];

        if write_enabled {
            tools.push(ToolDefinition {
                name: "fs_write".into(),
                read_only: Some(false),
                open_world: None,
                policy: ToolPolicy::Ask,
                title: Some("Write File".into()),
                description: fs_write_description(&roots),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": fs_read_path_property_description(&roots),
                        },
                        "content": {
                            "type": "string",
                            "description": "Full file contents to write"
                        }
                    },
                    "required": ["path", "content"]
                }),
                ui: None,
            });
            tools.push(ToolDefinition {
                name: "fs_edit".into(),
                read_only: Some(false),
                open_world: None,
                policy: ToolPolicy::Ask,
                title: Some("Edit File".into()),
                description: fs_edit_description(&roots),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": fs_read_path_property_description(&roots),
                        },
                        "old_string": {
                            "type": "string",
                            "description": "Text to find in the file"
                        },
                        "new_string": {
                            "type": "string",
                            "description": "Replacement text"
                        },
                        "replace_all": {
                            "type": "boolean",
                            "default": false,
                            "description": "Replace every occurrence; otherwise old_string must occur exactly once"
                        },
                        "edits": {
                            "type": "array",
                            "description": "Several changes to this file in one call, instead of old_string and new_string: made in order, all or none",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "old_string": { "type": "string" },
                                    "new_string": { "type": "string" },
                                    "replace_all": { "type": "boolean" }
                                },
                                "required": ["old_string", "new_string"]
                            }
                        }
                    },
                    "required": ["path"]
                }),
                ui: None,
            });
        }

        tools
    }

    async fn invoke(&self, tool_name: &str, input: Value) -> Result<Value, ToolError> {
        self.invoke_in(tool_name, input, &SessionScope::global())
            .await
    }

    async fn invoke_in(
        &self,
        tool_name: &str,
        input: Value,
        scope: &SessionScope,
    ) -> Result<Value, ToolError> {
        let reach = self.core.reach(scope);
        match tool_name {
            "fs_search" => self.core.fs_search(input, &reach).await,
            "fs_read" => self.core.fs_read(input, &reach).await,
            "fs_write" => self.core.fs_write(input, &reach).await,
            "fs_edit" => self.core.fs_edit(input, &reach).await,
            _ => Err(ToolError::UnknownTool(tool_name.into())),
        }
    }

    async fn invoke_read_only_in(
        &self,
        tool_name: &str,
        input: Value,
        scope: &SessionScope,
    ) -> Result<Value, ToolError> {
        self.check_read_only(tool_name)?;
        self.invoke_in(tool_name, input, scope).await
    }
}

/// Characters of diff an overwrite reports.
const DIFF_CHARS: usize = 6_000;

/// A unified diff of an overwrite, cut to a size worth showing, or "unchanged".
fn compact_diff(before: &str, after: &str) -> String {
    if before == after {
        return "unchanged".into();
    }
    let diff = similar::TextDiff::from_lines(before, after);
    let text = diff.unified_diff().context_radius(2).to_string();
    if text.chars().count() <= DIFF_CHARS {
        return text;
    }
    let mut cut: String = crate::support::text::clip(&text, DIFF_CHARS);
    cut.push_str("\n… (diff cut)");
    cut
}

mod descriptions;
mod operations;
mod text_edits;
use descriptions::*;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod weak_model_tests;
