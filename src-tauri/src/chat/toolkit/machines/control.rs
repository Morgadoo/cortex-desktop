//! Who holds each agent's machine while the app runs (roadmap R6.6, report 07 §6.5): the agent,
//! the person ("Take control") or nobody ("Pause"). The rules are `cortex_machines::policy`'s;
//! this keeps the state per agent, makes the agent's actions wait for it, runs the review pause
//! before irreversible actions, and tells the window (`chat://machine-control`).
//!
//! The state is the backend's alone: the bridge (`stream.rs`) reads it for every message the
//! viewer sends, so the person's keys and pointer reach the machine only while the window's
//! "Take control" set it, whatever the window sends. It lives in [`Machines`] (no static) and
//! is forgotten when the app quits; a stopped machine goes back to the agent.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cortex_machines::policy::{self, AfterWait, Change, Control};
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, watch};
use tokio::time::Instant;

use super::Machines;

/// The window's event.
pub const EVENT: &str = "chat://machine-control";

/// What the window hears about an agent's machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum ControlEvent {
    /// Who holds it now, and why (for the activity log; the window does not need it).
    State {
        agent: String,
        control: Control,
        #[serde(skip)]
        #[cfg_attr(feature = "typescript", ts(skip))]
        cause: &'static str,
    },
    /// The agent is about to click or move here (machine pixels).
    Mark { agent: String, x: i32, y: i32 },
    /// An irreversible action waits `seconds` before it runs, at this point if it has one.
    Countdown {
        agent: String,
        id: u32,
        seconds: u8,
        x: Option<i32>,
        y: Option<i32>,
    },
    /// The countdown is over: run, cancelled or stopped.
    CountdownEnd { agent: String, id: u32 },
}

/// How the activity log names a change of who holds the machine.
fn cause(change: Change) -> &'static str {
    match change {
        Change::Take => "take_control",
        Change::GiveBack => "give_back",
        Change::Pause => "pause",
        Change::Resume => "resume",
        Change::PersonInput => "pause_on_input",
        Change::EscTwice => "pause_on_esc",
        Change::StreamEnded => "pause_on_screen_closed",
        Change::Stopping => "machine_stopping",
        Change::MachineStopped => "machine_stopped",
    }
}

/// What the window asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum ControlRequest {
    Take,
    GiveBack,
    Pause,
    Resume,
    /// "Cancel" on the countdown.
    Cancel,
}

/// One agent's state.
#[derive(Debug, Clone, Default)]
pub(crate) struct Snapshot {
    pub(crate) control: Control,
    /// How many times the person took the machine: an action compares it before and after.
    taken: u64,
    /// `taken` when the agent's last action ended: the person took the machine since the agent
    /// last looked when it differs.
    seen: u64,
    countdown: Option<u32>,
    cancelled: bool,
    /// Actions of the agent waiting or counting down now, and when the last one ended.
    busy: usize,
    last_action: Option<Instant>,
    /// Stops and removals asked for and not over yet ([`Ending`]): until then nobody gets the
    /// machine, whatever is asked.
    ending: usize,
    /// One of them failed.
    failed: bool,
    /// How many were asked for so far.
    stops: u64,
    /// How many times somebody asked for a change of who holds the machine.
    asked: u64,
}

impl Snapshot {
    fn acting(&self) -> bool {
        policy::acting(self.last_action.map(|t| t.elapsed()), self.busy > 0)
    }
}

/// How a review pause ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Review {
    Go,
    /// "Cancel".
    Cancelled,
    /// The person paused the agent or took the machine meanwhile.
    Stopped,
}

type Agents = Mutex<HashMap<String, Arc<watch::Sender<Snapshot>>>>;

/// The machines' control states, in [`Machines`]. Cheap to clone: the bridge's task keeps one.
#[derive(Clone)]
pub(crate) struct Controls {
    agents: Arc<Agents>,
    events: broadcast::Sender<ControlEvent>,
    forwarding: Arc<AtomicBool>,
    countdowns: Arc<AtomicU32>,
}

impl Default for Controls {
    fn default() -> Self {
        Controls {
            agents: Arc::default(),
            // A slow window loses old events; the agent never waits for it.
            events: broadcast::channel(64).0,
            forwarding: Arc::default(),
            countdowns: Arc::default(),
        }
    }
}

