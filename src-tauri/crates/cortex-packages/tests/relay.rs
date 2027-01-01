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

/// A command can open as many as it likes; each that is passed on takes two threads outside its
/// own count.
#[test]
fn only_so_many_connections_are_open_and_the_others_wait() {
    let folder = tempfile::tempdir().unwrap();
    let socket = folder.path().join("socket");
    let listener = UnixListener::bind(&socket).unwrap();
    let (comes, came) = std::sync::mpsc::channel();
    // It keeps each one open until the tool closes it, and says that it came.
    std::thread::spawn(move || {
        for mut tool in listener.incoming().flatten() {
            let comes = comes.clone();
            std::thread::spawn(move || {
                let mut said = [0];
                if tool.read(&mut said).unwrap_or(0) == 1 {
                    let _ = comes.send(());
                    let _ = tool.read(&mut said);
                }
            });
        }
    });
    let left = Left(&socket);
    let out = run(&socket, &["sh", "-c", "printf %s \"${HTTPS_PROXY##*:}\""]);
    let port: u16 = String::from_utf8(out.stdout).unwrap().parse().unwrap();
    let open = |_| {
        let mut tool = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        tool.write_all(b"x").unwrap();
        tool
    };
    let mut tools: Vec<_> = (0..100).map(open).collect();
    let next = |limit| came.recv_timeout(Duration::from_millis(limit)).is_ok();
    for at in 0..64 {
        assert!(next(20_000), "{at}");
    }
    assert!(!next(500), "more than 64 at once");
    let relay = &left.relays()[0];
    let threads = std::fs::read_dir(format!("/proc/{relay}/task")).unwrap();
    assert!(threads.count() <= 1 + 2 * 64);
    // As one closes, one that waited goes on; at the end none was lost.
    for at in 64..100 {
        tools.remove(0);
        assert!(next(20_000), "{at}");
    }
}

/// The first connection tells the store that the tools can connect ("way opened").
#[test]
fn it_comes_to_the_store_only_when_the_tools_can_connect() {
    let folder = tempfile::tempdir().unwrap();
    let socket = folder.path().join("socket");
    let listener = UnixListener::bind(&socket).unwrap();
    let (comes, came) = std::sync::mpsc::channel();
    let path = socket.clone();
    std::thread::spawn(move || {
        let _first = listener.accept().unwrap();
        // The relay runs by then, and holds the port that it listens on.
        comes.send(Left(&path).relays().len()).unwrap();
        std::mem::forget(listener);
    });
    let _left = Left(&socket);
    let out = run(&socket, &["sh", "-c", "test -n \"$HTTPS_PROXY\""]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(came.recv_timeout(Duration::from_secs(20)), Ok(1));
}
