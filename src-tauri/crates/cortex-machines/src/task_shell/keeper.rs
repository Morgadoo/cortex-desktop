//! What ends an isolated command with everything it started: when it is told to, when it is
//! dropped, and when the app is gone, whatever moment that is.
//!
//! The process that the app starts is not the one to end. Bubblewrap makes the sandbox's first
//! process, with which everything inside ends, and Podman's client asks for a container that is
//! no child of its own. So a small `sh` waits beside each command on a pipe that only the app
//! holds, and does the ending when the pipe closes: the kernel closes it also after a crash.

use std::ffi::OsString;
use std::io::{ErrorKind, PipeReader, PipeWriter, Read, Write};
use std::os::fd::{AsFd, AsRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rustix::event::{poll, PollFd, PollFlags, Timespec};
use rustix::io::Errno;
use rustix::process::{pidfd_open, pidfd_send_signal, Pid, PidfdFlags, Signal};

use super::{remove_container, KeptGit, PrefixRunner};

const SHELL: &str = "/bin/sh";

/// Beside a sandbox. The app says which process is the sandbox's first and when it started; once
/// the pipe closes that process ends, if it is still the same one, and then this group. Signals
/// meant for the app do not end it: the kernel hangs up a group that the app leaves behind.
const WATCH: &str = r#"trap '' HUP INT TERM
set -f
read -r first born
while read -r _; do :; done
if [ "$first" ] && read -r stat < "/proc/$first/stat"; then
set -- ${stat##*) }
[ "${20}" = "$born" ] && kill -9 "$first"
fi
kill -9 0"#;

/// `sh -c CLIENT <podman> <container> <arguments>…`: becomes Podman's client, with a companion
/// beside it that removes the container unless it is told that the command ended by itself. It
/// does so until the client, its parent, is gone, as the container may not be there yet. A client
/// ended halfway would leave the container's runtime waiting for it, so only one that does not
/// answer is ended.
const CLIENT: &str = r#"set -f
name=$1
shift
exec 3<&0 </dev/null
(
trap '' HUP INT TERM
client() {
read -r stat < /proc/self/stat
set -- ${stat##*) }
[ "$2" = "$$" ]
}
remove() { "$0" rm --force --ignore --time 0 "$name" < /dev/null; }
read -r word
[ "$word" = ended ] && exit
tries=0
while client; do
remove
tries=$((tries + 1))
[ "$tries" = 200 ] && kill -9 "$$"
sleep 0.05
done
remove
) <&3 3<&- >/dev/null 2>&1 &
exec "$0" "$@" 3<&-"#;

/// Ends one isolated command, with every process it started, when it is told to or dropped. When
/// the app ends without doing either, the command ends by itself.
pub struct Keeper {
    kept: Kept,
    /// Nothing is sent: it closes once no process is left and the folder's `.git` was seen to.
    over: Mutex<mpsc::Receiver<()>>,
    /// Dropped as soon as the command is to end or has ended.
    held: Mutex<Vec<Box<dyn Send>>>,
}

enum Kept {
    Sandbox(Arc<Mutex<Sandbox>>),
    Container(Arc<Mutex<Container>>),
}

/// How bubblewrap has to be started for its [`Keeper`].
pub struct ForSandbox {
    /// Goes before its other arguments.
    pub args: [OsString; 4],
    /// The process group it starts in.
    pub group: i32,
    /// What it has to find open, under the same numbers.
    pub files: [OwnedFd; 2],
}

/// How Podman has to be started for its [`Keeper`].
pub struct ForContainer {
    pub program: OsString,
    pub args: Vec<OsString>,
    /// Its standard input.
    pub input: PipeReader,
}

impl Keeper {
    /// Of a sandbox that bubblewrap will make. Its command waits until the app knows whom to end.
    /// `git` is the folder's, which goes when no process has it any more.
    pub fn of_sandbox(git: Option<KeptGit>) -> std::io::Result<(Self, ForSandbox)> {
        let (lifeline, line) = std::io::pipe()?;
        let (info, said) = std::io::pipe()?;
        let (closed, gate) = std::io::pipe()?;
        let watch = Command::new(SHELL)
            .args(["-c", WATCH])
            .env_clear()
            .current_dir("/")
            .stdin(lifeline)
            // Bubblewrap goes on when nobody holds the gate, so the end of the app must not
            // leave it alone.
            .stdout(gate.try_clone()?)
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()?;
        let start = ForSandbox {
            args: [
                "--info-fd".into(),
                said.as_raw_fd().to_string().into(),
                "--block-fd".into(),
                closed.as_raw_fd().to_string().into(),
            ],
            group: watch.id().cast_signed(),
            files: [said.into(), closed.into()],
        };
        let sandbox = Arc::new(Mutex::new(Sandbox {
            watch,
            line,
            first: None,
            stopped: false,
        }));
        let kept = Kept::Sandbox(sandbox.clone());
        let keeper = Self::with(kept, move || {
            let first = first_process(info).and_then(|pid| lock(&sandbox).start(pid, gate));
            // Also without a `.git`: `wait` returns when this does.
            let over = first.is_none_or(|first| has_ended(&first, None));
            match git {
                Some(git) if !over => git.leave(),
                git => drop(git),
            }
        })?;
        Ok((keeper, start))
    }

    /// Of the container `name` that Podman, started with `prefix`, makes for the one command in
    /// `args`. `git` is the folder's, which goes when the container is gone.
    pub fn of_container(
        prefix: &[OsString],
        name: &str,
        args: Vec<OsString>,
        git: Option<KeptGit>,
    ) -> std::io::Result<(Self, ForContainer)> {
        let Some((podman, host)) = prefix.split_last() else {
            return Err(ErrorKind::InvalidInput.into());
        };
        let (input, line) = std::io::pipe()?;
        let mut words = host.to_vec();
        words.extend([SHELL, "-c", CLIENT].map(OsString::from));
        words.extend([podman.clone(), name.into()]);
        words.extend(args);
        let start = ForContainer {
            program: words.remove(0),
            args: words,
            input,
        };
        let git = git.filter(KeptGit::is_empty_one);
        if let Some(git) = &git {
            git.in_container(name);
        }
        let (prefix, name) = (prefix.to_vec(), name.to_string());
        let readers = line.try_clone()?;
        let container = Arc::new(Mutex::new(Container { line, told: false }));
        let kept = Kept::Container(container.clone());
        let keeper = Self::with(kept, move || {
            // The companion alone reads it, until it is done.
            let done = wait_for(&readers, PollFlags::empty(), None);
            if let Some(git) = git {
                let told = done && lock(&container).told;
                match told && remove_container(&PrefixRunner(&prefix), &name) {
                    true => drop(git),
                    false => git.leave(),
                }
            }
        })?;
        Ok((keeper, start))
    }

    /// With `watch`, which returns when the command is over.
    fn with(kept: Kept, watch: impl FnOnce() + Send + 'static) -> std::io::Result<Self> {
        let (running, over) = mpsc::channel::<()>();
        let keeper = Self {
            kept,
            over: Mutex::new(over),
            held: Mutex::default(),
        };
        std::thread::Builder::new()
            .name("isolated-command".into())
            .spawn(move || {
                watch();
                drop(running);
            })?;
        Ok(keeper)
    }

    /// Keeps `held`, which only this command may use, for no longer than the command.
    pub fn hold(&self, held: Box<dyn Send>) {
        lock(&self.held).push(held);
    }

    /// Ends the command. A container is gone a moment later ([`Self::wait`]).
    pub fn stop(&self) {
        lock(&self.held).clear();
        match &self.kept {
            Kept::Sandbox(sandbox) => lock(sandbox).stop(),
            Kept::Container(container) => lock(container).tell("stop"),
        }
    }

    /// To be called when the command ended by itself.
    pub fn ended(&self) {
        lock(&self.held).clear();
        match &self.kept {
            Kept::Sandbox(sandbox) => lock(sandbox).stop(),
            Kept::Container(container) => lock(container).tell("ended"),
        }
    }

    /// Waits until nothing of the command is left, at most `limit`. What bubblewrap or Podman was
    /// given has to be closed here by then.
    pub fn wait(&self, limit: Duration) {
        let _ = lock(&self.over).recv_timeout(limit);
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        self.stop();
    }
}

struct Sandbox {
    /// The `sh` beside it: it leads the group that bubblewrap starts in.
    watch: Child,
    line: PipeWriter,
    first: Option<OwnedFd>,
    stopped: bool,
}

impl Sandbox {
    /// Lets the command start, now that `pid`, the sandbox's first process, is held here and
    /// named to the `sh`. `None` when there is nothing to start.
    fn start(&mut self, pid: Pid, mut gate: PipeWriter) -> Option<OwnedFd> {
        if self.stopped {
            return None;
        }
        let first = pidfd_open(pid, PidfdFlags::empty()).ok()?;
        let named = self.name(pid).and_then(|()| first.try_clone());
        let Ok(held) = named else {
            // It must not stay at the gate.
            if !has_ended(&first, Some(&Timespec::default())) {
                self.stop();
            }
            return None;
        };
        self.first = Some(held);
        let _ = gate.write_all(b"1");
        Some(first)
    }

    fn name(&mut self, pid: Pid) -> std::io::Result<()> {
        let stat = std::fs::read_to_string(format!("/proc/{}/stat", pid.as_raw_nonzero()))?;
        // After the name: the state, the parent, the group, and 16 more before the start time.
        let mut fields = stat.rsplit(") ").next().unwrap_or_default().split(' ');
        let (group, born) = (fields.nth(2), fields.nth(16));
        match born {
            Some(born) if group == Some(self.watch.id().to_string().as_str()) => {
                let line = format!("{} {born}\n", pid.as_raw_nonzero());
                self.line.write_all(line.as_bytes())
            }
            _ => Err(ErrorKind::InvalidData.into()),
        }
    }

    /// Before the command starts, everything is in the group; afterwards all but bubblewrap ends
    /// with the first process.
    fn stop(&mut self) {
        if std::mem::replace(&mut self.stopped, true) {
            return;
        }
        if let Some(first) = &self.first {
            let _ = pidfd_send_signal(first, Signal::KILL);
        }
        // The number is the group's until its leader, a child of the app, is collected here.
        let _ = rustix::process::kill_process_group(Pid::from_child(&self.watch), Signal::KILL);
        let _ = self.watch.wait();
    }
}

struct Container {
    line: PipeWriter,
    told: bool,
}

impl Container {
    fn tell(&mut self, word: &str) {
        if !std::mem::replace(&mut self.told, true) {
            let _ = self.line.write_all(format!("{word}\n").as_bytes());
        }
    }
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The sandbox's first process, as this process sees it, from what bubblewrap says of it.
fn first_process(mut info: PipeReader) -> Option<Pid> {
    let mut said = Vec::new();
    let mut part = [0u8; 256];
    while !said.contains(&b'}') {
        match info.read(&mut part) {
            Ok(0) => break,
            Ok(read) => said.extend_from_slice(&part[..read]),
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    let said: serde_json::Value = serde_json::from_slice(&said).ok()?;
    Pid::from_raw(i32::try_from(said["child-pid"].as_i64()?).ok()?)
}

/// Whether the held process has ended, waiting for it at most `limit`.
fn has_ended(process: &OwnedFd, limit: Option<&Timespec>) -> bool {
    wait_for(process, PollFlags::IN, limit)
}

/// Waits until `file` has one of `events`, or nobody at its other end.
fn wait_for(file: &impl AsFd, events: PollFlags, limit: Option<&Timespec>) -> bool {
    loop {
        match poll(&mut [PollFd::new(file, events)], limit) {
            Ok(ready) => return ready > 0,
            Err(Errno::INTR) => {}
            Err(_) => return false,
        }
    }
}

#[cfg(test)]
#[path = "keeper_tests.rs"]
pub(super) mod tests;