/// Counts an action as busy while it lives, then as the agent's last action.
pub(crate) struct Busy(Arc<watch::Sender<Snapshot>>);

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.send_if_modified(|s| {
            s.busy = s.busy.saturating_sub(1);
            s.last_action = Some(Instant::now());
            s.seen = s.taken;
            false
        });
    }
}

/// A stop or removal of `agent`'s machine that was asked for and is not over. While one lives the
/// machine is nobody's. [`Ending::done`] gives it back to the agent, for its next start, once the
/// last one is over and none failed; dropped without it, the agent stays paused until the person
/// says otherwise.
#[must_use = "the machine is given back when this is dropped"]
pub(crate) struct Ending {
    controls: Controls,
    agent: String,
    done: bool,
}

impl Ending {
    /// Podman confirmed that the machine ended, and nothing of the request is left to do.
    pub(crate) fn done(mut self) {
        self.done = true;
    }
}

impl Drop for Ending {
    fn drop(&mut self) {
        let done = self.done;
        self.controls
            .moved(&self.agent, Change::MachineStopped, |s| {
                s.ending = s.ending.saturating_sub(1);
                s.failed |= !done;
                if s.ending > 0 {
                    return s.control;
                }
                // One of several that failed counts: a removal that failed is not made good by a
                // stop that did not.
                match std::mem::take(&mut s.failed) {
                    true => s.control,
                    false => policy::next(s.control, Change::MachineStopped, false),
                }
            });
    }
}

impl Controls {
    fn entry(&self, agent: &str) -> Arc<watch::Sender<Snapshot>> {
        let mut agents = self.agents.lock().unwrap_or_else(|e| e.into_inner());
        Arc::clone(
            agents
                .entry(agent.to_string())
                .or_insert_with(|| Arc::new(watch::channel(Snapshot::default()).0)),
        )
    }

    fn emit(&self, event: ControlEvent) {
        // No receiver means no window listens yet: nothing to tell.
        let _ = self.events.send(event);
    }

    /// Who holds `agent`'s machine.
    pub(crate) fn control(&self, agent: &str) -> Control {
        self.entry(agent).borrow().control
    }

    /// The state as it changes, for the bridge.
    pub(crate) fn subscribe(&self, agent: &str) -> watch::Receiver<Snapshot> {
        self.entry(agent).subscribe()
    }

    /// Applies `change` to `agent`'s machine; the state after it.
    pub(crate) fn apply(&self, agent: &str, change: Change) -> Control {
        self.change(agent, change, |_| true).0
    }

    /// Gives the machine to whom `next` says, in the same write as what else `next` changes; who
    /// holds it after.
    fn moved(
        &self,
        agent: &str,
        change: Change,
        next: impl FnOnce(&mut Snapshot) -> Control,
    ) -> Control {
        let tx = self.entry(agent);
        let (mut after, mut moved) = (Control::Agent, false);
        tx.send_if_modified(|s| {
            let ending = s.ending;
            after = next(s);
            moved = after != s.control;
            if moved && after == Control::Person {
                s.taken += 1;
            }
            s.control = after;
            moved || s.ending != ending
        });
        if moved {
            self.emit(ControlEvent::State {
                agent: agent.to_string(),
                control: after,
                cause: cause(change),
            });
        }
        after
    }

    /// [`apply`](Self::apply) where `only_if` holds, looked at together with the change: the state
    /// after it, and how often a change had been asked for by then.
    fn change(
        &self,
        agent: &str,
        change: Change,
        only_if: impl FnOnce(&Snapshot) -> bool,
    ) -> (Control, u64) {
        let mut count = 0;
        let after = self.moved(agent, change, |s| {
            let next = if !only_if(s) || s.ending > 0 {
                s.control
            } else {
                policy::next(s.control, change, s.acting())
            };
            s.asked += u64::from(matches!(
                change,
                Change::Take | Change::GiveBack | Change::Pause | Change::Resume
            ));
            count = s.asked;
            next
        });
        (after, count)
    }

    /// The person asked to stop or remove `agent`'s machine: nobody holds it until that is over.
    pub(crate) fn ending(&self, agent: &str) -> Ending {
        self.moved(agent, Change::Stopping, |s| {
            s.ending += 1;
            s.stops += 1;
            s.asked += 1;
            policy::next(s.control, Change::Stopping, false)
        });
        Ending {
            controls: self.clone(),
            agent: agent.to_string(),
            done: false,
        }
    }

