//! Finding the container engine: its API socket, its command here, or the host's command from
//! inside a Flatpak, toolbox or distrobox (report 07 §5, "Deteção do socket").
//!
//! Only read-only questions are asked: `GET /version` and `GET /info` on a local Unix socket,
//! and `version` and `info` on the command line, each with a time limit and stdin closed.
//! Nothing is installed or started, and nothing leaves the computer. Everything here blocks:
//! the app runs it off its async runtime, and only when the person opens Ligações or asks.

use std::ffi::OsString;
use std::io::Read;
#[cfg(unix)]
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::parse::{self, Failure};
use crate::{Engine, Preference, Via};

/// How long a socket may take to answer. A socket-activated Podman starts its service on the
/// first request after it idled out, which took over 2 seconds on a busy computer.
#[cfg(unix)]
const SOCKET_LIMIT: Duration = Duration::from_secs(8);
/// How long a command may take (the host bridge and a cold Podman are slow).
const CLI_LIMIT: Duration = Duration::from_secs(5);

/// The operating system, for the next step's wording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Os {
    Linux,
    Macos,
    Windows,
}

impl Os {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Os::Macos
        } else if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }
}

/// What detection reads from the process's environment, read once so the order can be tested.
#[derive(Debug, Clone, Default)]
pub struct Env {
    pub runtime_dir: Option<PathBuf>,
    pub home: Option<PathBuf>,
    /// `CONTAINER_HOST` (Podman's) and `DOCKER_HOST`, as set.
    pub container_host: Option<String>,
    pub docker_host: Option<String>,
    /// Inside a Flatpak sandbox (`/.flatpak-info`).
    pub flatpak: bool,
    /// Inside a toolbox or distrobox container.
    pub in_container: bool,
}

impl Env {
    pub fn current() -> Self {
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        Env {
            runtime_dir: var("XDG_RUNTIME_DIR").map(PathBuf::from),
            home: var("HOME").map(PathBuf::from),
            container_host: var("CONTAINER_HOST"),
            docker_host: var("DOCKER_HOST"),
            flatpak: Path::new("/.flatpak-info").exists(),
            in_container: in_container(),
        }
    }

    /// Whether the host's commands are reached through a bridge.
    fn bridged(&self) -> bool {
        self.flatpak || self.in_container
    }
}

/// Inside a toolbox or distrobox container, where the engine runs on the host.
pub fn in_container() -> bool {
    Path::new("/run/.containerenv").exists() || Path::new("/run/.toolboxenv").exists()
}

/// A program on PATH (or `name.exe` on Windows).
pub fn find_on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).find_map(|dir| {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
        let exe = dir.join(format!("{name}.exe"));
        exe.is_file().then_some(exe)
    })
}

/// The commands that may run `program`, in order: itself, then, when `bridged`, the host's
/// through `flatpak-spawn --host` or `distrobox-host-exec`. `find` looks a program up.
pub fn cli_prefixes(
    program: &str,
    find: &dyn Fn(&str) -> Option<PathBuf>,
    bridged: bool,
) -> Vec<(Via, Vec<OsString>)> {
    let mut out = Vec::new();
    if let Some(p) = find(program) {
        out.push((Via::Cli, vec![p.into_os_string()]));
    }
    if bridged {
        if let Some(spawn) = find("flatpak-spawn") {
            out.push((
                Via::Host,
                vec![spawn.into_os_string(), "--host".into(), program.into()],
            ));
        }
        if let Some(exec) = find("distrobox-host-exec") {
            out.push((Via::Host, vec![exec.into_os_string(), program.into()]));
        }
    }
    out
}

/// The agent workbench's candidates for Podman (`workbench.rs`): Podman here, then the host's
/// from inside a toolbox or distrobox.
pub fn podman_prefixes(
    find: &dyn Fn(&str) -> Option<PathBuf>,
    in_container: bool,
) -> Vec<Vec<OsString>> {
    cli_prefixes("podman", find, in_container)
        .into_iter()
        .map(|(_, p)| p)
        .collect()
}

