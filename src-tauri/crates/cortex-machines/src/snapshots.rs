//! Restore points of an agent machine's disk (roadmap R6.13, decision C10), without Podman: what
//! a point is called and labelled, reading Podman's list of an agent's volumes, when the app
//! makes a point by itself, which points retention removes, and how much free space a copy
//! needs. The app runs the commands (`toolkit/machines/snapshots.rs`).
//!
//! The disk is the machine's home volume. A point is another volume with the labels of the
//! same [`Owner`], so whatever finds and removes a machine's volumes finds its points too, and a
//! volume without them is never one.

use serde::{Deserialize, Serialize};

use crate::egress::MachineNetwork;

/// The labels every container and volume of an agent's machine carries (R6.3): whose agent it is,
/// and which installation of the app made it. Not `cortex.install`, the image's own: a container
/// takes over the labels of its image, which another installation may have built.
pub const AGENT_LABEL: &str = "cortex.machine.agent";
pub const INSTALL_LABEL: &str = "cortex.machine.install";
/// A restore point's number, counting up per agent.
pub const NUMBER_LABEL: &str = "cortex.machine.snapshot";
const TRIGGER_LABEL: &str = "cortex.machine.snapshot.trigger";
const NAME_LABEL: &str = "cortex.machine.snapshot.name";
const SIZE_LABEL: &str = "cortex.machine.snapshot.size";

/// The longest name a person gives a point.
pub const NAME_LIMIT: usize = 60;

/// Free space that must be left where the volumes are kept, whatever the copy.
pub const RESERVE: u64 = 1 << 30;

/// Whose a machine is: one agent of one installation. Two installations can have an agent of the
/// same id, as the built-in ones are the same everywhere, and share one Podman.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owner<'a> {
    pub install: &'a str,
    pub agent: &'a str,
}

/// How much of the installation's id its names carry; the label has all of it.
const INSTALL_IN_NAMES: usize = 12;

impl Owner<'_> {
    /// The machine's container (report 07 §6.1).
    pub fn container(&self) -> String {
        let install: String = self.install.chars().take(INSTALL_IN_NAMES).collect();
        format!("cortex-agent-{install}-{}", self.agent)
    }

    /// The volume that holds the machine's home (R6.3).
    pub fn home(&self) -> String {
        format!("{}-home", self.container())
    }

    /// The volume of the restore point `number`.
    pub fn point(&self, number: u32) -> String {
        format!("{}-snap-{number}", self.container())
    }

    /// The labels, each `key=value`, that say so.
    pub fn labels(&self) -> [String; 2] {
        [
            format!("{INSTALL_LABEL}={}", self.install),
            format!("{AGENT_LABEL}={}", self.agent),
        ]
    }

    /// Whether `labels`, as Podman's JSON gives them, are this owner's.
    pub fn has(&self, labels: &serde_json::Value) -> bool {
        labels[INSTALL_LABEL].as_str() == Some(self.install)
            && labels[AGENT_LABEL].as_str() == Some(self.agent)
    }
}

/// What made a restore point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum PointTrigger {
    /// The person, with "Create restore point".
    Manual,
    /// The person gave the machine back after taking control.
    GiveBack,
    /// The agent's first action of a chat.
    BeforeRun,
    /// Going back to another point: the state from just before, so it can be undone.
    BeforeRestore,
}

impl PointTrigger {
    /// As the volume's label and the activity log write it.
    pub fn as_label(self) -> &'static str {
        match self {
            PointTrigger::Manual => "manual",
            PointTrigger::GiveBack => "give_back",
            PointTrigger::BeforeRun => "before_run",
            PointTrigger::BeforeRestore => "before_restore",
        }
    }

    fn from_label(label: &str) -> Option<Self> {
        [
            PointTrigger::Manual,
            PointTrigger::GiveBack,
            PointTrigger::BeforeRun,
            PointTrigger::BeforeRestore,
        ]
        .into_iter()
        .find(|t| t.as_label() == label)
    }

    /// Whether the app made it, so retention may remove it.
    pub fn automatic(self) -> bool {
        self != PointTrigger::Manual
    }
}