    /// Pauses an agent that holds its machine, for the app's own work on it. What it returns is
    /// for [`resume_after`](Self::resume_after); `None` when the agent did not hold it.
    pub(crate) fn pause_for_a_moment(&self, agent: &str) -> Option<u64> {
        let mut held = false;
        let (after, asked) = self.change(agent, Change::Pause, |s| {
            held = s.control == Control::Agent;
            held
        });
        (held && after == Control::Paused).then_some(asked)
    }

    /// Lets the agent go on, unless something was asked about its machine meanwhile.
    pub(crate) fn resume_after(&self, agent: &str, asked: u64) {
        self.change(agent, Change::Resume, |s| s.asked == asked);
    }

    /// Calls `run` with whether `agent`'s machine is paused, and lets nobody change that until
    /// `run` ends. It must not ask for a change itself.
    pub(crate) fn while_known<T>(&self, agent: &str, run: impl FnOnce(bool) -> T) -> T {
        let entry = self.entry(agent);
        let now = entry.borrow();
        run(now.control == Control::Paused)
    }

    /// Who holds `agent`'s machine and how many times a stop or removal of it was asked for so far,
    /// as they were at one moment.
    pub(crate) fn standing(&self, agent: &str) -> (Control, u64) {
        let entry = self.entry(agent);
        let now = entry.borrow();
        (now.control, now.stops)
    }

    /// How many times a stop or removal of `agent`'s machine was asked for so far.
    pub(crate) fn stops(&self, agent: &str) -> u64 {
        self.entry(agent).borrow().stops
    }

    /// Waits for the first stop or removal of `agent`'s machine asked for after [`stops`](
    /// Self::stops) gave `before`; at once when there was one.
    pub(crate) async fn until_stop(&self, agent: &str, before: u64) {
        let mut rx = self.entry(agent).subscribe();
        let asked = rx.wait_for(|s| s.stops > before).await.is_ok();
        if !asked {
            std::future::pending::<()>().await;
        }
    }

    /// Whether `agent` is acting on its machine now.
    pub(crate) fn acting(&self, agent: &str) -> bool {
        self.entry(agent).borrow().acting()
    }

    /// The person went back to a restore point of `agent`'s machine (R6.13): what the agent saw
    /// is gone, so its next action looks again, as after the person held the machine; and an
    /// agent that was acting, or did not hold the machine (`stays`), waits until the person
    /// resumes it.
    pub(crate) fn disk_restored(&self, agent: &str, stays: bool) {
        let tx = self.entry(agent);
        let mut paused = false;
        tx.send_modify(|s| {
            s.taken += 1;
            if stays && s.control == Control::Agent {
                s.control = Control::Paused;
                paused = true;
            }
        });
        if paused {
            self.emit(ControlEvent::State {
                agent: agent.to_string(),
                control: Control::Paused,
                cause: "disk_restored",
            });
        }
    }

    /// The window's request for `agent`'s machine; who holds it after.
    pub(crate) fn request(&self, agent: &str, request: ControlRequest) -> Control {
        let change = match request {
            ControlRequest::Take => Change::Take,
            ControlRequest::GiveBack => Change::GiveBack,
            ControlRequest::Pause => Change::Pause,
            ControlRequest::Resume => Change::Resume,
            ControlRequest::Cancel => {
                self.entry(agent).send_if_modified(|s| {
                    let cancel = s.countdown.is_some() && !s.cancelled;
                    s.cancelled |= cancel;
                    cancel
                });
                return self.control(agent);
            }
        };
        self.apply(agent, change)
    }

    /// Esc twice: pauses every agent that is acting; the ones it paused.
    pub(crate) fn pause_acting(&self) -> Vec<String> {
        let agents: Vec<String> = self
            .agents
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .keys()
            .cloned()
            .collect();
        agents
            .into_iter()
            .filter(|agent| {
                let before = self.control(agent);
                before == Control::Agent && self.apply(agent, Change::EscTwice) == Control::Paused
            })
            .collect()
    }

    /// How many times the person took `agent`'s machine so far.
    pub(crate) fn taken(&self, agent: &str) -> u64 {
        self.entry(agent).borrow().taken
    }

