//! The files of Git LFS go to the server before a push of the app: its Git runs no hooks, so
//! Git LFS's own `pre-push` never runs, and the server would hold pointers without content.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use cortex_machines::task_shell::{limit_programs, worktree_git};

use crate::chat::error::ChatError;

/// A pointer file is smaller than this (Git LFS's own limit).
const POINTER_BYTES: u64 = 1024;
const POINTER: &[u8] = b"version https://git-lfs.github.com/spec/v1\n";
/// Objects named to one run of `git-lfs`, well within a command line.
const AT_ONCE: usize = 200;

/// Which commits of the branch are looked at.
pub(super) enum Range<'a> {
    /// What this push sends.
    Push,
    /// A branch the app made: everything since `base`, so files that an earlier push left
    /// behind go too.
    Made(Option<&'a str>),
}

struct Pointer {
    oid: String,
    path: String,
    content: Vec<u8>,
}

/// Sends the LFS files of `branch` to the server of `origin`. On an error nothing may be pushed.
pub(super) fn send(
    dir: &Path,
    branch: &str,
    range: Range,
    ui_text: &dyn Fn(&str) -> String,
) -> Result<(), ChatError> {
    let pointers = pointers(dir, branch, range)?;
    if pointers.is_empty() {
        return Ok(());
    }
    let refuse = |message: String| Err(ChatError::Invalid(message));
    let program = program();
    if !set_up(dir) {
        return refuse(ui_text("This push holds files kept by Git LFS, which is not set up for you, so nothing was pushed. Run “git lfs install” and try again."));
    }
    if let Some(elsewhere) = elsewhere(dir) {
        let note = ui_text("This project sends its Git LFS files to {0}, which is not the server of the push, so nothing was pushed. If you trust it, run “git config --global --add cortex.lfsHost {0}” and try again.");
        return refuse(note.replace("{0}", &elsewhere));
    }
    let mut ids: Vec<&str> = pointers.iter().map(|p| p.oid.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    for some in ids.chunks(AT_ONCE) {
        let mut said = match upload(dir, &program, some) {
            Ok(out) if out.status.success() => continue,
            Ok(out) => out,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return refuse(ui_text("This push holds files kept by Git LFS, which is not installed, so nothing was pushed. Install Git LFS and try again."));
            }
            Err(e) => return Err(ChatError::internal(e)),
        };
        // Content that is not here may be on the server: fetched, then sent again.
        let of_these = |p: &&Pointer| some.contains(&p.oid.as_str());
        let lost: Vec<&Pointer> = pointers
            .iter()
            .filter(of_these)
            .filter(|p| !fetch(dir, &program, p))
            .collect();
        if lost.is_empty() {
            match upload(dir, &program, some).map_err(ChatError::internal)? {
                out if out.status.success() => continue,
                out => said = out,
            }
        }
        let failed: Vec<&Pointer> = if lost.is_empty() {
            pointers.iter().filter(of_these).collect()
        } else {
            lost
        };
        let mut names: Vec<&str> = failed.iter().take(5).map(|p| p.path.as_str()).collect();
        if failed.len() > names.len() {
            names.push("…");
        }
        let note = ui_text("Git LFS could not send {0}, so nothing was pushed. Check the connection, or get the files with “git lfs fetch --all origin”, and try again.");
        let said = String::from_utf8_lossy(&said.stderr);
        return refuse(format!(
            "{}\n{}",
            note.replace("{0}", &names.join(", ")),
            said.trim()
        ));
    }
    Ok(())
}

