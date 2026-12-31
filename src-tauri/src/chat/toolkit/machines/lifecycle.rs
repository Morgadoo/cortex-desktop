//! An agent's machine from birth to removal (roadmap R6.3, report 07 §6.2 and §7 F1): create,
//! start, stop, destroy and status of one Podman container per agent, through the same command
//! line the image build uses.
//!
//! Nothing about a machine is remembered here. Each container and home volume carries the labels
//! of its [`Owner`], the agent and the installation of the app, and every call asks Podman for the
//! labelled list: after a restart (of the app or of the computer) the state is whatever Podman
//! says. The same labels keep the app's hands off everything else, another installation's machines
//! included: it stops, starts and removes only what is in that list.
//!
//! A machine is locked down by default: rootless, the person's user mapped in, no capability but
//! the one Chromium's sandbox needs, no new privileges, a process cap, and no network of its
//! own. Unless the agent's mode is "none", it gets the relay folder its proxy dials into
//! ([`super::proxy`], R6.12, decision C8). At most [`LIMIT`] machines run at once (C11).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use cortex_machines::egress::MachineNetwork;
use cortex_machines::policy;
use cortex_machines::snapshots::{self, Owner, AGENT_LABEL, INSTALL_LABEL};

use super::control::Ending;
use super::image::{self, ImageEvent, ImageStatus, MachineImage, Runner};
use super::{MachineConfig, MachineStart, MachineState, Machines};
use crate::chat::error::ChatError;

/// A failure as the state the page shows.
fn error(e: ChatError) -> MachineState {
    MachineState::Error {
        message: e.to_string(),
    }
}

/// Something of the machine's name that does not carry its labels.
fn not_ours(what: &str, name: &str) -> ChatError {
    ChatError::Invalid(format!(
        "A {what} named {name} exists that this copy of Cortex did not create, so it was left alone. If nothing else uses it, rename or remove it, then try again."
    ))
}

/// What the agent is told when it starts a machine that it does not hold.
const NOT_YOURS: &str = "The user has this machine, paused it or asked to stop it. Do not try again until they let you go on from the agent's page.";

/// How many machines may run at the same time (decision C11).
pub(crate) const LIMIT: usize = 2;

const NETWORK_LABEL: &str = "cortex.machine.network";
const IMAGE_LABEL: &str = "cortex.machine.image";

/// Where the relay's folder is mounted in the machine, and the proxy programs there are told to
/// use (`assets/desktop/net-relay.py`).
const RELAY_MOUNT: &str = "/run/cortex-net";
const PROXY: &str = "http://127.0.0.1:3128";

/// The folder of `agent`'s relay socket under the machines' `net` folder.
pub(crate) fn net_dir(root: &Path, agent: &str) -> PathBuf {
    root.join(agent)
}

/// Whether a machine with this setting gets the relay (any mode but "none").
fn relayed(config: &MachineConfig) -> bool {
    config.network != MachineNetwork::None
}

pub(super) fn args(parts: &[&str]) -> Vec<OsString> {
    parts.iter().map(OsString::from).collect()
}

/// The arguments after `podman` that make the machine's home volume, labelled, unless it is
/// already there.
pub(crate) fn volume_args(owner: Owner<'_>) -> Vec<OsString> {
    let mut out = args(&["volume", "create", "--ignore"]);
    for label in owner.labels() {
        out.extend(args(&["--label", &label]));
    }
    out.push(owner.home().into());
    out
}

