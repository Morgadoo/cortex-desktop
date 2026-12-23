//! A command on this computer, with the person's own access and a clean list of variables: what
//! ordinary programs need, and never a key of the app's.

use std::ffi::OsString;
use std::path::Path;

use tokio::process::Command;

#[cfg(not(windows))]
use crate::tools::command_path;
use crate::tools::connectors::mcp::inherited_env;

/// What a command gets besides the variables a local server gets ([`inherited_env`]): where the
/// person keeps the tools they develop with, and the agent that holds their SSH keys, so that
/// `git push` works. All are places, and none is a credential.
const DEVELOPMENT: &[&str] = &[
    "SSH_AUTH_SOCK",
    "GNUPGHOME",
    "CARGO_HOME",
    "RUSTUP_HOME",
    "GOPATH",
    "GOROOT",
    "GOBIN",
    "JAVA_HOME",
    "SDKMAN_DIR",
    "ANDROID_HOME",
    "ANDROID_SDK_ROOT",
    "DOTNET_ROOT",
    "GEM_HOME",
    "GEM_PATH",
    "RBENV_ROOT",
    "NODENV_ROOT",
    "FNM_DIR",
    "PNPM_HOME",
    "BUN_INSTALL",
    "DENO_INSTALL",
    "MISE_DATA_DIR",
    "VIRTUAL_ENV",
    "CONDA_PREFIX",
    "DOCKER_HOST",
    "KUBECONFIG",
    // NixOS.
    "NIX_PATH",
    "NIX_PROFILES",
    "NIX_SSL_CERT_FILE",
    "LOCALE_ARCHIVE",
];

/// The parts of a variable's name that say it holds a credential.
const CREDENTIALS: &[&str] = &["KEY", "TOKEN", "SECRET", "PASSWORD", "PASSWD", "CREDENTIAL"];

/// The variables a command on this computer gets, out of the app's own.
fn person(vars: impl IntoIterator<Item = (OsString, OsString)>) -> Vec<(OsString, OsString)> {
    let vars: Vec<_> = vars.into_iter().collect();
    let development = vars
        .iter()
        .filter(|(name, _)| name.to_str().is_some_and(|n| DEVELOPMENT.contains(&n)));
    let path = vars.iter().filter(|(name, _)| {
        name.to_str()
            .is_some_and(|n| n.eq_ignore_ascii_case("PATH"))
    });
    let own: Vec<_> = development.chain(path).cloned().collect();
    inherited_env(vars).into_iter().chain(own).collect()
}

/// The variables a command gets inside a disposable container (`-p --code
/// --unattended-container`), where the image's own are part of the work: all but the app's and
/// those that hold a credential.
fn image(vars: impl IntoIterator<Item = (OsString, OsString)>) -> Vec<(OsString, OsString)> {
    vars.into_iter()
        .filter(|(name, _)| {
            name.to_str().is_some_and(|n| {
                let name = n.to_ascii_uppercase();
                !name.starts_with("CORTEX_") && !CREDENTIALS.iter().any(|c| name.contains(c))
            })
        })
        .collect()
}

/// `program` in `dir` (the app's own when absent) with a clean list of variables: the person's, or
/// the image's inside a disposable `container`.
fn program(program: &str, dir: Option<&Path>, container: bool) -> Command {
    let vars = std::env::vars_os();
    let mut process = Command::new(program);
    process
        .env_clear()
        .envs(if container { image(vars) } else { person(vars) });
    if let Some(dir) = dir {
        process.current_dir(dir);
    }
    crate::support::child::without_open_files(&mut process);
    process
}

/// The command line `line` in `dir` on this computer, with the `PATH` the app has.
pub(crate) fn shell_line(line: &str, dir: Option<&Path>, container: bool) -> Command {
    let (name, flag) = if cfg!(windows) {
        ("cmd", "/C")
    } else {
        ("sh", "-c")
    };
    let mut process = program(name, dir, container);
    process.args([flag, line]);
    process
}

/// Lets `process` find programs where the person's own terminal finds them: a windowed app does
/// not have that `PATH`.
pub(crate) async fn on_their_path(mut process: Command) -> Command {
    #[cfg(not(windows))]
    process.env("PATH", command_path::search_path().await);
    process
}

/// What `call` runs, on this computer.
pub(super) async fn command(call: &super::Call, dir: &Path, container: bool) -> Command {
    let process = match &call.script {
        Some((name, args)) => {
            let mut process = program(name, Some(dir), container);
            process.args(args);
            process
        }
        None => shell_line(&call.command, Some(dir), container),
    };
    let mut process = on_their_path(process).await;
    // Vault secrets granted to the chat's agent, as environment variables.
    process.envs(crate::chat::vault::current());
    process
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(vars: Vec<(OsString, OsString)>) -> Vec<String> {
        let mut names: Vec<_> = vars
            .into_iter()
            .map(|(name, _)| name.to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn app() -> Vec<(OsString, OsString)> {
        [
            "PATH",
            "HOME",
            "LANG",
            "LC_ALL",
            "TMPDIR",
            "WAYLAND_DISPLAY",
            "https_proxy",
            "SSH_AUTH_SOCK",
            "JAVA_HOME",
            "MADE_UP_API_KEY",
            "GITHUB_TOKEN",
            "AWS_SECRET_ACCESS_KEY",
            "CORTEX_BROWSER",
            "LD_LIBRARY_PATH",
            "JAVA_OPTS",
        ]
        .map(|name| (name.into(), "x".into()))
        .to_vec()
    }

    #[test]
    fn a_command_on_this_computer_gets_what_programs_need_and_no_key() {
        assert_eq!(
            names(person(app())),
            [
                "HOME",
                "JAVA_HOME",
                "LANG",
                "LC_ALL",
                "PATH",
                "SSH_AUTH_SOCK",
                "TMPDIR",
                "WAYLAND_DISPLAY",
                "https_proxy",
            ]
        );
    }

    #[test]
    fn in_a_container_the_image_keeps_its_own_variables_and_still_no_key() {
        let kept = names(image(app()));
        assert!(kept.contains(&"JAVA_OPTS".into()) && kept.contains(&"PATH".into()));
        for name in kept {
            assert!(
                !name.starts_with("CORTEX_") && !CREDENTIALS.iter().any(|c| name.contains(c)),
                "{name}"
            );
        }
    }

    /// Cargo sets `CARGO_PKG_NAME` in this process, as the app's own environment would hold a key.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_command_does_not_see_the_apps_own_variables() {
        assert!(std::env::var_os("CARGO_PKG_NAME").is_some());
        let dir = tempfile::tempdir().unwrap();
        let line = "echo \"[$CARGO_PKG_NAME]\"; test -n \"$HOME\" && git --version";
        let out = on_their_path(shell_line(line, Some(dir.path()), false))
            .await
            .output()
            .await
            .unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(text.starts_with("[]\ngit version"), "{text}");
    }
}
