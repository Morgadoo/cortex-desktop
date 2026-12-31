//! The helper that runs inside an isolation, started here as the isolation starts it.
#![cfg(target_os = "linux")]

use std::io::{Read as _, Write as _};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

const RELAY: &str = env!("CARGO_BIN_EXE_cortex-package-relay");
/// Asks through the proxy that the command was given, and prints what comes back.
const ASK: &str = r#"exec 3<>"/dev/tcp/127.0.0.1/${HTTPS_PROXY##*:}"; echo "$0" >&3; cat <&3"#;

/// A stand-in for the store: it answers each connection with its first line and closes.
fn store(folder: &Path) -> PathBuf {
    let path = folder.join("socket");
    let listener = UnixListener::bind(&path).unwrap();
    std::thread::spawn(move || {
        for mut tool in listener.incoming().flatten() {
            let mut said = [0; 100];
            let read = tool.read(&mut said).unwrap_or(0);
            let _ = tool.write_all(&[b"store: ", &said[..read]].concat());
        }
    });
    path
}

/// The relays that pass to `socket`; they are ended when this is dropped.
struct Left<'a>(&'a Path);

impl Left<'_> {
    fn relays(&self) -> Vec<String> {
        let with = |pid: &String| {
            let words = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
            let words = String::from_utf8_lossy(&words).into_owned();
            words.starts_with("cortex-package-relay\0") && words.contains(self.0.to_str().unwrap())
        };
        let entries = std::fs::read_dir("/proc").unwrap().flatten();
        let names = entries.filter_map(|entry| entry.file_name().into_string().ok());
        names.filter(with).collect()
    }
}

impl Drop for Left<'_> {
    fn drop(&mut self) {
        for pid in self.relays() {
            let _ = Command::new("kill").args(["-9", &pid]).status();
        }
    }
}

fn run(socket: &Path, words: &[&str]) -> Output {
    let mut command = Command::new(RELAY);
    command.arg(socket).args(words).env_remove("HTTPS_PROXY");
    command.output().unwrap()
}

#[test]
fn a_command_reaches_the_store_through_its_proxy() {
    let folder = tempfile::tempdir().unwrap();
    let socket = store(folder.path());
    let _left = Left(&socket);
    let out = run(&socket, &["bash", "-c", ASK, "hello"]);
    assert_eq!(out.stdout, b"store: hello\n", "{out:?}");
    let same = run(
        &socket,
        &["sh", "-c", r#"test "$HTTPS_PROXY" = "$https_proxy""#],
    );
    assert!(same.status.success());
}

#[test]
fn the_command_is_as_without_the_relay() {
    let folder = tempfile::tempdir().unwrap();
    let socket = store(folder.path());
    let _left = Left(&socket);
    assert_eq!(run(&socket, &["sh", "-c", "exit 7"]).status.code(), Some(7));
    use std::os::unix::process::ExitStatusExt as _;
    let killed = run(&socket, &["sh", "-c", "kill -9 $$"]);
    assert_eq!(killed.status.signal(), Some(9));
    let missing = run(&socket, &["no-such-program-here"]);
    assert_eq!(missing.status.code(), Some(127));
    // It has no child that it did not start, and an argument is never read by a shell.
    let children = "read -r kids < /proc/$$/task/$$/children; printf '%s|%s' \"$kids\" \"$1\"";
    let out = run(&socket, &["sh", "-c", children, "sh", "$(echo x) *"]);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "|$(echo x) *");
}

#[test]
fn the_output_ends_with_the_command() {
    let folder = tempfile::tempdir().unwrap();
    let socket = store(folder.path());
    let left = Left(&socket);
    let since = Instant::now();
    // `output` waits until nobody holds the pipes.
    let out = run(&socket, &["echo", "done"]);
    assert_eq!(out.stdout, b"done\n");
    assert!(since.elapsed() < Duration::from_secs(10));
    assert_eq!(left.relays().len(), 1);
}

#[test]
fn without_a_store_the_connection_closes_and_the_command_still_runs() {
    let folder = tempfile::tempdir().unwrap();
    let socket = folder.path().join("nobody");
    let _left = Left(&socket);
    let out = run(
        &socket,
        &["bash", "-c", &format!("{ASK}; echo ran"), "hello"],
    );
    assert!(out.stdout.ends_with(b"ran\n"), "{out:?}");
    assert!(!String::from_utf8_lossy(&out.stdout).contains("store"));
    let quiet = run(
        &socket,
        &["sh", "-c", "test -z \"$HTTPS_PROXY\" && echo ran"],
    );
    assert_eq!(
        (quiet.stdout.as_slice(), quiet.stderr.as_slice()),
        (&b"ran\n"[..], &b""[..])
    );
}
