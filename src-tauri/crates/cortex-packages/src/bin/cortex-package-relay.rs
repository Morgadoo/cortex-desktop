//! `cortex-package-relay <socket> <command> [<argument>]…`: the way to the package store from
//! inside the isolation of a command (design D2 of `trusted-packages`).
//!
//! Package tools do not speak to a Unix socket. This listens on the isolation's own loopback,
//! passes bytes to the socket and names itself to the tools as their proxy. It decides nothing:
//! the store at the other end does. It is linked statically, as it runs in any image, and uses
//! nothing but the standard library.

#[cfg(unix)]
fn main() -> std::process::ExitCode {
    relay::main()
}

/// Commands are isolated on Linux only.
#[cfg(not(unix))]
fn main() -> std::process::ExitCode {
    std::process::ExitCode::FAILURE
}

#[cfg(unix)]
mod relay {
    use std::ffi::{OsStr, OsString};
    use std::io;
    use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
    use std::os::fd::{AsFd as _, OwnedFd};
    use std::os::unix::net::UnixStream;
    use std::os::unix::process::CommandExt as _;
    use std::process::{Command, ExitCode, Stdio};
    use std::sync::{Arc, Condvar, Mutex, PoisonError};
    use std::thread;
    use std::time::Duration;

    /// In place of the command, when this program starts itself.
    const APART: &str = "--apart";
    const SERVE: &str = "--serve";
    /// Connections passed on at a time, as many as the store takes from one command. The others
    /// wait in the listener's queue.
    const CONNECTIONS: usize = 64;

    pub fn main() -> ExitCode {
        let mut words = std::env::args_os().skip(1);
        let (Some(socket), Some(program)) = (words.next(), words.next()) else {
            eprintln!("usage: cortex-package-relay <socket> <command> [<argument>]...");
            return ExitCode::from(2);
        };
        if program == APART {
            return match itself(&socket, SERVE, Stdio::inherit()).and_then(|mut c| c.spawn()) {
                Ok(_) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            };
        }
        if program == SERVE {
            let _ = serve(&socket);
            return ExitCode::FAILURE;
        }
        let mut command = Command::new(&program);
        command.args(words);
        match start(&socket) {
            Ok(Some(port)) => {
                let proxy = format!("http://127.0.0.1:{port}");
                command.env("HTTPS_PROXY", &proxy).env("https_proxy", proxy);
            }
            // Nobody is there. The app knows, and tells the assistant.
            Ok(None) => {}
            // The command may need no package.
            Err(why) => eprintln!("Cortex: packages cannot be fetched in this command: {why}"),
        }
        // It becomes the command, which so has its own number, signals and exit code.
        let why = command.exec();
        eprintln!("{}: {why}", program.to_string_lossy());
        ExitCode::from(match why.kind() {
            io::ErrorKind::NotFound => 127,
            _ => 126,
        })
    }

    /// Starts the relay and gives its port; `None` without a store. The relay is no child of the command, which could wait for it,
    /// and holds nothing of the command's output, which would seem not to have ended.
    fn start(socket: &OsStr) -> io::Result<Option<u16>> {
        // The store takes the socket's name away at the first connection, so that nobody else finds
        // it. Here it stays, as it is mounted.
        if UnixStream::connect(socket).is_err() {
            return Ok(None);
        }
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let status = itself(socket, APART, OwnedFd::from(listener).into())?.status()?;
        match status.success() {
            true => Ok(Some(port)),
            false => Err(io::Error::other("the relay did not start")),
        }
    }

    fn itself(socket: &OsStr, word: &str, listener: Stdio) -> io::Result<Command> {
        // Not by its name, which the store takes away with the socket's.
        let mut command = Command::new("/proc/self/exe");
        command
            .arg0("cortex-package-relay")
            .args([socket.to_owned(), OsString::from(word)])
            .stdin(listener)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            // What is typed or sent to stop the command is not for the relay.
            .process_group(0);
        Ok(command)
    }

    /// One of the [`CONNECTIONS`], given back when it is dropped.
    struct Place(Arc<(Mutex<usize>, Condvar)>);

    impl Place {
        fn wait(taken: &Arc<(Mutex<usize>, Condvar)>) -> Self {
            let (number, freed) = &**taken;
            let number = number.lock().unwrap_or_else(PoisonError::into_inner);
            let free = freed.wait_while(number, |number| *number >= CONNECTIONS);
            *free.unwrap_or_else(PoisonError::into_inner) += 1;
            Self(taken.clone())
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            *self.0 .0.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
            self.0 .1.notify_one();
        }
    }

    /// Passes on every connection, until the isolation ends with all that is in it.
    fn serve(socket: &OsStr) -> io::Result<()> {
        let listener = TcpListener::from(io::stdin().as_fd().try_clone_to_owned()?);
        let taken = Arc::default();
        loop {
            let place = Place::wait(&taken);
            match listener.accept() {
                Ok((tool, _)) => {
                    let socket = socket.to_owned();
                    // Without a thread for it, the connection closes and the tool tries again.
                    let _ = thread::Builder::new().spawn(move || {
                        let _place = place;
                        pass(tool, &socket)
                    });
                }
                // Too many are open, for example.
                Err(_) => thread::sleep(Duration::from_millis(50)),
            }
        }
    }

    fn pass(tool: TcpStream, socket: &OsStr) -> io::Result<()> {
        let store = UnixStream::connect(socket)?;
        let (mut from_tool, mut to_store) = (tool.try_clone()?, store.try_clone()?);
        let sending = thread::Builder::new().spawn(move || {
            let _ = io::copy(&mut from_tool, &mut to_store);
            let _ = to_store.shutdown(Shutdown::Write);
        })?;
        let (mut from_store, mut to_tool) = (store, tool);
        let _ = io::copy(&mut from_store, &mut to_tool);
        // The store is done, so nothing more that the tool says is read.
        let _ = to_tool.shutdown(Shutdown::Both);
        let _ = from_store.shutdown(Shutdown::Both);
        let _ = sending.join();
        Ok(())
    }
}