/// The LFS pointers among the files that the commits of `range` bring.
fn pointers(dir: &Path, branch: &str, range: Range) -> Result<Vec<Pointer>, ChatError> {
    let tip = format!("refs/heads/{branch}");
    let exclude = format!("--exclude=origin/{branch}");
    let mut args = vec!["rev-list", "--objects", &tip, "--not"];
    if let Range::Made(base) = range {
        args.extend(base);
        args.push(&exclude);
    }
    args.push("--remotes=origin");
    let listed = read(dir, &args, Vec::new())?;
    let check = "--batch-check=%(objecttype) %(objectsize) %(objectname) %(rest)";
    let checked = read(dir, &["cat-file", check], listed)?;
    let checked = String::from_utf8_lossy(&checked);
    let small: Vec<(&str, &str)> = checked
        .lines()
        .filter_map(|line| {
            let mut fields = line.splitn(4, ' ');
            let (kind, size) = (fields.next()?, fields.next()?);
            let id = fields.next()?;
            let small = kind == "blob" && size.parse::<u64>().is_ok_and(|n| n < POINTER_BYTES);
            small.then(|| (id, fields.next().unwrap_or_default()))
        })
        .collect();
    if small.is_empty() {
        return Ok(Vec::new());
    }
    let asked: String = small.iter().map(|(id, _)| format!("{id}\n")).collect();
    let contents = read(dir, &["cat-file", "--batch"], asked.into_bytes())?;
    let mut rest = contents.as_slice();
    let mut found = Vec::new();
    // Each object is a line `<id> blob <size>`, its bytes and a newline.
    for (_, path) in small {
        let end = rest.iter().position(|b| *b == b'\n');
        let size = end.and_then(|end| {
            let header = std::str::from_utf8(&rest[..end]).ok()?;
            header.rsplit(' ').next()?.parse::<usize>().ok()
        });
        let (Some(end), Some(size)) = (end, size) else {
            return Err(ChatError::internal("Git's list of files ended early"));
        };
        let content = &rest[end + 1..end + 1 + size];
        rest = &rest[end + 2 + size..];
        if !content.starts_with(POINTER) {
            continue;
        }
        let oid = String::from_utf8_lossy(content)
            .lines()
            .find_map(|line| line.strip_prefix("oid sha256:"))
            .filter(|oid| oid.len() == 64 && oid.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(str::to_owned);
        if let Some(oid) = oid {
            found.push(Pointer {
                oid,
                path: path.into(),
                content: content.into(),
            });
        }
    }
    Ok(found)
}

/// Git's output for `args`, with `input` on its standard input.
fn read(dir: &Path, args: &[&str], input: Vec<u8>) -> Result<Vec<u8>, ChatError> {
    let out = with_input(worktree_git(dir, args).env("LC_ALL", "C"), input)
        .map_err(ChatError::internal)?;
    if !out.status.success() {
        return Err(ChatError::Invalid(
            String::from_utf8_lossy(&out.stderr).trim().into(),
        ));
    }
    Ok(out.stdout)
}

fn with_input(command: &mut Command, input: Vec<u8>) -> std::io::Result<Output> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().expect("piped");
    // Written beside the reading, as the output can fill its pipe first.
    let writer = std::thread::spawn(move || stdin.write_all(&input));
    let out = child.wait_with_output()?;
    let _ = writer.join();
    Ok(out)
}