/// Whether Podman answers through `prefix`: the workbench's check, all output discarded.
pub fn answers(prefix: &[OsString]) -> bool {
    Command::new(&prefix[0])
        .args(&prefix[1..])
        .args(["version", "--format", "{{.Client.Version}}"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// A socket path from `CONTAINER_HOST`/`DOCKER_HOST`, when it is a local Unix socket.
fn unix_path(host: &str) -> Option<PathBuf> {
    host.strip_prefix("unix://")
        .filter(|p| p.starts_with('/'))
        .map(PathBuf::from)
}

/// The engine's usual sockets, in report 07's order.
pub fn sockets(env: &Env, engine: Engine) -> Vec<PathBuf> {
    match engine {
        Engine::Podman => {
            let mut out = Vec::new();
            if let Some(dir) = &env.runtime_dir {
                out.push(dir.join("podman/podman.sock"));
            }
            out.push("/run/podman/podman.sock".into());
            out
        }
        Engine::Docker => {
            let mut out = vec![PathBuf::from("/var/run/docker.sock")];
            if let Some(home) = &env.home {
                // Docker Desktop on Linux, then on macOS.
                out.push(home.join(".docker/desktop/docker.sock"));
                out.push(home.join(".docker/run/docker.sock"));
            }
            out
        }
    }
}

/// One place to ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Probe {
    /// An API socket; `engine` is what its path suggests, until it answers.
    Socket { path: PathBuf, engine: Engine },
    /// A command line.
    Cli {
        engine: Engine,
        via: Via,
        prefix: Vec<OsString>,
    },
}

/// Where to ask, in order: the sockets named in the environment, then, for each engine the
/// preference allows, its sockets, its command, and the host's command.
pub fn plan(
    env: &Env,
    preference: Preference,
    find: &dyn Fn(&str) -> Option<PathBuf>,
) -> Vec<Probe> {
    let mut out: Vec<Probe> = Vec::new();
    let named = [
        (env.container_host.as_deref(), Engine::Podman),
        (env.docker_host.as_deref(), Engine::Docker),
    ];
    for (host, engine) in named {
        if let Some(path) = host.and_then(unix_path) {
            out.push(Probe::Socket { path, engine });
        }
    }
    for &engine in preference.engines() {
        for path in sockets(env, engine) {
            out.push(Probe::Socket { path, engine });
        }
        for (via, prefix) in cli_prefixes(engine.program(), find, env.bridged()) {
            out.push(Probe::Cli {
                engine,
                via,
                prefix,
            });
        }
    }
    let mut seen = Vec::new();
    out.retain(|p| match p {
        Probe::Socket { path, .. } => {
            let new = !seen.contains(path);
            seen.push(path.clone());
            new
        }
        Probe::Cli { .. } => true,
    });
    out
}

/// An engine that answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub engine: Engine,
    pub version: String,
    pub rootless: Option<bool>,
    pub via: Via,
    pub socket: Option<PathBuf>,
}

/// What one probe found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Ready(Found),
    /// Installed, but its engine does not answer. `denied`: the socket is there and this user
    /// may not use it (Docker's root socket without the `docker` group).
    NotRunning {
        engine: Engine,
        via: Via,
        version: Option<String>,
        denied: bool,
    },
    Absent,
}

/// Asks each place in turn, stopping at the first engine of the preferred kind that answers.
pub fn detect(env: &Env, preference: Preference) -> Vec<Outcome> {
    let first = preference.engines()[0];
    let mut out = Vec::new();
    for probe in plan(env, preference, &find_on_path) {
        let outcome = match &probe {
            Probe::Socket { path, engine } => probe_socket(path, *engine),
            Probe::Cli {
                engine,
                via,
                prefix,
            } => probe_cli(*engine, *via, prefix),
        };
        let done = matches!(&outcome, Outcome::Ready(f) if f.engine == first);
        out.push(outcome);
        if done {
            break;
        }
    }
    out
}

/// One `GET` on a Unix socket, HTTP/1.0 so the answer ends when the connection closes.
#[cfg(unix)]
fn get(path: &Path, endpoint: &str) -> std::io::Result<Vec<u8>> {
    let mut stream = std::os::unix::net::UnixStream::connect(path)?;
    stream.set_read_timeout(Some(SOCKET_LIMIT))?;
    stream.set_write_timeout(Some(SOCKET_LIMIT))?;
    write!(stream, "GET {endpoint} HTTP/1.0\r\nHost: localhost\r\n\r\n")?;
    let mut raw = Vec::new();
    stream.take(1 << 20).read_to_end(&mut raw)?;
    Ok(raw)
}