/// When the app makes restore points by itself (advanced setting, per machine).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum AutoPoints {
    /// Never. Going back still saves the current state first.
    Off,
    /// When the person gives the machine back, and before a chat's first action on a machine
    /// that has network.
    #[default]
    Risky,
    /// When the person gives the machine back, and before every chat's first action.
    EveryRun,
}

/// A machine's restore-point settings (`MachineConfig.restore`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct RestoreSettings {
    #[serde(default)]
    pub auto: AutoPoints,
    /// How many automatic points the machine keeps.
    #[serde(default = "keep_default")]
    pub keep: u8,
}

/// Automatic points kept by default, and the setting's range.
pub const KEEP_DEFAULT: u8 = 5;
pub const KEEP_RANGE: (u8, u8) = (1, 20);

fn keep_default() -> u8 {
    KEEP_DEFAULT
}

impl Default for RestoreSettings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl RestoreSettings {
    /// A new machine's settings.
    pub const DEFAULT: Self = RestoreSettings {
        auto: AutoPoints::Risky,
        keep: KEEP_DEFAULT,
    };

    /// The settings with `keep` inside its range.
    pub fn clamped(self) -> Self {
        RestoreSettings {
            keep: self.keep.clamp(KEEP_RANGE.0, KEEP_RANGE.1),
            ..self
        }
    }
}

/// A moment at which the app may make a point by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    /// The person gives the machine back.
    GiveBack,
    /// The agent's first action of a chat.
    FirstAction,
}

/// The point `moment` makes under the setting `auto` on a machine with this network mode, if
/// any. Without network the agent can only break what it made, so "risky" leaves it alone.
pub fn makes_point(
    auto: AutoPoints,
    moment: Moment,
    network: MachineNetwork,
) -> Option<PointTrigger> {
    match (auto, moment) {
        (AutoPoints::Off, _) => None,
        (_, Moment::GiveBack) => Some(PointTrigger::GiveBack),
        (AutoPoints::Risky, Moment::FirstAction) if network == MachineNetwork::None => None,
        (_, Moment::FirstAction) => Some(PointTrigger::BeforeRun),
    }
}

/// A restore point as the agent's page lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct RestorePoint {
    pub number: u32,
    /// The person's name for it; empty when they gave none or the app made it.
    pub name: String,
    pub trigger: PointTrigger,
    /// When it was made (RFC 3339, as Podman writes it).
    pub created_at: String,
    /// The home's size when it was made. On a filesystem that shares blocks the point takes
    /// less until the home changes.
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub bytes: u64,
}

/// A volume Podman has: its name and where its files are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volume {
    pub name: String,
    pub mountpoint: String,
}

/// An agent machine's disk as Podman lists it: the home, if it is there, and the points, newest
/// first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Disk {
    pub home: Option<Volume>,
    pub points: Vec<(RestorePoint, Volume)>,
}

impl Disk {
    /// The points alone, newest first.
    pub fn list(&self) -> Vec<RestorePoint> {
        self.points.iter().map(|(p, _)| p.clone()).collect()
    }

    pub fn point(&self, number: u32) -> Option<&(RestorePoint, Volume)> {
        self.points.iter().find(|(p, _)| p.number == number)
    }

    /// The number a new point gets: above every existing one, so a number is never reused while
    /// a newer point exists.
    pub fn next_number(&self) -> u32 {
        self.points.iter().map(|(p, _)| p.number).max().unwrap_or(0) + 1
    }
}

