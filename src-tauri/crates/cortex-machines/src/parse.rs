//! Reading what the engines print, without running anything: the command line's
//! `version --format json`, the API socket's `/version` and `/info`, and the error text that
//! tells "installed but not running" from "not there".
//!
//! Podman and Docker print the same shapes with small differences: Podman's client has
//! `APIVersion` (Docker's has `ApiVersion`) and a `BuildOrigin`, and its server lists a
//! "Podman Engine" component. `/usr/bin/docker` from `podman-docker` prints Podman's shape, so
//! it is read as Podman, which it is.

use serde_json::Value;

use crate::Engine;

/// What `<engine> version --format json` said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliVersion {
    pub engine: Engine,
    /// The server's version when it answered, else the client's.
    pub version: String,
    /// Whether the engine answered: always for local Podman (it has no daemon), and for Docker
    /// when `Server` is there.
    pub answered: bool,
}

fn has_podman_component(server: &Value) -> bool {
    server
        .get("Components")
        .and_then(Value::as_array)
        .is_some_and(|c| {
            c.iter().any(|c| {
                c.get("Name")
                    .and_then(Value::as_str)
                    .is_some_and(|n| n.contains("Podman"))
            })
        })
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// Reads `version --format json`. None when it is not that JSON (an older engine, or an error
/// printed to stdout).
pub fn cli_version(stdout: &str) -> Option<CliVersion> {
    let v: Value = serde_json::from_str(stdout.trim()).ok()?;
    let client = v.get("Client").filter(|c| c.is_object());
    let server = v.get("Server").filter(|s| s.is_object());
    let podman = client
        .is_some_and(|c| c.get("APIVersion").is_some() || c.get("BuildOrigin").is_some())
        || server.is_some_and(has_podman_component);
    let engine = if podman {
        Engine::Podman
    } else {
        Engine::Docker
    };
    let server_version = server.and_then(|s| text(s, "Version"));
    let client_version = client.and_then(|c| text(c, "Version"));
    let version = server_version.clone().or(client_version)?;
    let answered = match engine {
        // Local Podman runs in the command itself; a remote one (macOS, Windows) fails instead
        // of printing a null server.
        Engine::Podman => true,
        Engine::Docker => server_version.is_some(),
    };
    Some(CliVersion {
        engine,
        version,
        answered,
    })
}

/// Reads the socket's `/version`: which engine, and its version.
pub fn socket_version(body: &str) -> Option<(Engine, String)> {
    let v: Value = serde_json::from_str(body.trim()).ok()?;
    let version = text(&v, "Version")?;
    let engine = if has_podman_component(&v) {
        Engine::Podman
    } else {
        Engine::Docker
    };
    Some((engine, version))
}

/// Reads the socket's `/info`: whether the engine runs rootless. Podman says it outright;
/// both list `name=rootless` among their security options when they are.
pub fn socket_rootless(body: &str) -> Option<bool> {
    let v: Value = serde_json::from_str(body.trim()).ok()?;
    if let Some(r) = v.get("Rootless").and_then(Value::as_bool) {
        return Some(r);
    }
    security_options_rootless(v.get("SecurityOptions")?)
}

fn security_options_rootless(options: &Value) -> Option<bool> {
    let options = options.as_array()?;
    Some(
        options
            .iter()
            .filter_map(Value::as_str)
            .any(|o| o.split(',').any(|part| part.trim() == "name=rootless")),
    )
}

/// The arguments after the engine's command that ask whether it runs rootless, and how to read
/// the answer ([`cli_rootless`]).
pub fn rootless_args(engine: Engine) -> &'static [&'static str] {
    match engine {
        Engine::Podman => &["info", "--format", "{{.Host.Security.Rootless}}"],
        Engine::Docker => &["info", "--format", "{{json .SecurityOptions}}"],
    }
}

/// Reads the answer to [`rootless_args`].
pub fn cli_rootless(engine: Engine, stdout: &str) -> Option<bool> {
    let out = stdout.trim();
    match engine {
        Engine::Podman => match out {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        },
        Engine::Docker => security_options_rootless(&serde_json::from_str(out).ok()?),
    }
}

/// Why a command failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The program is not there (here, or on the host through `flatpak-spawn --host`).
    Missing,
    /// It is installed but its engine does not answer (a stopped daemon or machine).
    NotRunning,
}

/// Reads a failed command's exit code and error text.
pub fn failure(code: Option<i32>, stderr: &str) -> Failure {
    let missing = [
        // flatpak-spawn --host, when the host has no such program.
        "Failed to start command",
        "command not found",
        "executable file not found",
    ];
    if code == Some(127) || missing.iter().any(|m| stderr.contains(m)) {
        Failure::Missing
    } else {
        Failure::NotRunning
    }
}

/// Whether a failure's text says the engine is there but does not answer (a stopped daemon or
/// machine), as opposed to anything else going wrong on the way to it.
pub fn says_not_running(stderr: &str) -> bool {
    [
        "Cannot connect",
        "Is the docker daemon running",
        "podman machine",
        "connection refused",
    ]
    .iter()
    .any(|m| stderr.contains(m))
}