#[cfg(unix)]
fn probe_socket(path: &Path, engine: Engine) -> Outcome {
    if !path.exists() {
        return Outcome::Absent;
    }
    let not_running = |denied| Outcome::NotRunning {
        engine,
        via: Via::Socket,
        version: None,
        denied,
    };
    let raw = match get(path, "/version") {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => return not_running(true),
        Err(_) => return not_running(false),
    };
    let Some((engine, version)) = parse::http_ok_body(&raw).and_then(parse::socket_version) else {
        return not_running(false);
    };
    let rootless = get(path, "/info")
        .ok()
        .and_then(|raw| parse::http_ok_body(&raw).and_then(parse::socket_rootless));
    Outcome::Ready(Found {
        engine,
        version,
        rootless,
        via: Via::Socket,
        socket: Some(path.to_path_buf()),
    })
}

/// Windows has no Unix sockets here; its engines are found by their command.
#[cfg(not(unix))]
fn probe_socket(_path: &Path, _engine: Engine) -> Outcome {
    Outcome::Absent
}

/// A finished command: exit code (None when killed), stdout, stderr.
pub(crate) struct Ran {
    pub(crate) code: Option<i32>,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

/// Runs `prefix args…` with stdin closed, killing it after `limit`. Err when it cannot start.
pub(crate) fn run(prefix: &[OsString], args: &[&str], limit: Duration) -> std::io::Result<Ran> {
    let mut child = Command::new(&prefix[0])
        .args(&prefix[1..])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let reader = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut text = String::new();
            if let Some(p) = pipe {
                let _ = p.take(1 << 20).read_to_string(&mut text);
            }
            text
        })
    };
    let out = reader(
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let err = reader(
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let started = Instant::now();
    let code = loop {
        if let Some(status) = child.try_wait()? {
            break status.code();
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    Ok(Ran {
        code,
        stdout: out.join().unwrap_or_default(),
        stderr: err.join().unwrap_or_default(),
    })
}

fn probe_cli(asked: Engine, via: Via, prefix: &[OsString]) -> Outcome {
    let Ok(ran) = run(prefix, &["version", "--format", "json"], CLI_LIMIT) else {
        return Outcome::Absent;
    };
    let read = parse::cli_version(&ran.stdout);
    let engine = read.as_ref().map_or(asked, |r| r.engine);
    if ran.code == Some(0) {
        if let Some(r) = read.filter(|r| r.answered) {
            let rootless = run(prefix, parse::rootless_args(r.engine), CLI_LIMIT)
                .ok()
                .filter(|ran| ran.code == Some(0))
                .and_then(|ran| parse::cli_rootless(r.engine, &ran.stdout));
            return Outcome::Ready(Found {
                engine: r.engine,
                version: r.version,
                rootless,
                via,
                socket: None,
            });
        }
    } else if read.is_none() {
        // Through the host bridge, a failure that is not the engine's own may be the bridge's
        // (no portal, no such program on the host): nothing is known to be installed.
        let missing = parse::failure(ran.code, &ran.stderr) == Failure::Missing;
        if missing || (via == Via::Host && !parse::says_not_running(&ran.stderr)) {
            return Outcome::Absent;
        }
    }
    Outcome::NotRunning {
        engine,
        via,
        version: parse::cli_version(&ran.stdout).map(|r| r.version),
        denied: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finder(have: &'static [&'static str]) -> impl Fn(&str) -> Option<PathBuf> {
        move |name| {
            have.contains(&name)
                .then(|| PathBuf::from("/usr/bin").join(name))
        }
    }

    fn os(v: &[&str]) -> Vec<OsString> {
        v.iter().map(OsString::from).collect()
    }

    #[test]
    fn workbench_candidates_are_unchanged() {
        let all = finder(&["podman", "flatpak-spawn", "distrobox-host-exec"]);
        assert_eq!(
            podman_prefixes(&all, true),
            vec![
                os(&["/usr/bin/podman"]),
                os(&["/usr/bin/flatpak-spawn", "--host", "podman"]),
                os(&["/usr/bin/distrobox-host-exec", "podman"]),
            ]
        );
        assert_eq!(podman_prefixes(&all, false), vec![os(&["/usr/bin/podman"])]);
        // The toolbox here: no podman, only the bridge.
        assert_eq!(
            podman_prefixes(&finder(&["flatpak-spawn"]), true),
            vec![os(&["/usr/bin/flatpak-spawn", "--host", "podman"])]
        );
    }

    #[test]
    fn the_plan_asks_sockets_then_commands_podman_first() {
        let env = Env {
            runtime_dir: Some("/run/user/1000".into()),
            home: Some("/home/u".into()),
            docker_host: Some("unix:///run/user/1000/docker.sock".into()),
            container_host: Some("ssh://core@host/run/podman.sock".into()),
            flatpak: true,
            in_container: false,
        };
        let plan = plan(
            &env,
            Preference::Auto,
            &finder(&["docker", "flatpak-spawn"]),
        );
        let short: Vec<String> = plan
            .iter()
            .map(|p| match p {
                Probe::Socket { path, .. } => path.display().to_string(),
                Probe::Cli { prefix, .. } => prefix
                    .iter()
                    .map(|a| a.to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join(" "),
            })
            .collect();
        assert_eq!(
            short,
            [
                // DOCKER_HOST is a Unix socket; CONTAINER_HOST over SSH is not asked.
                "/run/user/1000/docker.sock",
                "/run/user/1000/podman/podman.sock",
                "/run/podman/podman.sock",
                "/usr/bin/flatpak-spawn --host podman",
                "/var/run/docker.sock",
                "/home/u/.docker/desktop/docker.sock",
                "/home/u/.docker/run/docker.sock",
                "/usr/bin/docker",
                "/usr/bin/flatpak-spawn --host docker",
            ]
        );
        let docker_only = plan_len(&env, Preference::Docker);
        assert!(docker_only < short.len());
    }

    fn plan_len(env: &Env, preference: Preference) -> usize {
        let p = plan(env, preference, &finder(&["docker"]));
        assert!(p.iter().all(|p| match p {
            Probe::Socket { path, .. } => !path.to_string_lossy().contains("podman"),
            Probe::Cli { engine, .. } => *engine == Engine::Docker,
        }));
        p.len()
    }

    #[test]
    fn a_missing_socket_or_program_is_absent() {
        assert_eq!(
            probe_socket(Path::new("/nonexistent/podman.sock"), Engine::Podman),
            Outcome::Absent
        );
        assert_eq!(
            probe_cli(Engine::Podman, Via::Cli, &os(&["/nonexistent/podman"])),
            Outcome::Absent
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_socket_that_answers_like_podman() {
        use std::os::unix::net::UnixListener;
        let dir = std::env::temp_dir().join(format!("cortex-machines-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("podman.sock");
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        let server = std::thread::spawn(move || {
            for body in [
                include_str!("../tests/fixtures/podman-socket-version.json"),
                include_str!("../tests/fixtures/podman-socket-info.json"),
            ] {
                let (mut s, _) = listener.accept().unwrap();
                // The whole request, then the answer.
                let mut request = Vec::new();
                let mut byte = [0u8; 1];
                while !request.ends_with(b"\r\n\r\n") && s.read(&mut byte).unwrap() == 1 {
                    request.push(byte[0]);
                }
                write!(
                    s,
                    "HTTP/1.0 200 OK\r\nContent-Type: application/json\r\n\r\n{body}"
                )
                .unwrap();
            }
        });
        let outcome = probe_socket(&path, Engine::Docker);
        server.join().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            outcome,
            Outcome::Ready(Found {
                engine: Engine::Podman,
                version: "6.2.1".into(),
                rootless: Some(true),
                via: Via::Socket,
                socket: Some(path),
            })
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_failing_bridge_is_not_an_engine() {
        let failing = |stderr: &str| os(&["sh", "-c", &format!("echo '{stderr}' >&2; exit 1")]);
        let no_portal = failing("Portal call failed: no session bus");
        assert_eq!(
            probe_cli(Engine::Docker, Via::Host, &no_portal),
            Outcome::Absent
        );
        // The same failure from a command that is here: installed, not working.
        assert!(matches!(
            probe_cli(Engine::Docker, Via::Cli, &no_portal),
            Outcome::NotRunning { .. }
        ));
        let stopped =
            failing("Cannot connect to the Docker daemon at unix:///var/run/docker.sock.");
        assert!(matches!(
            probe_cli(Engine::Docker, Via::Host, &stopped),
            Outcome::NotRunning {
                engine: Engine::Docker,
                via: Via::Host,
                ..
            }
        ));
    }

    #[cfg(unix)]
    #[test]
    fn commands_are_stopped_at_their_limit() {
        let started = Instant::now();
        let ran = run(&os(&["sleep"]), &["10"], Duration::from_millis(200)).unwrap();
        assert!(ran.code.is_none());
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
