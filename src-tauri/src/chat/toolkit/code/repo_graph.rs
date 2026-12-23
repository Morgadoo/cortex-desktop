//! On-demand Code references. Never return source lines, file bodies or absolute paths.
use crate::chat::error::ChatError;
use regex::Regex;
use serde::Serialize;
use std::{
    path::Path,
    process::Stdio,
    time::{Duration, Instant},
};
use tokio::io::AsyncWriteExt;

const ENTRIES: usize = 5000;
const FILES: usize = 500;
const BYTES: u64 = 128 * 1024;
const TOTAL: u64 = 4 * 1024 * 1024;
const LIMIT: Duration = Duration::from_secs(3);

#[derive(Default, Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct RepoGraph {
    files: Vec<GraphFile>,
    truncated: bool,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct GraphFile {
    path: String,
    symbols: Vec<String>,
    imports: Vec<String>,
}

fn refused() -> ChatError {
    ChatError::Invalid(super::NOT_APPROVED.into())
}

fn visible(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    !name.starts_with('.')
        && !name.contains(['\\', ':'])
        && !name.chars().any(char::is_control)
        && !super::workspace::SKIP_DIRS.contains(&name.as_str())
        && !cortex_kernel::approval::code_auto::secret(&name)
        && ![
            "secret",
            "credential",
            "password",
            "private",
            "token",
            "api_key",
            "apikey",
            "id_rsa",
            "id_ed25519",
        ]
        .iter()
        .any(|part| name.contains(part))
        && !matches!(name.as_str(), "vendor" | "coverage" | "out")
        && !name.ends_with(".pfx")
}

fn candidates(root: &Path, end: Instant) -> (Vec<String>, bool) {
    let mut files = vec![];
    let mut walk = walkdir::WalkDir::new(root)
        .follow_root_links(false)
        .min_depth(1)
        .into_iter();
    let mut partial = false;
    for _ in 0..ENTRIES {
        if Instant::now() >= end {
            return (files, true);
        }
        let Some(entry) = walk.next() else {
            return (files, partial);
        };
        let Ok(entry) = entry else {
            partial = true;
            continue;
        };
        let path = entry.path();
        let safe = entry.file_name().to_str().is_some_and(visible)
            && !entry.path_is_symlink()
            && path.as_os_str().len() <= root.as_os_str().len() + 512;
        if entry.file_type().is_dir() {
            if !safe || entry.depth() >= 24 || path.join(".git").symlink_metadata().is_ok() {
                walk.skip_current_dir();
            }
        } else if safe && entry.file_type().is_file() {
            if let Some(rel) = path.strip_prefix(root).ok().and_then(Path::to_str) {
                files.push(rel.replace('\\', "/"));
            }
        }
    }
    (files, true)
}

// --no-index also excludes tracked files now covered by ignore rules. Output is a
// subset of the bounded input. Drain both pipes concurrently and kill on timeout.
async fn remove_ignored(root: &Path, files: &mut Vec<String>) -> Result<(), ChatError> {
    if files.is_empty() {
        return Ok(());
    }
    let args = ["check-ignore", "--no-index", "--stdin", "-z"];
    let mut git = super::git_in(root, &args, &[]).map_err(|_| refused())?;
    git.env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = tokio::process::Command::from(git)
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| refused())?;
    let mut stdin = child.stdin.take().ok_or_else(refused)?;
    let input = files.join("\0") + "\0";
    let (_, out) = tokio::try_join!(
        async move { stdin.write_all(input.as_bytes()).await },
        child.wait_with_output()
    )
    .map_err(|_| refused())?;
    if !matches!(out.status.code(), Some(0 | 1)) {
        return Err(refused());
    }
    let ignored: std::collections::HashSet<_> = out.stdout.split(|b| *b == 0).collect();
    files.retain(|p| !ignored.contains(p.as_bytes()));
    Ok(())
}

fn source(root: &Path, rel: &str, remaining: &mut u64, partial: &mut bool) -> Option<String> {
    let path = root.join(rel);
    if path.canonicalize().ok()? != path {
        return None;
    }
    let limit = BYTES.min(*remaining);
    if path.symlink_metadata().ok()?.len() > limit {
        *partial = true;
        return None;
    }
    let bytes = cortex_sandbox::read_beneath(root, rel, limit)?;
    *remaining = remaining.checked_sub(bytes.len() as u64)?;
    if bytes.contains(&0) {
        return None;
    }
    String::from_utf8(bytes).ok()
}

