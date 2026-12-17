//! What the Ligação "Podman / Docker" shows: one state and one next step, from what detection
//! found. Pure, so every case is tested without an engine.

use serde::Serialize;

use crate::detect::{Os, Outcome};
use crate::{Engine, Preference, Via};

/// The engine's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum State {
    Ready,
    NotRunning,
    NotInstalled,
}

/// The one thing to do next. The window words it; the app never does it for the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum NextStep {
    /// Nothing to fix: check again when wanted.
    Verify,
    /// `sudo systemctl start docker`.
    StartDockerService,
    /// Docker Desktop (macOS, Windows) is closed.
    OpenDockerDesktop,
    /// `podman machine start` (macOS, Windows).
    StartPodmanMachine,
    /// `systemctl --user enable --now podman.socket`: only the socket was found, and it is dead.
    StartPodmanSocket,
    /// Docker's socket is there but this user may not use it.
    JoinDockerGroup,
    InstallLinux,
    InstallMacos,
    InstallWindows,
    /// Inside the Flatpak: give the app the host's Podman socket.
    FlatpakAccess,
}

/// The Ligação's status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ContainersStatus {
    pub state: State,
    pub engine: Option<Engine>,
    pub version: Option<String>,
    pub rootless: Option<bool>,
    pub via: Option<Via>,
    /// The API socket that answered.
    pub socket: Option<String>,
    pub next: NextStep,
    pub os: Os,
    /// The preference it was found with.
    pub preference: Preference,
}

/// Turns what detection found into the Ligação's status: the first engine that answered, in
/// the preference's order; else the first that is installed but stopped; else not installed.
pub fn summarize(
    outcomes: &[Outcome],
    preference: Preference,
    os: Os,
    flatpak: bool,
) -> ContainersStatus {
    let base = ContainersStatus {
        state: State::NotInstalled,
        engine: None,
        version: None,
        rootless: None,
        via: None,
        socket: None,
        next: NextStep::Verify,
        os,
        preference,
    };
    let allowed = preference.engines();
    for &engine in allowed {
        let found = outcomes.iter().find_map(|o| match o {
            Outcome::Ready(f) if f.engine == engine => Some(f),
            _ => None,
        });
        if let Some(f) = found {
            return ContainersStatus {
                state: State::Ready,
                engine: Some(f.engine),
                version: Some(f.version.clone()),
                rootless: f.rootless,
                via: Some(f.via),
                socket: f.socket.as_ref().map(|p| p.to_string_lossy().into_owned()),
                ..base
            };
        }
    }
    for &want in allowed {
        let stopped = outcomes
            .iter()
            .find(|o| matches!(o, Outcome::NotRunning { engine, .. } if *engine == want));
        if let Some(Outcome::NotRunning {
            engine,
            via,
            version,
            denied,
        }) = stopped
        {
            return ContainersStatus {
                state: State::NotRunning,
                engine: Some(*engine),
                version: version.clone(),
                via: Some(*via),
                next: start_step(*engine, *via, *denied, os),
                ..base
            };
        }
    }
    ContainersStatus {
        next: install_step(os, flatpak),
        ..base
    }
}

fn start_step(engine: Engine, via: Via, denied: bool, os: Os) -> NextStep {
    match (engine, os) {
        (Engine::Docker, _) if denied => NextStep::JoinDockerGroup,
        (Engine::Docker, Os::Linux) => NextStep::StartDockerService,
        (Engine::Docker, _) => NextStep::OpenDockerDesktop,
        (Engine::Podman, Os::Linux) if via == Via::Socket => NextStep::StartPodmanSocket,
        // Linux Podman has no daemon; when its command fails, checking again is all to do.
        (Engine::Podman, Os::Linux) => NextStep::Verify,
        (Engine::Podman, _) => NextStep::StartPodmanMachine,
    }
}

