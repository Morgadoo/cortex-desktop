//! Restore points of an agent machine's disk (roadmap R6.13, decision C10): making one, going
//! back to one, listing, deleting and pruning them, through the same Podman command line as the
//! rest of the machine's life.
//!
//! The disk is the machine's home volume; a point is a volume `cortex-agent-<installation>-<id>-snap-<n>`
//! with the machine's labels, filled by `podman unshare cp -a --reflink=always`, which shares blocks
//! with the home on btrfs and XFS (a copy of 350 MB took 0.6 s and no space on this project's
//! development computer) and is tried again as a plain copy where the filesystem refuses. The
//! rules (names, labels, retention, space) are `cortex_machines::snapshots`; nothing is
//! remembered here: every call reads Podman's labelled list, and a volume without those
//! labels is never read, written or removed.

use std::collections::HashSet;
use std::ffi::OsString;
use std::sync::Mutex;

use cortex_machines::policy::{Change, Control};
use cortex_machines::snapshots::{self as rules, CopyKind, Disk, PointTrigger, RestorePoint};
use serde::Serialize;

use super::control::Ending;
use super::lifecycle::{args, Manager};
use super::MachineState;
use crate::chat::error::ChatError;

/// What creating a restore point did, as the window hears it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "outcome")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum PointOutcome {
    Done {
        point: RestorePoint,
    },
    /// Refused: too little free space where the volumes are kept.
    LowSpace {
        #[cfg_attr(feature = "typescript", ts(type = "number"))]
        free: u64,
        #[cfg_attr(feature = "typescript", ts(type = "number"))]
        needed: u64,
    },
}

/// What going back to a restore point did, as the window hears it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "outcome")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum RestoreOutcome {
    /// Done: the machine's state now, and the point that holds the state from just before.
    Done { state: MachineState, undo: u32 },
    LowSpace {
        #[cfg_attr(feature = "typescript", ts(type = "number"))]
        free: u64,
        #[cfg_attr(feature = "typescript", ts(type = "number"))]
        needed: u64,
    },
}

/// What [`Manager::restore`] did. `was_running` says the machine ran before and was stopped, so
/// the caller starts it again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WentBack {
    Done {
        /// The point gone back to.
        point: RestorePoint,
        /// The point made first, of the state from just before.
        undo: RestorePoint,
        was_running: bool,
    },
    LowSpace {
        free: u64,
        needed: u64,
        was_running: bool,
    },
}

/// The chats whose first action on a machine already got its restore point, while the app runs
/// (in [`super::Machines`]): one chat makes one point, not one per click.
#[derive(Default)]
pub(crate) struct Chats(Mutex<HashSet<(String, String)>>);

impl Chats {
    /// Whether this is the first time `chat` is seen for `agent`; it is remembered.
    pub(crate) fn first(&self, agent: &str, chat: &str) -> bool {
        let mut seen = self.0.lock().unwrap_or_else(|e| e.into_inner());
        seen.insert((agent.to_string(), chat.to_string()))
    }
}

/// The arguments after `podman` that list every volume of the installation `install`: the homes
/// and the points of its agents.
pub(crate) fn list_args(install: &str) -> Vec<OsString> {
    let filter = format!("label={}={install}", rules::INSTALL_LABEL);
    args(&["volume", "ls", "--filter", &filter, "--format", "json"])
}

/// … that make the volume of a new point, labelled.
pub(crate) fn point_args(
    owner: rules::Owner<'_>,
    number: u32,
    trigger: PointTrigger,
    name: &str,
    bytes: u64,
) -> Vec<OsString> {
    let mut out = args(&["volume", "create"]);
    for label in rules::labels(owner, number, trigger, name, bytes) {
        out.extend(args(&["--label", &label]));
    }
    out.push(owner.point(number).into());
    out
}

/// … that copy everything in the folder `from` into the folder `to`, owners and times kept, in
/// the user namespace rootless Podman keeps its storage in. `--` ends the options: the paths
/// are Podman's own, but nothing after it can be read as one.
pub(crate) fn copy_args(from: &str, to: &str, kind: CopyKind) -> Vec<OsString> {
    let reflink = match kind {
        CopyKind::Shared => "--reflink=always",
        CopyKind::Full => "--reflink=auto",
    };
    let (from, to) = (format!("{from}/."), format!("{to}/"));
    args(&["unshare", "cp", "-a", reflink, "--", &from, &to])
}

fn lost(what: &str) -> ChatError {
    ChatError::Internal(format!("Could not read {what} of the machine's disk."))
}