fn extract(root: &Path, files: Vec<String>, mut truncated: bool, end: Instant) -> RepoGraph {
    let declaration = Regex::new(r"(?-u)^(?:(?:pub(?:\(crate\))?|export|default|async|public|abstract|static)\s+)*(?:fn|def|function|class|type|interface|enum|trait|struct|const|func|mod)\s+([a-zA-Z_]\w{0,79})\b").unwrap();
    let import = Regex::new(r#"(?-u)^(?:use\s+|from\s+|import\s+(?:[a-zA-Z0-9_,{}* \t]*?\s+from\s+)?["']?|(?:const|let|var)\s+\w+\s*=\s*require\(["'])([\w@.][\w./:@-]{0,99})(?:["';,\s]|$)"#).unwrap();
    let mut remaining = TOTAL;
    let mut result = Vec::new();
    for path in files {
        if Instant::now() >= end || remaining == 0 || result.len() == FILES {
            truncated = true;
            break;
        }
        let Some(text) = source(root, &path, &mut remaining, &mut truncated) else {
            continue;
        };
        let mut file = GraphFile {
            path,
            symbols: vec![],
            imports: vec![],
        };
        if matches!(
            file.path.rsplit('.').next(),
            Some("rs" | "js" | "ts" | "jsx" | "tsx" | "py" | "go" | "java" | "mjs")
        ) {
            for line in text.lines() {
                if Instant::now() >= end || file.symbols.len() + file.imports.len() >= 32 {
                    truncated = true;
                    break;
                }
                let line = line.trim_start();
                if line.len() > 512 {
                    continue;
                }
                for (pattern, list) in [
                    (&declaration, &mut file.symbols),
                    (&import, &mut file.imports),
                ] {
                    if let Some(m) = pattern.captures(line) {
                        let name = &m[1];
                        if !name.contains(":/")
                            && !cortex_kernel::approval::code_auto::secret(name)
                            && !list.iter().any(|s| s == name)
                        {
                            list.push(name.to_owned());
                        }
                    }
                }
            }
        }
        result.push(file);
    }
    RepoGraph {
        files: result,
        truncated,
    }
}

pub(in crate::chat) async fn repo_graph(
    config: &Path,
    folders: &[crate::tools::allowed_folder::AllowedFolder],
    id: &str,
) -> Result<RepoGraph, ChatError> {
    let end = Instant::now() + LIMIT;
    let (config, folders, id) = (config.to_owned(), folders.to_vec(), id.to_owned());
    let scan = async move {
        let (root, mut files, partial) = tokio::task::spawn_blocking(move || {
            let repo = super::tasks::find_repo(&config, &id)?;
            let root = super::local_folder(&repo.path)?;
            if root != Path::new(&repo.path)
                || !root
                    .join(".git")
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_dir() || m.is_file())
            {
                return Err(refused());
            }
            super::check_worktree_source(&folders, &repo.path)?;
            let (mut files, partial) = candidates(&root, end);
            files.sort_unstable();
            Ok((root, files, partial))
        })
        .await
        .map_err(|_| refused())??;
        remove_ignored(&root, &mut files).await?;
        tokio::task::spawn_blocking(move || extract(&root, files, partial, end))
            .await
            .map_err(|_| refused())
    };
    tokio::time::timeout(LIMIT, scan).await.unwrap_or_else(|_| {
        Ok(RepoGraph {
            truncated: true,
            ..Default::default()
        })
    })
}

#[cfg(test)]
mod tests {
    use super::super::tasks::tests::{sh, World};
    use super::*;
    use std::fs;

    #[tokio::test]
    async fn only_approved_visible_files_and_identifiers() {
        let w = World::new().unwrap();
        let id = w.add().id;
        assert!(repo_graph(&w.config, &[], &id).await.is_err());
        assert!(repo_graph(&w.config, &w.approved, "../other")
            .await
            .is_err());
        let write = |p: &str, s: &str| fs::write(w.repo.join(p), s).unwrap();
        write(".gitignore", "ignored*\na.txt\n");
        write("lib.rs", "use crate::cart;\npub fn total() { }\n");
        write(
            "main.ts",
            "import { cart } from './cart';\nexport class Shop {}\n",
        );
        for p in [
            "ignored.rs",
            ".hidden",
            "private.txt",
            "credentials.json",
            "key.pem",
            "secret.ts",
        ] {
            write(p, "fixture");
        }
        fs::create_dir(w.repo.join("node_modules")).unwrap();
        write("node_modules/vendor.js", "fixture");
        write("binary", "\0");
        write("large", &"a".repeat(BYTES as usize + 1));
        fs::create_dir(w.repo.join("nested")).unwrap();
        sh(&w.repo.join("nested"), &["init", "-q"]);
        write("nested/file", "x");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&w.config, w.repo.join("outside")).unwrap();
            std::os::unix::fs::symlink(w.repo.join("lib.rs"), w.repo.join("alias")).unwrap();
        }
        let graph = repo_graph(&w.config, &w.approved, &id).await.unwrap();
        assert!(graph.truncated);
        assert_eq!(
            graph
                .files
                .iter()
                .map(|f| f.path.as_str())
                .collect::<Vec<_>>(),
            ["lib.rs", "main.ts"]
        );
        assert_eq!(graph.files[0].symbols, ["total"]);
        assert_eq!(graph.files[0].imports, ["crate::cart"]);
        assert_eq!(graph.files[1].imports, ["./cart"]);
        assert_eq!(graph.files[1].symbols, ["Shop"]);
    }

    #[test]
    fn deterministic_limits() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let text = (0..60)
            .map(|i| format!("fn f{i}() {{}}\n"))
            .collect::<String>();
        fs::write(root.join("test.rs"), text).unwrap();
        let input = vec!["test.rs".to_owned(); FILES + 1];
        let expired = extract(&root, input.clone(), false, Instant::now());
        assert!(expired.files.is_empty() && expired.truncated);
        let map = extract(
            &root,
            input,
            false,
            Instant::now() + Duration::from_secs(60),
        );
        assert!(map.truncated);
        assert_eq!(map.files.len(), FILES);
        assert_eq!(map.files[0].symbols.len(), 32);
    }
}
