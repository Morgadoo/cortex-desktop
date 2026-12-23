//! What a program the app starts gets of the app's own, and how an isolated one is ended.

use std::sync::Arc;
use std::time::Duration;

use cortex_machines::task_shell::{Keeper, KeptGit};
use tokio::process::Command;

/// Keeps the files, sockets and pipes the app has open from `command`: past its standard input
/// and output it gets none, also those that a library opened without saying so (no close-on-exec).
/// Nothing on systems other than Linux, where the app isolates no command.
pub(crate) fn without_open_files(command: &mut Command) {
    #[cfg(target_os = "linux")]
    // SAFETY: the closure runs in the child between fork and exec, and calls only `close_range`,
    // `sysconf` and `fcntl`, which are async-signal-safe and touch no memory the parent shares.
    unsafe {
        command.pre_exec(|| {
            let (first, flag) = (3, libc::CLOSE_RANGE_CLOEXEC);
            if libc::syscall(libc::SYS_close_range, first, libc::c_uint::MAX, flag) != 0 {
                // Before Linux 5.11: one by one, as many as the app may have open.
                let limit = libc::sysconf(libc::_SC_OPEN_MAX).clamp(256, 1 << 16);
                for fd in first..limit as libc::c_int {
                    libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
                }
            }
            Ok(())
        });
    }
    #[cfg(not(target_os = "linux"))]
    let _ = command;
}

/// Has `command`, a bubblewrap whose arguments are still to come, end with its [`Keeper`]. It gets
/// none of the app's open files. `git` is the folder's empty one, which goes when it has ended.
#[cfg(target_os = "linux")]
pub(crate) fn keep_sandbox(
    command: &mut Command,
    git: Option<KeptGit>,
) -> std::io::Result<Arc<Keeper>> {
    let (keeper, start) = Keeper::of_sandbox(git)?;
    command
        .args(start.args)
        .process_group(start.group)
        .stdin(std::process::Stdio::null());
    without_open_files(command);
    with_open_files(command.as_std_mut(), start.files);
    Ok(Arc::new(keeper))
}

/// The command that starts Podman, by `prefix`, with `args` for the one container `name`, and what
/// ends that container.
#[cfg(target_os = "linux")]
pub(crate) fn keep_container(
    prefix: &[std::ffi::OsString],
    name: &str,
    args: Vec<std::ffi::OsString>,
    git: Option<KeptGit>,
) -> std::io::Result<(Command, Arc<Keeper>)> {
    let (keeper, start) = Keeper::of_container(prefix, name, args, git)?;
    let mut command = Command::new(start.program);
    command.args(start.args).stdin(start.input).process_group(0);
    without_open_files(&mut command);
    Ok((command, Arc::new(keeper)))
}

/// The app isolates commands on Linux only.
#[cfg(not(target_os = "linux"))]
pub(crate) fn keep_sandbox(_: &mut Command, _: Option<KeptGit>) -> std::io::Result<Arc<Keeper>> {
    Err(std::io::ErrorKind::Unsupported.into())
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn keep_container(
    _: &[std::ffi::OsString],
    _: &str,
    _: Vec<std::ffi::OsString>,
    _: Option<KeptGit>,
) -> std::io::Result<(Command, Arc<Keeper>)> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// How long the end of an isolated command is waited for: a container is removed within seconds
/// on a busy computer, and a sandbox at once.
const END_LIMIT: Duration = Duration::from_secs(30);

/// Waits until nothing is left of a command that was stopped or has ended. Its `Command` has to be
/// dropped by then: it holds the pipes on which the keeper hears of the end.
pub(crate) async fn gone(keeper: &Arc<Keeper>) {
    let keeper = keeper.clone();
    let _ = tokio::task::spawn_blocking(move || keeper.wait(END_LIMIT)).await;
}

/// Gives `command` these files besides, each under the same number; it keeps them open for as long
/// as it is there. Call it after [`without_open_files`].
#[cfg(target_os = "linux")]
pub(crate) fn with_open_files(
    command: &mut std::process::Command,
    files: impl IntoIterator<Item = std::os::fd::OwnedFd>,
) {
    use std::os::fd::AsRawFd;
    use std::os::unix::process::CommandExt;
    for open in files {
        // SAFETY: as above: only `fcntl`, on a descriptor the closure owns.
        unsafe {
            command.pre_exec(
                move || match libc::fcntl(open.as_raw_fd(), libc::F_SETFD, 0) {
                    -1 => Err(std::io::Error::last_os_error()),
                    _ => Ok(()),
                },
            );
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::os::fd::AsRawFd;

    use tokio::process::Command;

    #[tokio::test]
    async fn a_program_gets_no_file_the_app_has_open() {
        let open = tempfile::tempfile().unwrap();
        // SAFETY: only the flags of a descriptor this test owns.
        unsafe { libc::fcntl(open.as_raw_fd(), libc::F_SETFD, 0) };
        let seen = |apart: bool| {
            let line = format!("test -e /proc/self/fd/{} && echo open", open.as_raw_fd());
            let mut command = Command::new("sh");
            command.args(["-c", &line]);
            if apart {
                super::without_open_files(&mut command);
            }
            async move { command.output().await.unwrap().stdout }
        };
        assert_eq!(seen(false).await, b"open\n");
        assert_eq!(seen(true).await, b"");
    }
}