/// A line that the app's Git prints for `args`; `None` when it fails.
fn ask(dir: &Path, args: &[&str]) -> Option<String> {
    let out = worktree_git(dir, args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// `git-lfs` itself, never `git lfs`: without the program, that would take an alias of the
/// repository.
fn lfs(dir: &Path, program: &Path) -> Command {
    let mut command = Command::new(program);
    command.current_dir(dir);
    #[cfg(test)]
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("XDG_CONFIG_HOME", "/dev/null");
    limit_programs(&mut command, dir);
    command
        .env("LC_ALL", "C")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        // A repository may ask to push without the files it cannot find.
        .env("GIT_CONFIG_PARAMETERS", "'lfs.allowincompletepush=false'");
    command
}

fn upload(dir: &Path, program: &Path, ids: &[&str]) -> std::io::Result<Output> {
    lfs(dir, program)
        .args(["push", "--object-id", "origin"])
        .args(ids)
        .stdin(Stdio::null())
        .output()
}

/// Whether the content of `pointer` is here now.
fn fetch(dir: &Path, program: &Path, pointer: &Pointer) -> bool {
    let mut command = lfs(dir, program);
    command.arg("smudge");
    with_input(&mut command, pointer.content.clone())
        .is_ok_and(|out| out.status.success() && !out.stdout.starts_with(POINTER))
}

/// Whether Git LFS is what the app's Git would run here: the person's own settings name it, or
/// the repository's in the form of `git lfs install --local`.
fn set_up(dir: &Path) -> bool {
    let args = ["config", "--show-scope", "--get", "filter.lfs.clean"];
    ask(dir, &args).is_some_and(|line| {
        line.split_once('\t').is_some_and(|(scope, clean)| {
            matches!(scope, "global" | "system") || clean == "git-lfs clean -- %f"
        })
    })
}

/// The server, when the settings send the LFS files to another one than the push goes to, and
/// the person has not allowed it: their own `lfs.url` or `cortex.lfsHost`.
fn elsewhere(dir: &Path) -> Option<String> {
    // As Git LFS takes them: the first of these that is set, else the remote's own address.
    let keys = [
        "lfs.pushurl",
        "lfs.url",
        "remote.origin.lfspushurl",
        "remote.origin.lfsurl",
    ];
    let file = dir.join(".lfsconfig");
    let file = file.to_str()?;
    let in_file = |key: &str| {
        if Path::new(file).exists() {
            ask(dir, &["config", "-f", file, "--get", key])
        } else {
            [":.lfsconfig", "HEAD:.lfsconfig"]
                .iter()
                .find_map(|blob| ask(dir, &["config", "--blob", blob, "--get", key]))
        }
    };
    let (url, theirs) =
        keys.iter().find_map(
            |key| match ask(dir, &["config", "--show-scope", "--get", key]) {
                Some(line) => {
                    let (scope, url) = line.split_once('\t')?;
                    Some((url.to_string(), matches!(scope, "global" | "system")))
                }
                None => in_file(key).map(|url| (url, false)),
            },
        )?;
    if theirs {
        return None;
    }
    let url = rewritten(dir, url);
    let push = ask(dir, &["remote", "get-url", "--push", "origin"])?;
    let (to, host) = (host_of(&url), host_of(&push));
    if to == host {
        return None;
    }
    // A folder on this computer has no host to allow: the address says which.
    let to = to.unwrap_or(url);
    let allowed = ask(
        dir,
        &["config", "--show-scope", "--get-all", "cortex.lfshost"],
    )
    .unwrap_or_default()
    .lines()
    .filter_map(|line| line.split_once('\t'))
    .any(|(scope, value)| matches!(scope, "global" | "system") && value.eq_ignore_ascii_case(&to));
    (!allowed).then_some(to)
}

/// `url` as `url.<base>.insteadOf` rewrites it.
fn rewritten(dir: &Path, url: String) -> String {
    let rules = ask(dir, &["config", "--get-regexp", r"^url\..*\.insteadof$"]).unwrap_or_default();
    let best = rules
        .lines()
        .filter_map(|line| {
            let (key, prefix) = line.split_once(' ')?;
            let base = key.strip_prefix("url.")?.strip_suffix(".insteadof")?;
            url.starts_with(prefix).then_some((prefix, base))
        })
        .max_by_key(|(prefix, _)| prefix.len());
    match best {
        Some((prefix, base)) => format!("{base}{}", &url[prefix.len()..]),
        None => url,
    }
}

/// The host of an address, in lower case; `None` for a folder on this computer.
fn host_of(url: &str) -> Option<String> {
    let authority = match url.split_once("://") {
        Some(("file", _)) => return None,
        Some((_, rest)) => rest.split('/').next()?,
        // `user@host:path`
        None => {
            let (before, _) = url.split_once(':')?;
            if before.contains('/') {
                return None;
            }
            before
        }
    };
    let host = authority.rsplit('@').next()?;
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next()?,
        None => host.split(':').next()?,
    };
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

fn program() -> std::path::PathBuf {
    #[cfg(test)]
    if let Some(program) = tests::PROGRAM.with_borrow(Clone::clone) {
        return program;
    }
    "git-lfs".into()
}

#[cfg(all(test, unix))]
mod tests;