impl Manager<'_> {
    /// `agent`'s disk as Podman lists it now.
    pub(super) async fn disk(&self, agent: &str) -> Result<Disk, ChatError> {
        let json = self.runner.output(&list_args(&self.install)).await?;
        rules::read_disk(&json, self.owner(agent)).map_err(ChatError::Internal)
    }

    /// The size of the folder `path` and the free space of its filesystem, in bytes.
    async fn measure(&self, path: &str) -> Result<(u64, u64), ChatError> {
        let size = self
            .runner
            .output(&args(&["unshare", "du", "-sb", "--", path]))
            .await?;
        let free = self
            .runner
            .output(&args(&["unshare", "stat", "-f", "-c", "%a %S", "--", path]))
            .await?;
        Ok((
            rules::read_size(&size).ok_or_else(|| lost("the size"))?,
            rules::read_free(&free).ok_or_else(|| lost("the free space"))?,
        ))
    }

    /// Where the volume `name` keeps its files.
    async fn mountpoint(&self, name: &str) -> Result<String, ChatError> {
        let format = "{{.Mountpoint}}";
        let out = self
            .runner
            .output(&args(&["volume", "inspect", "--format", format, name]))
            .await?;
        match out.trim() {
            "" => Err(lost("the folder")),
            path => Ok(path.to_string()),
        }
    }

    /// The restore points of `agent`'s machine, newest first.
    pub(crate) async fn points(&self, agent: &str) -> Result<Vec<RestorePoint>, ChatError> {
        Ok(self.disk(agent).await?.list())
    }

    /// Fills the new volume `volume` from the home at `home`: shared blocks first, and a full
    /// copy when the filesystem refuses and `free` allows. `Err(needed)` when it does not.
    async fn fill(
        &self,
        home: &str,
        volume: &str,
        (size, free): (u64, u64),
    ) -> Result<Result<CopyKind, u64>, ChatError> {
        let to = self.mountpoint(volume).await?;
        let shared = copy_args(home, &to, CopyKind::Shared);
        if self.runner.output(&shared).await.is_ok() {
            return Ok(Ok(CopyKind::Shared));
        }
        let needed = rules::space_needed(size, CopyKind::Full);
        if free < needed {
            return Ok(Err(needed));
        }
        let full = copy_args(home, &to, CopyKind::Full);
        self.runner.output(&full).await?;
        Ok(Ok(CopyKind::Full))
    }

    /// Makes a point of the home as it is now. A running machine is frozen for the copy and
    /// resumes whatever the copy did; a point that could not be filled is removed. The caller
    /// holds the one-change-at-a-time lock.
    async fn make_point(
        &self,
        agent: &str,
        name: &str,
        trigger: PointTrigger,
    ) -> Result<Result<(RestorePoint, CopyKind), (u64, u64)>, ChatError> {
        let disk = self.disk(agent).await?;
        let Some(home) = &disk.home else {
            return Err(ChatError::Invalid(
                "This machine has no home folder yet. Start it once, then try again.".into(),
            ));
        };
        let (size, free) = self.measure(&home.mountpoint).await?;
        if free < rules::RESERVE {
            return Ok(Err((free, rules::RESERVE)));
        }
        let number = disk.next_number();
        let volume = self.owner(agent).point(number);
        self.runner
            .output(&point_args(self.owner(agent), number, trigger, name, size))
            .await?;
        let running = self
            .mine(agent)
            .await?
            .filter(|m| m.state == MachineState::Running);
        if let Some(machine) = &running {
            // A machine already frozen (the app died during a copy) stays frozen: fine here.
            self.runner.succeeds(&args(&["pause", &machine.id])).await;
        }
        let filled = self.fill(&home.mountpoint, &volume, (size, free)).await;
        if let Some(machine) = &running {
            self.runner.succeeds(&args(&["unpause", &machine.id])).await;
        }
        let kind = match filled {
            Ok(Ok(kind)) => kind,
            failed => {
                self.runner
                    .succeeds(&args(&["volume", "rm", "--force", &volume]))
                    .await;
                return failed.map(|needed| Err((free, needed.err().unwrap_or(rules::RESERVE))));
            }
        };
        let point = RestorePoint {
            number,
            name: rules::clean_name(name),
            trigger,
            created_at: chrono::Utc::now().to_rfc3339(),
            bytes: size,
        };
        Ok(Ok((point, kind)))
    }

    /// Makes a restore point of `agent`'s machine. By hand, an agent that holds the machine is
    /// paused for the copy, so it does not start an action against a frozen machine.
    pub(crate) async fn create_point(
        &self,
        agent: &str,
        name: &str,
        trigger: PointTrigger,
    ) -> Result<PointOutcome, ChatError> {
        self.reachable()?;
        let _one = self.machines.changing.lock().await;
        let controls = &self.machines.controls;
        let paused = (trigger == PointTrigger::Manual)
            .then(|| controls.pause_for_a_moment(agent))
            .flatten();
        let made = self.make_point(agent, name, trigger).await;
        if let Some(asked) = paused {
            controls.resume_after(agent, asked);
        }
        Ok(match made? {
            Ok((point, _)) => PointOutcome::Done { point },
            Err((free, needed)) => PointOutcome::LowSpace { free, needed },
        })
    }

    /// Goes back to `agent`'s point `number`: stops the machine, saves the home as it is, and
    /// replaces it with the point's copy. The container is removed too, so the next start makes
    /// a fresh one around the restored home. The agent's next action looks again, and an agent
    /// that was acting, or did not hold the machine, is left paused, as it is after a failure.
    pub(crate) async fn restore(&self, agent: &str, number: u32) -> Result<WentBack, ChatError> {
        self.reachable()?;
        let _one = self.machines.changing.lock().await;
        let disk = self.disk(agent).await?;
        let Some((point, from)) = disk.point(number).cloned() else {
            return Err(ChatError::Invalid(
                "This restore point no longer exists.".into(),
            ));
        };
        let Some(home) = disk.home.as_ref() else {
            return Err(ChatError::Invalid(
                "This machine has no home folder to go back from. Start it once, then try again."
                    .into(),
            ));
        };
        // Asked before anything stops: a full disk refuses with the machine untouched.
        let (_, free) = self.measure(&home.mountpoint).await?;
        if free < rules::RESERVE {
            return Ok(WentBack::LowSpace {
                free,
                needed: rules::RESERVE,
                was_running: false,
            });
        }
        let home = home.name.clone();
        let machines = self.list().await?;
        let mine = machines.iter().filter(|m| m.agent == agent);
        let was_running = mine.clone().any(|m| m.state == MachineState::Running);
        let controls = &self.machines.controls;
        let stays = controls.acting(agent) || controls.control(agent) != Control::Agent;
        let ending = self.let_nobody_act(agent);
        if was_running {
            // Podman refuses to stop a frozen container.
            for machine in mine.clone() {
                self.runner.succeeds(&args(&["unpause", &machine.id])).await;
            }
        }
        if let Err(e) = self.stop_held(agent).await {
            return Err(ChatError::Invalid(e.to_string()));
        }
        // Refused with the disk as it was: the machine goes back to who held it.
        let low = |ending: Ending, (free, needed)| {
            ending.done();
            if stays {
                controls.apply(agent, Change::Pause);
            }
            WentBack::LowSpace {
                free,
                needed,
                was_running,
            }
        };
        let (undo, kind) = match self
            .make_point(agent, "", PointTrigger::BeforeRestore)
            .await?
        {
            Ok(made) => made,
            Err(space) => return Ok(low(ending, space)),
        };
        let saved = format!(
            "The state from before is saved as restore point {}.",
            undo.number
        );
        if kind == CopyKind::Full {
            let (_, free) = self.measure(&from.mountpoint).await?;
            let needed = rules::space_needed(point.bytes, kind);
            if free < needed {
                return Ok(low(ending, (free, needed)));
            }
        }
        let swap = async {
            for machine in mine {
                self.runner
                    .output(&args(&["rm", "--force", "--time", "5", &machine.id]))
                    .await?;
            }
            self.runner.output(&args(&["volume", "rm", &home])).await?;
            self.make_home(agent).await?;
            let to = self.mountpoint(&home).await?;
            self.runner
                .output(&copy_args(&from.mountpoint, &to, kind))
                .await
        };
        swap.await
            .map_err(|e| ChatError::Invalid(format!("Going back did not finish: {e}\n{saved}")))?;
        ending.done();
        controls.disk_restored(agent, stays);
        Ok(WentBack::Done {
            point,
            undo,
            was_running,
        })
    }

    /// Deletes `agent`'s point `number`; the point it was.
    pub(crate) async fn delete_point(
        &self,
        agent: &str,
        number: u32,
    ) -> Result<RestorePoint, ChatError> {
        self.reachable()?;
        let _one = self.machines.changing.lock().await;
        let disk = self.disk(agent).await?;
        let Some((point, volume)) = disk.point(number) else {
            return Err(ChatError::Invalid(
                "This restore point no longer exists.".into(),
            ));
        };
        self.runner
            .output(&args(&["volume", "rm", &volume.name]))
            .await?;
        Ok(point.clone())
    }

    /// Removes the automatic points beyond the newest `keep`, never `protect`; the ones removed.
    pub(crate) async fn prune(
        &self,
        agent: &str,
        keep: u8,
        protect: Option<u32>,
    ) -> Result<Vec<RestorePoint>, ChatError> {
        self.reachable()?;
        let _one = self.machines.changing.lock().await;
        let disk = self.disk(agent).await?;
        let mut removed = Vec::new();
        for number in rules::to_prune(&disk.list(), keep, protect) {
            let Some((point, volume)) = disk.point(number) else {
                continue;
            };
            self.runner
                .output(&args(&["volume", "rm", &volume.name]))
                .await?;
            removed.push(point.clone());
        }
        Ok(removed)
    }

    fn reachable(&self) -> Result<(), ChatError> {
        if self.runner.reachable() {
            Ok(())
        } else {
            Err(ChatError::Invalid("Podman cannot be reached.".into()))
        }
    }
}

#[cfg(test)]
mod tests;