fn install_step(os: Os, flatpak: bool) -> NextStep {
    match os {
        Os::Linux if flatpak => NextStep::FlatpakAccess,
        Os::Linux => NextStep::InstallLinux,
        Os::Macos => NextStep::InstallMacos,
        Os::Windows => NextStep::InstallWindows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::Found;

    fn ready(engine: Engine, version: &str, via: Via) -> Outcome {
        Outcome::Ready(Found {
            engine,
            version: version.into(),
            rootless: Some(true),
            via,
            socket: (via == Via::Socket).then(|| "/run/user/1000/podman/podman.sock".into()),
        })
    }

    fn stopped(engine: Engine, via: Via, denied: bool) -> Outcome {
        Outcome::NotRunning {
            engine,
            via,
            version: Some("27.4.1".into()),
            denied,
        }
    }

    #[test]
    fn podman_ready_only_needs_verify() {
        let s = summarize(
            &[Outcome::Absent, ready(Engine::Podman, "6.2.1", Via::Socket)],
            Preference::Auto,
            Os::Linux,
            false,
        );
        assert_eq!(s.state, State::Ready);
        assert_eq!(s.engine, Some(Engine::Podman));
        assert_eq!(s.version.as_deref(), Some("6.2.1"));
        assert_eq!(s.rootless, Some(true));
        assert_eq!(
            s.socket.as_deref(),
            Some("/run/user/1000/podman/podman.sock")
        );
        assert_eq!(s.next, NextStep::Verify);
    }

    #[test]
    fn the_preference_picks_between_two() {
        let both = [
            ready(Engine::Docker, "27.4.1", Via::Socket),
            ready(Engine::Podman, "6.2.1", Via::Cli),
        ];
        let auto = summarize(&both, Preference::Auto, Os::Linux, false);
        assert_eq!(auto.engine, Some(Engine::Podman));
        let docker = summarize(&both, Preference::Docker, Os::Linux, false);
        assert_eq!(docker.engine, Some(Engine::Docker));
        // Only Docker there, Podman wanted: not installed.
        let only_docker = [ready(Engine::Docker, "27.4.1", Via::Cli)];
        let podman = summarize(&only_docker, Preference::Podman, Os::Linux, false);
        assert_eq!(podman.state, State::NotInstalled);
        assert_eq!(podman.next, NextStep::InstallLinux);
    }

    #[test]
    fn a_ready_engine_beats_a_stopped_one() {
        let s = summarize(
            &[
                stopped(Engine::Podman, Via::Socket, false),
                ready(Engine::Docker, "27.4.1", Via::Cli),
            ],
            Preference::Auto,
            Os::Linux,
            false,
        );
        assert_eq!((s.state, s.engine), (State::Ready, Some(Engine::Docker)));
    }

    #[test]
    fn not_running_says_how_to_start_it() {
        let one = |o: Outcome, os: Os| summarize(&[o], Preference::Auto, os, false);
        let docker = one(stopped(Engine::Docker, Via::Cli, false), Os::Linux);
        assert_eq!(docker.state, State::NotRunning);
        assert_eq!(docker.version.as_deref(), Some("27.4.1"));
        assert_eq!(docker.next, NextStep::StartDockerService);
        assert_eq!(
            one(stopped(Engine::Docker, Via::Cli, false), Os::Macos).next,
            NextStep::OpenDockerDesktop
        );
        assert_eq!(
            one(stopped(Engine::Docker, Via::Socket, true), Os::Linux).next,
            NextStep::JoinDockerGroup
        );
        assert_eq!(
            one(stopped(Engine::Podman, Via::Cli, false), Os::Windows).next,
            NextStep::StartPodmanMachine
        );
        assert_eq!(
            one(stopped(Engine::Podman, Via::Socket, false), Os::Linux).next,
            NextStep::StartPodmanSocket
        );
    }

    #[test]
    fn not_installed_says_how_to_install_per_system() {
        let none = [Outcome::Absent, Outcome::Absent];
        let next = |os, flatpak| summarize(&none, Preference::Auto, os, flatpak).next;
        assert_eq!(next(Os::Linux, false), NextStep::InstallLinux);
        assert_eq!(next(Os::Macos, false), NextStep::InstallMacos);
        assert_eq!(next(Os::Windows, false), NextStep::InstallWindows);
        assert_eq!(next(Os::Linux, true), NextStep::FlatpakAccess);
        let s = summarize(&[], Preference::Auto, Os::Linux, false);
        assert_eq!((s.state, s.engine), (State::NotInstalled, None));
    }

    #[test]
    fn it_travels_as_camel_case() {
        let s = summarize(
            &[ready(Engine::Podman, "6.2.1", Via::Host)],
            Preference::Auto,
            Os::Linux,
            false,
        );
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["state"], "ready");
        assert_eq!(v["engine"], "podman");
        assert_eq!(v["via"], "host");
        assert_eq!(v["next"], "verify");
    }
}
