//! The restore points of an agent machine's disk (R6.13), seen from the agent: the toolkit's
//! [`Manager`] makes, restores and removes them; here the agent's settings decide when the app
//! makes one by itself and how many it keeps, the machine is started again after going back,
//! and every create, restore and delete goes to the activity log (R6.11).

use std::path::Path;

use cortex_machines::snapshots::RestoreSettings;
use cortex_machines::snapshots::{self as rules, Moment, PointTrigger, RestorePoint};
use serde_json::json;

use super::machine::{machine_of, set_machine, start};
use crate::chat::audit;
use crate::chat::error::ChatError;
use crate::chat::machines::image::ImageEvent;
use crate::chat::machines::lifecycle::Manager;
use crate::chat::machines::snapshots::{PointOutcome, RestoreOutcome, WentBack};
use crate::chat::machines::{MachineStart, MachineState};

const CREATE: &str = "restore_point_create";
const RESTORE: &str = "restore_point_restore";
const DELETE: &str = "restore_point_delete";

/// A point as the activity log keeps it.
fn entry(action: &str, point: &RestorePoint) -> serde_json::Value {
    json!({
        "action": action,
        "number": point.number,
        "name": point.name,
        "trigger": point.trigger.as_label(),
    })
}

fn failed(dir: &Path, id: &str, input: &serde_json::Value, e: &ChatError) {
    audit::machine(dir, "", id, input, Some(&e.to_string()));
}

/// The restore points of the agent's machine, newest first.
pub(crate) async fn list(
    dir: &Path,
    manager: &Manager<'_>,
    id: &str,
) -> Result<Vec<RestorePoint>, ChatError> {
    machine_of(dir, id)?;
    manager.points(id).await
}

/// Makes a point and records it; then removes the automatic points beyond the ones kept.
async fn make(
    dir: &Path,
    manager: &Manager<'_>,
    id: &str,
    name: &str,
    trigger: PointTrigger,
) -> Result<PointOutcome, ChatError> {
    let keep = machine_of(dir, id)?.restore.clamped().keep;
    let asked =
        json!({ "action": CREATE, "name": rules::clean_name(name), "trigger": trigger.as_label() });
    let outcome = manager
        .create_point(id, name, trigger)
        .await
        .inspect_err(|e| failed(dir, id, &asked, e))?;
    match &outcome {
        PointOutcome::Done { point } => audit::machine(dir, "", id, &entry(CREATE, point), None),
        PointOutcome::LowSpace { .. } => {
            audit::machine(dir, "", id, &asked, Some("Not enough free space."));
        }
    }
    if trigger.automatic() {
        prune(dir, manager, id, keep, None).await;
    }
    Ok(outcome)
}

/// Removes the automatic points beyond `keep` and records each. A failure is only logged: the
/// points stay for the next time.
async fn prune(dir: &Path, manager: &Manager<'_>, id: &str, keep: u8, protect: Option<u32>) {
    match manager.prune(id, keep, protect).await {
        Ok(removed) => {
            for point in &removed {
                let mut input = entry(DELETE, point);
                input["pruned"] = json!(true);
                audit::machine(dir, "", id, &input, None);
            }
        }
        Err(e) => log::warn!("could not remove old restore points of {id}: {e}"),
    }
}

/// "Create restore point", with the person's name for it if they gave one.
pub(crate) async fn create(
    dir: &Path,
    manager: &Manager<'_>,
    id: &str,
    name: Option<&str>,
) -> Result<PointOutcome, ChatError> {
    make(
        dir,
        manager,
        id,
        name.unwrap_or_default(),
        PointTrigger::Manual,
    )
    .await
}

/// The point the app makes by itself at `moment`, if the machine's setting asks for one; for an
/// agent's first action, once per `chat`. It never fails its caller: giving the machine back
/// and the agent's action go on, and the failure is in the activity log.
pub(crate) async fn automatic(
    dir: &Path,
    manager: &Manager<'_>,
    id: &str,
    moment: Moment,
    chat: &str,
) {
    let Ok(config) = machine_of(dir, id) else {
        return;
    };
    let Some(trigger) = rules::makes_point(config.restore.auto, moment, config.network) else {
        return;
    };
    if moment == Moment::FirstAction && !manager.machines.pointed.first(id, chat) {
        return;
    }
    if let Err(e) = make(dir, manager, id, "", trigger).await {
        log::warn!("no automatic restore point for {id}: {e}");
    }
}

/// "Go back to this point": restores the disk, starts the machine again if it ran, and records
/// the point made first and the restore. `on_event` hears the image build if the start needs it.
pub(crate) async fn restore(
    dir: &Path,
    manager: &Manager<'_>,
    id: &str,
    number: u32,
    on_event: &mut (dyn FnMut(ImageEvent) + Send),
) -> Result<RestoreOutcome, ChatError> {
    let keep = machine_of(dir, id)?.restore.clamped().keep;
    let asked = json!({ "action": RESTORE, "number": number });
    let went = manager
        .restore(id, number)
        .await
        .inspect_err(|e| failed(dir, id, &asked, e))?;
    let was_running = match &went {
        WentBack::Done { was_running, .. } | WentBack::LowSpace { was_running, .. } => *was_running,
    };
    let state = if was_running {
        match start(dir, manager, id, on_event).await? {
            MachineStart::Done { state } => state,
            // Another machine took its place meanwhile: it stays stopped, and the page says so.
            MachineStart::Refused { .. } => MachineState::Stopped,
        }
    } else {
        MachineState::Stopped
    };
    match went {
        WentBack::LowSpace { free, needed, .. } => {
            audit::machine(dir, "", id, &asked, Some("Not enough free space."));
            Ok(RestoreOutcome::LowSpace { free, needed })
        }
        WentBack::Done { point, undo, .. } => {
            audit::machine(dir, "", id, &entry(CREATE, &undo), None);
            let mut input = entry(RESTORE, &point);
            input["undo"] = json!(undo.number);
            audit::machine(dir, "", id, &input, None);
            prune(dir, manager, id, keep, Some(point.number)).await;
            Ok(RestoreOutcome::Done {
                state,
                undo: undo.number,
            })
        }
    }
}

/// Deletes a restore point, by the person.
pub(crate) async fn delete(
    dir: &Path,
    manager: &Manager<'_>,
    id: &str,
    number: u32,
) -> Result<(), ChatError> {
    machine_of(dir, id)?;
    let asked = json!({ "action": DELETE, "number": number });
    let point = manager
        .delete_point(id, number)
        .await
        .inspect_err(|e| failed(dir, id, &asked, e))?;
    audit::machine(dir, "", id, &entry(DELETE, &point), None);
    Ok(())
}

/// Sets when the app makes points by itself and how many it keeps, within the range.
pub(crate) fn set_settings(
    dir: &Path,
    id: &str,
    settings: RestoreSettings,
) -> Result<(), ChatError> {
    let mut config = machine_of(dir, id)?;
    config.restore = settings.clamped();
    set_machine(dir, id, Some(config))
}

#[cfg(test)]
mod tests;