/// The arguments after `podman` that make the machine's container from `tag`, with its relay
/// folder `net` when it has network. The image's own command starts the screen (and the relay
/// when `/run/cortex-net` is there).
pub(crate) fn create_args(
    owner: Owner<'_>,
    config: &MachineConfig,
    tag: &str,
    net: &Path,
) -> Vec<OsString> {
    let network = if relayed(config) { "proxy" } else { "off" };
    let [install, agent] = owner.labels();
    let mut out = args(&[
        "create",
        "--name",
        &owner.container(),
        "--hostname",
        "cortex-machine",
        "--label",
        &install,
        "--label",
        &agent,
        "--label",
        &format!("{NETWORK_LABEL}={network}"),
        "--label",
        &format!("{IMAGE_LABEL}={tag}"),
        // The agent user (uid 1000 in the image) is the person outside: files come back theirs.
        "--userns=keep-id",
        "--cap-drop=all",
        // Chromium's sandbox chroots its children; Podman's seccomp profile allows `chroot` only
        // with this capability (R6.12 design D8). With no-new-privileges it grants nothing else.
        "--cap-add=SYS_CHROOT",
        "--security-opt",
        "no-new-privileges",
        "--pids-limit",
        "2048",
        // Chromium's shared memory (report 07 §5.1).
        "--shm-size",
        "1g",
        // No network of its own, ever: the app's proxy is its only way out.
        "--network",
        "none",
    ]);
    if relayed(config) {
        // `Z`: relabelled for this container only. The relay owns the socket; the app dials it.
        let mount = format!("{}:{RELAY_MOUNT}:Z", net.display());
        out.extend(args(&["--volume", &mount]));
        for name in [
            "CORTEX_PROXY",
            "http_proxy",
            "https_proxy",
            "HTTP_PROXY",
            "HTTPS_PROXY",
        ] {
            out.extend(args(&["--env", &format!("{name}={PROXY}")]));
        }
        for name in ["no_proxy", "NO_PROXY"] {
            out.extend(args(&["--env", &format!("{name}=localhost,127.0.0.1")]));
        }
    }
    out.extend(args(&[
        "--volume",
        &format!("{}:/home/agent", owner.home()),
        tag,
    ]));
    out
}

/// Every machine of the installation `install`, whatever its state, as JSON.
fn list_args(install: &str) -> Vec<OsString> {
    args(&[
        "ps",
        "--all",
        "--filter",
        &format!("label={INSTALL_LABEL}={install}"),
        "--format",
        "json",
    ])
}

/// A machine Podman knows, read from the labelled list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    /// The container's id: what stop, start and remove act on.
    pub id: String,
    pub name: String,
    pub agent: String,
    pub state: MachineState,
    /// Made with the relay folder (any mode but "none").
    pub relayed: bool,
    pub image: String,
}

/// Podman's container state as the page's state. How a container exited does not say whether
/// it crashed: the image's screen ends with 139 when `podman stop` stops it (measured on the
/// R6.2 image), so every exit reads as stopped; telling a crash apart is the live screen's
/// (R6.5) job.
fn state_of(state: &str) -> MachineState {
    match state {
        "running" | "paused" => MachineState::Running,
        "created" | "configured" | "exited" | "stopped" => MachineState::Stopped,
        other => MachineState::Error {
            message: format!("Podman says the machine is {other}."),
        },
    }
}

/// Reads `podman ps --format json`: the machines of the installation `install`, each in the one
/// container that bears its name, so an agent never has two.
pub(crate) fn parse_list(json: &str, install: &str) -> Result<Vec<Found>, ChatError> {
    if json.trim().is_empty() {
        return Ok(Vec::new());
    }
    let rows: Vec<serde_json::Value> = serde_json::from_str(json)
        .map_err(|e| ChatError::Internal(format!("Could not read Podman's list: {e}")))?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            let label = |key: &str| row["Labels"][key].as_str().map(str::to_string);
            let (agent, name) = (label(AGENT_LABEL)?, row["Names"][0].as_str()?.to_string());
            let owner = Owner {
                install,
                agent: &agent,
            };
            if !owner.has(&row["Labels"]) || name != owner.container() {
                return None;
            }
            Some(Found {
                id: row["Id"].as_str()?.to_string(),
                name,
                agent,
                state: state_of(row["State"].as_str().unwrap_or_default()),
                relayed: label(NETWORK_LABEL).as_deref() == Some("proxy"),
                image: label(IMAGE_LABEL).unwrap_or_default(),
            })
        })
        .collect())
}

/// Runs the machines of one app: Podman behind a [`Runner`], the app's [`Machines`] and the
/// image's state, and where the image's build context goes.
pub(crate) struct Manager<'a> {
    pub runner: &'a dyn Runner,
    pub machines: &'a Machines,
    pub image: &'a MachineImage,
    pub image_dir: PathBuf,
    /// The machines' relay folders, one per agent ([`net_dir`]).
    pub net_root: PathBuf,
    /// Which installation of the app this is ([`image::install_id`]).
    pub install: String,
}