    /// Waits until the agent may act, at most `limit`; how its action goes on, and the guard that
    /// counts it as acting meanwhile. The person held the machine if they took it since the
    /// agent's last action ended (while this one waited, or before, while its approval card was
    /// open): the agent's coordinates come from a screen it saw before.
    pub(crate) async fn wait_turn(&self, agent: &str, limit: Duration) -> (AfterWait, Busy) {
        let tx = self.entry(agent);
        tx.send_if_modified(|s| {
            s.busy += 1;
            false
        });
        let busy = Busy(Arc::clone(&tx));
        let mut rx = tx.subscribe();
        let since = {
            let s = rx.borrow_and_update();
            if s.last_action.is_some() {
                s.seen
            } else {
                s.taken - u64::from(s.control == Control::Person)
            }
        };
        let free = tokio::time::timeout(limit, rx.wait_for(|s| policy::agent_may_act(s.control)))
            .await
            .is_ok_and(|r| r.is_ok());
        let held = rx.borrow().taken != since;
        (policy::after_wait(held, free), busy)
    }

    /// Shows where the agent is about to click.
    pub(crate) fn mark(&self, agent: &str, (x, y): (i32, i32)) {
        self.emit(ControlEvent::Mark {
            agent: agent.to_string(),
            x,
            y,
        });
    }

    /// The review pause before an irreversible action: `length`, unless the person cancels it,
    /// pauses the agent or takes the machine first.
    pub(crate) async fn review(
        &self,
        agent: &str,
        at: Option<(i32, i32)>,
        length: Duration,
    ) -> Review {
        let tx = self.entry(agent);
        let id = self.countdowns.fetch_add(1, Ordering::Relaxed);
        tx.send_modify(|s| {
            s.countdown = Some(id);
            s.cancelled = false;
        });
        self.emit(ControlEvent::Countdown {
            agent: agent.to_string(),
            id,
            seconds: u8::try_from(length.as_secs()).unwrap_or(u8::MAX),
            x: at.map(|p| p.0),
            y: at.map(|p| p.1),
        });
        let mut rx = tx.subscribe();
        let stop = rx.wait_for(|s| s.cancelled || !policy::agent_may_act(s.control));
        let review = tokio::select! {
            () = tokio::time::sleep(length) => Review::Go,
            stopped = stop => match stopped.map(|s| s.cancelled) {
                Ok(true) => Review::Cancelled,
                Ok(false) => Review::Stopped,
                Err(_) => Review::Go,
            },
        };
        tx.send_modify(|s| {
            s.countdown = None;
            s.cancelled = false;
        });
        self.emit(ControlEvent::CountdownEnd {
            agent: agent.to_string(),
            id,
        });
        review
    }

    /// Sends the events to the window with `emit`, from the first call on (later calls do nothing).
    pub(crate) fn forward(&self, emit: impl Fn(&ControlEvent) + Send + 'static) {
        if self.forwarding.swap(true, Ordering::SeqCst) {
            return;
        }
        let mut rx = self.events.subscribe();
        tauri::async_runtime::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(event) => emit(&event),
                    Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        });
    }

    #[cfg(test)]
    pub(crate) fn events(&self) -> broadcast::Receiver<ControlEvent> {
        self.events.subscribe()
    }
}

/// Starts sending `machines`' control events to the window of `app`, if there is one, and each
/// change of who holds a machine to the activity log (R6.11) as a machine entry.
pub(crate) fn forward_to(machines: &Machines, app: Option<&tauri::AppHandle>) {
    use tauri::Emitter;
    if let Some(app) = app {
        let app = app.clone();
        machines.controls.forward(move |event| {
            let _ = app.emit(EVENT, event);
            if let ControlEvent::State {
                agent,
                control,
                cause,
            } = event
            {
                if let Ok(dir) = crate::settings::get_config_dir(&app) {
                    let input = serde_json::json!({ "action": cause, "control": control });
                    crate::chat::audit::machine(&dir, "", agent, &input, None);
                }
            }
        });
    }
}

/// The window's request for agent `agent`'s machine.
pub(crate) fn request(
    machines: &Machines,
    agent: &str,
    request: Option<ControlRequest>,
) -> Control {
    match request {
        Some(request) => machines.controls.request(agent, request),
        None => machines.controls.control(agent),
    }
}

/// Esc twice in the window: the agents it paused.
pub(crate) fn pause_acting(machines: &Machines) -> Vec<String> {
    machines.controls.pause_acting()
}

#[cfg(test)]
mod tests;