/// An HTTP/1.x response's body, when its status is 200.
pub fn http_ok_body(raw: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(raw).ok()?;
    let (head, body) = text.split_once("\r\n\r\n")?;
    let status = head.lines().next()?;
    let mut parts = status.split_whitespace();
    let (proto, code) = (parts.next()?, parts.next()?);
    (proto.starts_with("HTTP/1.") && code == "200").then_some(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PODMAN_VERSION: &str = include_str!("../tests/fixtures/podman-version.json");
    const PODMAN_DOCKER: &str = include_str!("../tests/fixtures/podman-docker-emulation.json");
    const DOCKER_VERSION: &str = include_str!("../tests/fixtures/docker-version.json");
    const DOCKER_DOWN: &str = include_str!("../tests/fixtures/docker-version-not-running.json");
    const DOCKER_DOWN_ERR: &str = include_str!("../tests/fixtures/docker-not-running.stderr");
    const MACHINE_STOPPED: &str = include_str!("../tests/fixtures/podman-machine-stopped.stderr");
    const SPAWN_MISSING: &str = include_str!("../tests/fixtures/flatpak-spawn-missing.stderr");
    const SOCKET_VERSION: &str = include_str!("../tests/fixtures/podman-socket-version.json");
    const SOCKET_INFO: &str = include_str!("../tests/fixtures/podman-socket-info.json");
    const DOCKER_INFO: &str = include_str!("../tests/fixtures/docker-socket-info-rootless.json");

    #[test]
    fn podman_cli_version() {
        assert_eq!(
            cli_version(PODMAN_VERSION),
            Some(CliVersion {
                engine: Engine::Podman,
                version: "6.2.1".into(),
                answered: true
            })
        );
        // podman-docker's `docker` is Podman.
        assert_eq!(cli_version(PODMAN_DOCKER).unwrap().engine, Engine::Podman);
    }

    #[test]
    fn docker_cli_version_running_and_not() {
        assert_eq!(
            cli_version(DOCKER_VERSION),
            Some(CliVersion {
                engine: Engine::Docker,
                version: "27.4.1".into(),
                answered: true
            })
        );
        let down = cli_version(DOCKER_DOWN).unwrap();
        assert_eq!(down.engine, Engine::Docker);
        assert!(!down.answered);
        assert_eq!(failure(Some(1), DOCKER_DOWN_ERR), Failure::NotRunning);
    }

    #[test]
    fn docker_cli_talking_to_podman_is_podman() {
        let mut v: Value = serde_json::from_str(DOCKER_VERSION).unwrap();
        v["Server"] = serde_json::from_str(SOCKET_VERSION).unwrap();
        let read = cli_version(&v.to_string()).unwrap();
        assert_eq!(
            (read.engine, read.version.as_str()),
            (Engine::Podman, "6.2.1")
        );
    }

    #[test]
    fn failures_tell_missing_from_stopped() {
        assert_eq!(failure(Some(125), MACHINE_STOPPED), Failure::NotRunning);
        assert_eq!(failure(Some(1), SPAWN_MISSING), Failure::Missing);
        assert_eq!(failure(Some(127), ""), Failure::Missing);
        assert!(says_not_running(DOCKER_DOWN_ERR) && says_not_running(MACHINE_STOPPED));
        assert!(!says_not_running(SPAWN_MISSING));
        assert_eq!(cli_version("Error: something"), None);
        assert_eq!(cli_version(""), None);
    }

    #[test]
    fn socket_answers() {
        assert_eq!(
            socket_version(SOCKET_VERSION),
            Some((Engine::Podman, "6.2.1".into()))
        );
        let docker: Value = serde_json::from_str(DOCKER_VERSION).unwrap();
        assert_eq!(
            socket_version(&docker["Server"].to_string()),
            Some((Engine::Docker, "27.4.1".into()))
        );
        assert_eq!(socket_rootless(SOCKET_INFO), Some(true));
        assert_eq!(socket_rootless(DOCKER_INFO), Some(true));
        assert_eq!(
            socket_rootless(r#"{"SecurityOptions":["name=seccomp,profile=builtin"]}"#),
            Some(false)
        );
        assert_eq!(socket_rootless("{}"), None);
    }

    #[test]
    fn cli_rootless_answers() {
        assert_eq!(cli_rootless(Engine::Podman, "true\n"), Some(true));
        assert_eq!(cli_rootless(Engine::Podman, "false"), Some(false));
        assert_eq!(
            cli_rootless(
                Engine::Docker,
                r#"["name=seccomp,profile=builtin","name=rootless"]"#
            ),
            Some(true)
        );
        assert_eq!(cli_rootless(Engine::Docker, "Error"), None);
    }

    #[test]
    fn http_bodies() {
        let raw = b"HTTP/1.0 200 OK\r\nContent-Type: application/json\r\n\r\n{\"a\":1}";
        assert_eq!(http_ok_body(raw), Some("{\"a\":1}"));
        assert_eq!(http_ok_body(b"HTTP/1.1 404 Not Found\r\n\r\nno"), None);
        assert_eq!(http_ok_body(b"garbage"), None);
    }
}
