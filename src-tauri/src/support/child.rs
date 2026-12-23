//! What a program the app starts gets of the app's own.

/// Keeps the files, sockets and pipes the app has open from `command`: past its standard input
/// and output it gets none, also those that a library opened without saying so (no close-on-exec).
/// Nothing on systems other than Linux, where the app isolates no command.
pub(crate) fn without_open_files(command: &mut tokio::process::Command) {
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

/// Gives `command` the one file `open` besides, under the same number. Call it after
/// [`without_open_files`].
#[cfg(target_os = "linux")]
pub(crate) fn with_open_file(command: &mut tokio::process::Command, open: std::os::fd::OwnedFd) {
    use std::os::fd::AsRawFd;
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

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::os::fd::AsRawFd;

    #[tokio::test]
    async fn a_program_gets_no_file_the_app_has_open() {
        let open = tempfile::tempfile().unwrap();
        // SAFETY: only the flags of a descriptor this test owns.
        unsafe { libc::fcntl(open.as_raw_fd(), libc::F_SETFD, 0) };
        let seen = |apart: bool| {
            let line = format!("test -e /proc/self/fd/{} && echo open", open.as_raw_fd());
            let mut command = tokio::process::Command::new("sh");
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