type OnEvent<'e> = &'e mut (dyn FnMut(ImageEvent) + Send);

impl<'a> Manager<'a> {
    /// The manager on this computer's Podman, with the build context under `config_dir`.
    pub(crate) fn podman(
        machines: &'a Machines,
        image: &'a MachineImage,
        config_dir: &std::path::Path,
    ) -> Self {
        let image_dir = image::context_dir(config_dir);
        Manager {
            runner: &image::Podman,
            machines,
            image,
            install: image::install_id(&image_dir),
            image_dir,
            net_root: image::net_root(config_dir),
        }
    }
}

impl Manager<'_> {
    /// Whose the machine of `agent` is.
    pub(crate) fn owner<'o>(&'o self, agent: &'o str) -> Owner<'o> {
        Owner {
            install: &self.install,
            agent,
        }
    }

    /// Every machine Podman has of this installation.
    pub(crate) async fn list(&self) -> Result<Vec<Found>, ChatError> {
        let json = self.runner.output(&list_args(&self.install)).await?;
        parse_list(&json, &self.install)
    }

    pub(super) async fn mine(&self, agent: &str) -> Result<Option<Found>, ChatError> {
        Ok(self.list().await?.into_iter().find(|m| m.agent == agent))
    }

    /// The machine's state; `config` is the agent's `machine` setting (`None`: no machine).
    pub(crate) async fn status(&self, agent: &str, config: Option<&MachineConfig>) -> MachineState {
        if config.is_none() {
            return MachineState::None;
        }
        if !self.runner.reachable() {
            return MachineState::Unavailable;
        }
        if self.machines.is_building(agent) {
            return MachineState::Building;
        }
        match self.mine(agent).await {
            Ok(Some(found)) => found.state,
            // Gone (removed by hand, or never made): starting makes it again.
            Ok(None) => MachineState::Stopped,
            Err(e) => error(e),
        }
    }

    /// Builds the image if it is missing; while it builds, the agent's state is "building".
    async fn ensure_image(
        &self,
        agent: &str,
        on_event: OnEvent<'_>,
    ) -> Result<String, MachineState> {
        self.machines.set_building(agent, true);
        let status = image::build_with(self.image, self.runner, &self.image_dir, on_event).await;
        self.machines.set_building(agent, false);
        match status {
            ImageStatus::Ready => Ok(image::image_tag()),
            ImageStatus::Unavailable => Err(MachineState::Unavailable),
            ImageStatus::Building => Err(MachineState::Building),
            ImageStatus::Failed { error } => Err(MachineState::Error {
                message: format!("The machine's image did not build.\n{error}"),
            }),
            ImageStatus::Missing => Err(MachineState::Error {
                message: "The machine's image is missing.".into(),
            }),
        }
    }

    /// Makes the home volume unless it is there. One of that name without the owner's labels is
    /// someone else's, and no machine gets it.
    pub(super) async fn make_home(&self, agent: &str) -> Result<(), ChatError> {
        let owner = self.owner(agent);
        self.runner.output(&volume_args(owner)).await?;
        match self.disk(agent).await?.home {
            Some(_) => Ok(()),
            None => Err(not_ours("volume", &owner.home())),
        }
    }

    /// Makes the volume (if new) and the container. Refuses when a container of that name exists
    /// that the app did not make: it is someone else's.
    async fn make(&self, agent: &str, config: &MachineConfig, tag: &str) -> Result<(), ChatError> {
        self.make_home(agent).await?;
        let net = net_dir(&self.net_root, agent);
        if relayed(config) {
            make_private_dir(&net)?;
        }
        let name = self.owner(agent).container();
        if self
            .runner
            .succeeds(&args(&["container", "exists", &name]))
            .await
        {
            return Err(not_ours("container", &name));
        }
        self.runner
            .output(&create_args(self.owner(agent), config, tag, &net))
            .await
            .map(drop)
    }

    /// Ensures the image, then makes the machine. A machine that exists keeps its state.
    pub(crate) async fn create(
        &self,
        agent: &str,
        config: &MachineConfig,
        on_event: OnEvent<'_>,
    ) -> MachineState {
        if !crate::chat::store::valid_id(agent) {
            return MachineState::Error {
                message: "Invalid agent id.".into(),
            };
        }
        if !self.runner.reachable() {
            return MachineState::Unavailable;
        }
        let _one = self.machines.changing.lock().await;
        match self.mine(agent).await {
            Ok(Some(found)) => return found.state,
            Ok(None) => {}
            Err(e) => return error(e),
        }
        let tag = match self.ensure_image(agent, on_event).await {
            Ok(tag) => tag,
            Err(state) => return state,
        };
        match self.make(agent, config, &tag).await {
            Ok(()) => MachineState::Stopped,
            Err(e) => error(e),
        }
    }

    /// [`start_as`](Self::start_as), asked by the person.
    #[cfg(test)]
    pub(crate) async fn start(
        &self,
        agent: &str,
        config: &MachineConfig,
        on_event: OnEvent<'_>,
    ) -> MachineStart {
        let config = || Some(config.clone());
        self.start_as(agent, &config, on_event, false).await
    }

    /// Starts the machine unless [`LIMIT`] others run (then `Refused` with their agents' ids).
    /// A container that is missing, or was made with another network setting or image, is made
    /// again first; the home volume stays. `config` is asked once it is this start's turn: `None`
    /// when the agent has no machine any more. Asked by the agent itself (`by_agent`) or by the
    /// person: an agent that does not hold its machine cannot start it, as the person has it or
    /// its stop or removal may have failed.
    pub(crate) async fn start_as(
        &self,
        agent: &str,
        config: &(dyn Fn() -> Option<MachineConfig> + Sync),
        on_event: OnEvent<'_>,
        by_agent: bool,
    ) -> MachineStart {
        let done = |state| MachineStart::Done { state };
        if !crate::chat::store::valid_id(agent) {
            return done(MachineState::Error {
                message: "Invalid agent id.".into(),
            });
        }
        if !self.runner.reachable() {
            return done(MachineState::Unavailable);
        }
        let controls = &self.machines.controls;
        // The counter first: a stop asked for between the two is seen by one of them.
        let stops = controls.stops(agent);
        let not_yours = || {
            let its_own = policy::agent_may_act(controls.control(agent));
            let refused = by_agent && !(its_own && controls.stops(agent) == stops);
            refused.then(|| MachineState::Error {
                message: NOT_YOURS.into(),
            })
        };
        // Looked at on arrival, where a stop can be under way that is over when the turn comes,
        // and again then: a stop or a removal asked for since can be over too.
        if let Some(refused) = not_yours() {
            return done(refused);
        }
        // One change at a time: two starts must not both see one free place.
        let _one = self.machines.changing.lock().await;
        if let Some(refused) = not_yours() {
            return done(refused);
        }
        let Some(config) = &config() else {
            return done(MachineState::Error {
                message: "This agent has no machine.".into(),
            });
        };
        let all = match self.list().await {
            Ok(all) => all,
            Err(e) => return done(error(e)),
        };
        let mine = all.iter().find(|m| m.agent == agent);
        if mine.is_some_and(|m| m.state == MachineState::Running) {
            return done(MachineState::Running);
        }
        let running: Vec<String> = all
            .iter()
            .filter(|m| m.agent != agent && m.state == MachineState::Running)
            .map(|m| m.agent.clone())
            .collect();
        if running.len() >= LIMIT {
            return MachineStart::Refused { running };
        }
        let current =
            mine.filter(|m| m.relayed == relayed(config) && m.image == image::image_tag());
        let id = match current {
            Some(m) => m.id.clone(),
            None => {
                if let Some(old) = mine {
                    if let Err(e) = self.runner.output(&args(&["rm", "--force", &old.id])).await {
                        return done(error(e));
                    }
                }
                let tag = match self.ensure_image(agent, on_event).await {
                    Ok(tag) => tag,
                    Err(state) => return done(state),
                };
                if let Err(e) = self.make(agent, config, &tag).await {
                    return done(error(e));
                }
                self.owner(agent).container()
            }
        };
        // Building the image takes minutes, and the person can have asked for something meanwhile.
        if let Some(refused) = not_yours() {
            return done(refused);
        }
        match self.runner.output(&args(&["start", &id])).await {
            Ok(_) => done(MachineState::Running),
            Err(e) => done(error(e)),
        }
    }

    /// Stops the machine, giving its screen ten seconds to close.
    pub(crate) async fn stop(&self, agent: &str) -> MachineState {
        // At once, also while another change of a machine is waited for.
        let ending = self.let_nobody_act(agent);
        if !self.runner.reachable() {
            return MachineState::Unavailable;
        }
        let _one = self.machines.changing.lock().await;
        match self.stop_held(agent).await {
            Ok(()) => {
                ending.done();
                MachineState::Stopped
            }
            Err(e) => error(e),
        }
    }

    /// Pauses the agent and ends the machine's live screen and its proxy, before Podman is asked
    /// to end the machine: that can fail, and then the person's stop still holds for the agent.
    /// Paused first, so that no proxy opens after this one closed.
    pub(crate) fn let_nobody_act(&self, agent: &str) -> Ending {
        let ending = self.machines.controls.ending(agent);
        self.machines.streams.end_agent(agent);
        self.machines.net.close(agent);
        ending
    }

    /// Has Podman end the machine, for a caller that let nobody act on it and holds the
    /// one-change-at-a-time lock.
    pub(super) async fn stop_held(&self, agent: &str) -> Result<(), ChatError> {
        match self.mine(agent).await? {
            Some(found) if found.state != MachineState::Stopped => self.end(&found.id).await,
            _ => Ok(()),
        }
    }

    async fn end(&self, id: &str) -> Result<(), ChatError> {
        let stop = args(&["stop", "--time", "10", id]);
        if self.runner.output(&stop).await.is_ok() {
            return Ok(());
        }
        // Podman refuses to stop a frozen one, which a copy that was cut short leaves.
        self.runner.succeeds(&args(&["unpause", id])).await;
        self.runner.output(&stop).await.map(drop)
    }

    /// [`remove`](Self::remove) with nothing left to do after it.
    #[cfg(test)]
    pub(crate) async fn destroy(&self, agent: &str) -> Result<(), ChatError> {
        self.remove(agent, || Ok(())).await
    }

    /// Removes the agent's labelled containers and volumes: its home and its restore points
    /// (R6.13), which carry the same label. Then `forget` takes the machine off the agent's
    /// record, before anything that waits its turn can start it again.
    pub(crate) async fn remove<T>(
        &self,
        agent: &str,
        forget: impl FnOnce() -> Result<T, ChatError> + Send,
    ) -> Result<T, ChatError> {
        let ending = self.let_nobody_act(agent);
        if !self.runner.reachable() {
            return Err(ChatError::Invalid("Podman cannot be reached.".into()));
        }
        let _one = self.machines.changing.lock().await;
        if let Some(found) = self.mine(agent).await? {
            self.runner
                .output(&args(&["rm", "--force", "--time", "5", &found.id]))
                .await?;
        }
        let owner = self.owner(agent);
        let volumes = self
            .runner
            .output(&super::snapshots::list_args(&self.install))
            .await?;
        for volume in snapshots::volumes_of(&volumes, owner).map_err(ChatError::Internal)? {
            self.runner
                .output(&args(&["volume", "rm", "--force", &volume]))
                .await?;
        }
        // The relay folder is the app's own; nothing else is in it but the relay's socket.
        let net = net_dir(&self.net_root, agent);
        if net.exists() {
            std::fs::remove_dir_all(&net).map_err(|e| {
                ChatError::Internal(format!("Could not remove {}: {e}", net.display()))
            })?;
        }
        let forgotten = forget()?;
        ending.done();
        Ok(forgotten)
    }
}

/// Makes `dir` (and its parents), readable by this user only.
fn make_private_dir(dir: &Path) -> Result<(), ChatError> {
    let failed =
        |e: std::io::Error| ChatError::Internal(format!("Could not make {}: {e}", dir.display()));
    std::fs::create_dir_all(dir).map_err(failed)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).map_err(failed)?;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod fake;
#[cfg(test)]
mod real_tests;
#[cfg(test)]
mod tests;
