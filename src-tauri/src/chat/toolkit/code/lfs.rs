//! The files of Git LFS go to the server before a push of the app: its Git runs no hooks, so
//! Git LFS's own `pre-push` never runs, and the server would hold pointers without content.
//!
//! `git-lfs` runs with the person's credentials and the network, so it is given an empty folder in
//! place of the files ([`without_files`]) and opens none of them. It takes the content from the
//! Git folder, by the pointers of what was committed, and `.lfsconfig` as it is staged or
//! committed. The rest asks Git for commits and settings, which opens no file either.

use std::ffi::OsString;
use std::io::{Read as _, Write as _};
use std::path::Path;
use std::process::{Command, Output, Stdio};

use cortex_machines::task_shell::{
    limit_programs, unclear_setting, worktree_git, worktree_git_knowing,
};

use super::folder_git::without_files;
use crate::chat::error::ChatError;
use url::Position::{AfterHost, AfterPort, BeforeHost, BeforePath};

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
    let nowhere = tempfile::tempdir().map_err(ChatError::internal)?;
    let lfs = Lfs {
        dir,
        nowhere: nowhere.path(),
    };
    // `git-lfs` connects by itself, so it does not start with one of these.
    if let Some(setting) = unclear_setting(dir, &without_files(dir, lfs.nowhere)?) {
        return refuse(super::unclear_note(ui_text).replace("{0}", &setting));
    }
    if !set_up(&lfs)? {
        return refuse(ui_text("This push holds files kept by Git LFS, which is not set up for you, so nothing was pushed. Run “git lfs install” and try again."));
    }
    if let Some((to, plain)) = destination(&lfs, ui_text)?.1 {
        // The project chose this text: it goes into a command only when it is a plain host.
        let note = if plain {
            ui_text("This project sends its Git LFS files to {0}, which is not the server of the push, so nothing was pushed. If you trust it, run “git config --global --add cortex.lfsHost {0}” and try again.")
        } else {
            ui_text("This project sends its Git LFS files to “{0}”, which is not the server of the push and is not an ordinary address, so nothing was pushed.")
        };
        let to: String = to.chars().filter(|c| !c.is_control()).take(200).collect();
        return refuse(note.replace("{0}", &to));
    }
    let mut ids: Vec<&str> = pointers.iter().map(|p| p.oid.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    for some in ids.chunks(AT_ONCE) {
        let mut said = match lfs.upload(some)? {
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
            .filter(|p| !lfs.fetch(p))
            .collect();
        if lost.is_empty() {
            match lfs.upload(some)?.map_err(ChatError::internal)? {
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
        let note = note.replace("{0}", &names.join(", "));
        return refuse(super::said("git", &said.stderr, Some(&note)));
    }
    Ok(())
}

/// The LFS pointers among the files that the commits of `range` bring.
fn pointers(dir: &Path, branch: &str, range: Range) -> Result<Vec<Pointer>, ChatError> {
    let chat = branch == "HEAD";
    let heads = if chat { "" } else { "refs/heads/" };
    let own = if chat { "cortex/*" } else { branch };
    let tip = format!("{heads}{branch}");
    let exclude = format!("--exclude=origin/{own}");
    // In a partial clone, what is not here came from the server; a pointer committed here is here.
    let partial = "--missing=allow-promisor";
    let mut args = vec!["rev-list", "--objects", partial, &tip, "--not"];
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
        return Err(ChatError::Invalid(super::said("git", &out.stderr, None)));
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

/// A line that the app's Git prints for `args`; `None` when there is nothing of that name. It
/// works with the folders that `git-lfs` gets, as settings can go by them.
fn ask(lfs: &Lfs, args: &[&str]) -> Result<Option<String>, ChatError> {
    let places = without_files(lfs.dir, lfs.nowhere)?;
    let mut git = worktree_git_knowing(lfs.dir, args, "HEAD", None, &places);
    let out = git.output().map_err(ChatError::internal)?;
    match out.status.code() {
        Some(0) => Ok(Some(String::from_utf8_lossy(&out.stdout).trim().into())),
        // Also for a file of the project that Git cannot read, but then it says so.
        Some(1) if out.stderr.is_empty() => Ok(None),
        _ => Err(ChatError::Invalid(super::said("git", &out.stderr, None))),
    }
}

/// `git-lfs` for the repository of `dir`, with `nowhere`, an empty folder, in place of its files.
struct Lfs<'a> {
    dir: &'a Path,
    nowhere: &'a Path,
}

impl Lfs<'_> {
    /// `git-lfs` itself, never `git lfs`: without the program, that would take an alias of the
    /// repository.
    fn command(&self) -> Result<Command, ChatError> {
        let mut command = Command::new(program());
        command.current_dir(self.dir);
        #[cfg(test)]
        command
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("XDG_CONFIG_HOME", "/dev/null");
        let places = without_files(self.dir, self.nowhere)?;
        limit_programs(&mut command, self.dir, &places);
        let mut parameters = OsString::from("'lfs.allowincompletepush=false' ");
        parameters.push(std::env::var_os("GIT_CONFIG_PARAMETERS").unwrap_or_default());
        command
            .env("LC_ALL", "C")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GCM_INTERACTIVE", "never")
            // A repository may ask to push without the files it cannot find.
            .env("GIT_CONFIG_PARAMETERS", parameters);
        Ok(command)
    }

    fn upload(&self, ids: &[&str]) -> Result<std::io::Result<Output>, ChatError> {
        let mut command = self.command()?;
        command
            .args(["push", "--object-id", "origin"])
            .args(ids)
            .stdin(Stdio::null());
        Ok(command.output())
    }

    /// Whether the content of `pointer` is here now: fetched when it was not.
    fn fetch(&self, pointer: &Pointer) -> bool {
        let Ok(mut command) = self.command() else {
            return false;
        };
        command
            .arg("smudge")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let Ok(mut child) = command.spawn() else {
            return false;
        };
        // A pointer is far smaller than a pipe holds, so this does not wait for the reading.
        let _ = child
            .stdin
            .take()
            .expect("piped")
            .write_all(&pointer.content);
        // The content is as large as the file: only its start is kept, to know it is not the
        // pointer again, and the rest is dropped.
        let mut content = child.stdout.take().expect("piped");
        let mut start = Vec::new();
        let read = (&mut content)
            .take(POINTER.len() as u64)
            .read_to_end(&mut start)
            .and_then(|_| std::io::copy(&mut content, &mut std::io::sink()));
        let done = child.wait().is_ok_and(|status| status.success());
        done && read.is_ok() && start != POINTER
    }
}

/// Whether the app's Git has a filter for Git LFS here. It is told an empty one in place of a
/// program that only the repository names.
fn set_up(lfs: &Lfs) -> Result<bool, ChatError> {
    let clean = ask(lfs, &["config", "--get", "filter.lfs.clean"])?;
    Ok(clean.is_some_and(|clean| !clean.is_empty()))
}

/// Where the LFS files of a push of `branch` go, when Git LFS makes that of no push address.
pub(super) fn apart(dir: &Path, branch: &str, ui_text: Say) -> Result<Option<String>, ChatError> {
    // As in [`send`], those that an earlier push of the app's own branches left behind too.
    if pointers(dir, branch, Range::Made(Some("--exclude=origin/ai/*")))?.is_empty() {
        return Ok(None);
    }
    let nowhere = tempfile::tempdir().map_err(ChatError::internal)?;
    let nowhere = nowhere.path();
    Ok(destination(&Lfs { dir, nowhere }, ui_text)?.0)
}

type Say<'a> = &'a dyn Fn(&str) -> String;
type Destination = (Option<String>, Option<(String, bool)>);

/// The address for LFS files alone, for [`apart`]. Then the server and whether it is a plain host,
/// when it is not the push's and the person's `lfs.url` or `cortex.lfsHost` does not allow it.
fn destination(lfs: &Lfs, ui_text: Say) -> Result<Destination, ChatError> {
    // As Git LFS takes them: the first of these that is set, else the remote's own address.
    let keys = [
        "lfs.pushurl",
        "lfs.url",
        "remote.origin.lfspushurl",
        "remote.origin.lfsurl",
    ];
    // The project's file as it is staged, else committed: Git LFS sees no other here.
    let mut file = ":.lfsconfig";
    if ask(lfs, &["rev-parse", "--verify", "-q", file])?.is_none() {
        file = "HEAD:.lfsconfig";
    }
    let there = ask(lfs, &["rev-parse", "--verify", "-q", file])?.is_some();
    let mut found = None;
    for key in keys
        .into_iter()
        .chain(["remote.origin.pushurl", "remote.origin.url"])
    {
        let own = key.contains("lfs");
        if let Some(line) = ask(lfs, &["config", "--show-scope", "--get", key])? {
            let (scope, url) = line.split_once('\t').unwrap_or_default();
            found = Some((url.to_string(), own && theirs(scope), own));
        } else if there && own && key != "remote.origin.lfspushurl" {
            // That one it ignores in this file.
            let url = ask(lfs, &["config", "--blob", file, "--get", key])?;
            found = url.map(|url| (url, false, own));
        }
        if found.is_some() {
            break;
        }
    }
    let Some((url, own, named)) = found else {
        return Ok((None, None));
    };
    let (url, own_rule) = rewritten(lfs, url, ui_text)?;
    // The push itself goes from the checkout.
    let pushes = ["remote", "get-url", "--push", "--all", "origin"];
    let pushes = read(lfs.dir, &pushes, Vec::new())?;
    let pushes = String::from_utf8_lossy(&pushes);
    let git = ask(lfs, &["config", "--get", "lfs.gitprotocol"])?.unwrap_or_default();
    let at = by_ssh(&url, &git).unwrap_or_else(|| endpoint(&url, &git, named));
    let made = |push| endpoint(push, &git, false) == at || by_ssh(push, &git).as_ref() == Some(&at);
    let apart = (!pushes.lines().any(made)).then(|| super::without_credentials(&at));
    let to = server(&url, &git);
    // Git takes `a/b:c` for a folder. So does Git LFS, but only for one that is there.
    let start = url.split(':').next().unwrap_or_default();
    let folder = start == url || start.contains('/') && lfs.dir.join(&url).is_dir();
    let same = pushes.lines().any(|push| match (&to, server(push, &git)) {
        (Some(to), Some(push)) => is_that_of(to, &push),
        _ => url == push && (url.starts_with("file://") || folder),
    });
    if same || own && own_rule {
        return Ok((apart, None));
    }
    // A folder on this computer has no host to allow: the address says which.
    let plain = to.as_ref().is_some_and(|(_, host, _)| plain_host(host));
    let to = to.map_or_else(|| super::without_credentials(&url), |to| name(&to));
    let allowed = ask(
        lfs,
        &["config", "--show-scope", "--get-all", "cortex.lfshost"],
    )?
    .unwrap_or_default()
    .lines()
    .filter_map(|line| line.split_once('\t'))
    .any(|(scope, value)| theirs(scope) && value.eq_ignore_ascii_case(&to));
    Ok((apart, (!allowed).then_some((to, plain))))
}

/// Whether a setting of this scope is the person's own, not the repository's.
fn theirs(scope: &str) -> bool {
    matches!(scope, "global" | "system")
}

/// `url` as Git LFS rewrites an address it uploads to: by the longest `url.*.pushInsteadOf`
/// prefix, else the longest `insteadOf` one. With it, whether the rule is the person's own,
/// true when there is none.
fn rewritten(lfs: &Lfs, url: String, ui_text: Say) -> Result<(String, bool), ChatError> {
    let pattern = r"^url\..*\.(push)?insteadof$";
    let args = ["config", "-z", "--show-scope", "--get-regexp", pattern];
    let rules = ask(lfs, &args)?.unwrap_or_default();
    for suffix in [".pushinsteadof", ".insteadof"] {
        let mut parts = rules.split('\0');
        let fitting = std::iter::from_fn(|| Some((parts.next()?, parts.next()?)))
            .filter_map(|(scope, rule)| {
                let (key, prefix) = rule.split_once('\n')?;
                let base = key.strip_prefix("url.")?.strip_suffix(suffix)?;
                (!prefix.is_empty() && url.starts_with(prefix)).then_some((prefix, base, scope))
            })
            .collect::<Vec<_>>();
        if let Some(&(prefix, base, scope)) = fitting.iter().max_by_key(|rule| rule.0.len()) {
            // Git LFS takes any one of these, not always the same.
            if fitting.iter().any(|it| it.0 == prefix && it.1 != base) {
                return Err(ChatError::Invalid(ui_text("Two insteadOf or pushInsteadOf rules in the Git settings lead the Git LFS files of this push to different addresses, so Cortex cannot tell where they would go and nothing was pushed. Remove one of them and try again.")));
            }
            return Ok((format!("{base}{}", &url[prefix.len()..]), theirs(scope)));
        }
    }
    Ok((url, true))
}

/// `https`, `http` or `ssh`, the host in lower case, and the port unless it is the usual one.
type Server = (String, String, Option<u16>);

/// What Git LFS asks: `url`, or what it makes of a repository's where no setting `named` it.
fn endpoint(url: &str, git: &str, named: bool) -> String {
    let Some(at) = parsed(url, git) else {
        return url.into();
    };
    let ssh = at.scheme() == "ssh";
    let by = if ssh { "https" } else { at.scheme() };
    let host = &at[BeforeHost..if ssh { AfterHost } else { AfterPort }];
    let path = at[BeforePath..].trim_matches('/');
    let made = format!("{}.git/info/lfs", path.strip_suffix(".git").unwrap_or(path));
    let path = if named { path } else { &made };
    format!("{by}://{}/{path}", host.to_lowercase())
}

/// `url` without its user name where Git LFS goes there by SSH, with the port unless it is 22.
fn by_ssh(url: &str, git: &str) -> Option<String> {
    let mut at = parsed(url, git).filter(|at| at.scheme() == "ssh")?;
    let _ = at.set_port(at.port().filter(|port| *port != 22));
    let whole = url.contains("://").then(|| at.as_str());
    Some(super::without_credentials(whole.unwrap_or(url)))
}

/// Where Git LFS goes for `url`, with `git` in place of `git://`; `None` for a folder, and where
/// it could read another host than Git or goes there in no usual way.
fn parsed(url: &str, git: &str) -> Option<url::Url> {
    let (by, rest) = match url.split_once("://") {
        Some(("git", rest)) => (git, rest.into()),
        Some(("git+ssh" | "ssh+git", rest)) => ("ssh", rest.into()),
        Some((by, rest)) => (by, rest.to_string()),
        None if url.split(':').nth(1) == Some("") => return None, // For Git, a program's name.
        // `user@host:path`
        None => ("ssh", url.replacen(':', "/", 1)),
    };
    url.split('/').next()?.find(':')?;
    let host = rest.split(['/', '?', '#']).next()?;
    let odd = |c: char| !c.is_ascii_graphic() || c == '\\';
    let odd = host.is_empty() || host.contains(odd) || host.rsplit('@').next()?.contains('%');
    let url = url::Url::parse(&format!("{by}://{rest}")).ok()?;
    (!odd && matches!(url.scheme(), "https" | "http" | "ssh")).then_some(url)
}

fn server(url: &str, git: &str) -> Option<Server> {
    let url = parsed(url, git)?;
    let port = url.port().filter(|p| (url.scheme(), *p) != ("ssh", 22));
    Some((url.scheme().into(), url.host_str()?.to_lowercase(), port))
}

/// Whether files for `to` stay with the server of `push`, no less protected. From `ssh`, Git LFS
/// goes to `https` at its usual port by itself.
fn is_that_of(to: &Server, push: &Server) -> bool {
    let port = to.2.map_or(push.0 == "ssh", |_| to.2 == push.2);
    to == push || to.0 == "https" && to.1 == push.1 && port
}

/// Its name in `cortex.lfsHost`. Plain `http` and an unusual port have to be said.
fn name((by, host, port): &Server) -> String {
    let http = if by == "http" { "http://" } else { "" };
    let alone = || format!("{http}{}", host.trim_matches(['[', ']']));
    port.map_or_else(alone, |port| format!("{http}{host}:{port}"))
}

/// Whether `host` is a name or an IPv6 address that means nothing else in a command line.
fn plain_host(host: &str) -> bool {
    let host = host.trim_matches(['[', ']']);
    let name = |b: u8| b.is_ascii_alphanumeric() || b == b'.' || b == b'-';
    host.parse::<std::net::Ipv6Addr>().is_ok()
        || (!host.is_empty() && !host.starts_with('-') && host.bytes().all(name))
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