/// A name as it is stored: trimmed, without control characters, at most [`NAME_LIMIT`] long.
pub fn clean_name(raw: &str) -> String {
    let text: String = raw.chars().filter(|c| !c.is_control()).collect();
    text.trim()
        .chars()
        .take(NAME_LIMIT)
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// The labels of a new point, each `key=value`, for `podman volume create --label`.
pub fn labels(
    owner: Owner<'_>,
    number: u32,
    trigger: PointTrigger,
    name: &str,
    bytes: u64,
) -> Vec<String> {
    let mut all = owner.labels().to_vec();
    all.extend([
        format!("{NUMBER_LABEL}={number}"),
        format!("{TRIGGER_LABEL}={}", trigger.as_label()),
        format!("{NAME_LABEL}={}", clean_name(name)),
        format!("{SIZE_LABEL}={bytes}"),
    ]);
    all
}

fn rows(json: &str) -> Result<Vec<serde_json::Value>, String> {
    if json.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(json).map_err(|e| format!("Could not read Podman's volumes: {e}"))
}

/// The names of every volume of `owner` in Podman's list, whatever it holds.
pub fn volumes_of(json: &str, owner: Owner<'_>) -> Result<Vec<String>, String> {
    let rows = rows(json)?;
    let mine = rows.iter().filter(|row| owner.has(&row["Labels"]));
    Ok(mine
        .filter_map(|row| row["Name"].as_str().map(str::to_string))
        .collect())
}

/// Reads `podman volume ls --format json` into `owner`'s disk. Only volumes with the owner's
/// labels count; a point must also be named after its number, so a volume whose name and labels
/// disagree is left out.
pub fn read_disk(json: &str, owner: Owner<'_>) -> Result<Disk, String> {
    let mut disk = Disk::default();
    for row in &rows(json)? {
        let label = |key: &str| row["Labels"][key].as_str();
        let (Some(name), Some(mountpoint)) = (row["Name"].as_str(), row["Mountpoint"].as_str())
        else {
            continue;
        };
        if !owner.has(&row["Labels"]) || mountpoint.is_empty() {
            continue;
        }
        let volume = Volume {
            name: name.to_string(),
            mountpoint: mountpoint.to_string(),
        };
        match label(NUMBER_LABEL) {
            None if name == owner.home() => disk.home = Some(volume),
            None => {}
            Some(number) => {
                let Ok(number) = number.parse::<u32>() else {
                    continue;
                };
                if name != owner.point(number) {
                    continue;
                }
                let point = RestorePoint {
                    number,
                    name: label(NAME_LABEL).unwrap_or_default().to_string(),
                    trigger: label(TRIGGER_LABEL)
                        .and_then(PointTrigger::from_label)
                        .unwrap_or(PointTrigger::Manual),
                    created_at: row["CreatedAt"].as_str().unwrap_or_default().to_string(),
                    bytes: label(SIZE_LABEL).and_then(|s| s.parse().ok()).unwrap_or(0),
                };
                disk.points.push((point, volume));
            }
        }
    }
    disk.points
        .sort_by_key(|point| std::cmp::Reverse(point.0.number));
    Ok(disk)
}

/// The points retention removes: automatic ones beyond the newest `keep`, oldest first. A point
/// the person made is never removed, nor `protect` (the one just gone back to).
pub fn to_prune(points: &[RestorePoint], keep: u8, protect: Option<u32>) -> Vec<u32> {
    let mut automatic: Vec<u32> = points
        .iter()
        .filter(|p| p.trigger.automatic())
        .map(|p| p.number)
        .collect();
    automatic.sort_unstable_by(|a, b| b.cmp(a));
    let mut old: Vec<u32> = automatic
        .into_iter()
        .skip(usize::from(keep))
        .filter(|n| Some(*n) != protect)
        .collect();
    old.reverse();
    old
}

/// How a copy is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyKind {
    /// Blocks shared with the source (btrfs, XFS): almost no space.
    Shared,
    /// Every byte written again.
    Full,
}

/// The free space a copy of `size` bytes needs, [`RESERVE`] included.
pub fn space_needed(size: u64, kind: CopyKind) -> u64 {
    match kind {
        CopyKind::Shared => RESERVE,
        CopyKind::Full => size.saturating_add(RESERVE),
    }
}

/// The bytes `du -sb <path>` printed.
pub fn read_size(text: &str) -> Option<u64> {
    text.split_whitespace().next()?.parse().ok()
}

/// The free bytes `stat -f -c "%a %S" <path>` printed: free blocks times the block size.
pub fn read_free(text: &str) -> Option<u64> {
    let mut parts = text.split_whitespace();
    let blocks: u64 = parts.next()?.parse().ok()?;
    let size: u64 = parts.next()?.parse().ok()?;
    blocks.checked_mul(size)
}

#[cfg(test)]
mod tests;
