//! Showing a trial in the chat while it runs (change `watch-the-trial`): what is done now, where
//! it lands and how the step before went, with pictures of the app.
//!
//! The trial never waits for who watches. A picture is made only while a window shows the step,
//! and left out while the one before is still being made or has not been drawn.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use base64::Engine as _;
use serde::Serialize;
use tokio::time::Instant;

use super::Call;

/// The event a window that shows a trial hears, with a [`TrialShown`].
pub(in crate::chat) const EVENT: &str = "chat://trial";
/// A view that said nothing for this long is gone: it says that it is there every two seconds.
const GONE: Duration = Duration::from_secs(5);

/// What the chat shows of a trial that runs.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub(crate) struct TrialShown {
    conversation_id: String,
    /// Empty for the opening before the turn ends, which is no call of the model.
    call_id: String,
    /// Grows with every change, across trials too.
    at: u32,
    /// Steps of the trial.
    of: usize,
    /// The step made now, from 0; none as the app opens and after the last one.
    step: Option<usize>,
    /// Where the step lands, as shares of the picture's width and height.
    lands: Option<[f64; 2]>,
    /// Where a movement of the mouse ends, the same way.
    to: Option<[f64; 2]>,
    /// The step lands on something outside the visible part of the app.
    away: bool,
    /// The step before, and how it went, in the words of the trial's report.
    before: Option<(usize, String)>,
    /// A JPEG picture in base64; none when only the rest changed.
    picture: Option<String>,
    /// The `at` of the newest picture, which a view gives back once it drew it.
    pictured: u32,
}

impl TrialShown {
    /// The same without its picture.
    fn words(&self) -> Self {
        Self {
            picture: None,
            ..self.clone()
        }
    }
}

struct Running {
    /// Tells this trial from another one of the same call.
    id: u32,
    shown: TrialShown,
    making: bool,
    /// The last picture was sent, and no view said yet that it has it.
    unseen: bool,
}

#[derive(Default)]
struct Kept {
    count: u32,
    running: HashMap<Call, Running>,
    /// When each view of a call last said that it is there.
    views: HashMap<(Call, String), Instant>,
}

impl Kept {
    fn next(&mut self) -> u32 {
        self.count = self.count.wrapping_add(1);
        self.count
    }

    fn watched(&mut self, call: &Call) -> bool {
        self.views.retain(|_, said| said.elapsed() < GONE);
        self.views.keys().any(|(of, _)| of == call)
    }
}

/// The trials that run, and the views that show them.
#[derive(Default)]
pub(in crate::chat) struct Trials(Mutex<Kept>);

impl Trials {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The view `view` shows `call`, and the newest picture it drew is `have`; none when it no
    /// longer shows it. Gives what there is now, with the picture only when the view lacks it.
    pub(in crate::chat) fn watch(
        &self,
        call: Call,
        view: String,
        have: Option<u32>,
    ) -> Option<TrialShown> {
        let mut kept = self.kept();
        let Some(have) = have else {
            kept.views.remove(&(call, view));
            return None;
        };
        kept.views.insert((call.clone(), view), Instant::now());
        let running = kept.running.get_mut(&call)?;
        if have < running.shown.pictured {
            return Some(running.shown.clone());
        }
        running.unseen = false;
        Some(running.shown.words())
    }
}

type Tell = Arc<dyn Fn(TrialShown) + Send + Sync>;

/// The way from one trial to the windows.
#[derive(Clone)]
struct Line {
    trials: Arc<Trials>,
    call: Call,
    id: u32,
    tell: Tell,
}

/// One trial as it is shown. It leaves nothing behind when it ends, however it ends.
pub(in crate::chat) struct Stage(Line);

impl Drop for Stage {
    fn drop(&mut self) {
        let line = &self.0;
        let mut kept = line.trials.kept();
        if line.mine(&mut kept).is_some() {
            kept.running.remove(&line.call);
        }
    }
}

impl Stage {
    pub(in crate::chat) fn open(trials: Arc<Trials>, call: Call, of: usize, tell: Tell) -> Self {
        let mut kept = trials.kept();
        let id = kept.next();
        let shown = TrialShown {
            conversation_id: call.0.clone(),
            call_id: call.1.clone(),
            at: id,
            of,
            ..TrialShown::default()
        };
        let running = Running {
            id,
            shown: shown.clone(),
            making: false,
            unseen: false,
        };
        kept.running.insert(call.clone(), running);
        let watched = kept.watched(&call);
        drop(kept);
        if watched {
            tell(shown);
        }
        Self(Line {
            trials,
            call,
            id,
            tell,
        })
    }

    /// Step `n` begins.
    pub(super) fn step(&self, n: usize) {
        self.0.change(|shown| {
            shown.step = Some(n);
            (shown.lands, shown.to, shown.away) = (None, None, false);
            true
        });
    }

    /// Step `n` is about to land at `at`, or outside the visible part when there is none.
    pub(super) fn lands(&self, n: usize, at: Option<[f64; 2]>, to: Option<[f64; 2]>) {
        self.0.change(|shown| {
            // A step that did not answer in time may say it late.
            let now = shown.step == Some(n);
            if now {
                (shown.lands, shown.to, shown.away) = (at, to, at.is_none());
            }
            now
        });
    }

    /// Step `n` is over.
    pub(super) fn went(&self, n: usize, how: String) {
        self.0.change(|shown| {
            shown.before = Some((n, how));
            shown.step = None;
            (shown.lands, shown.to, shown.away) = (None, None, false);
            true
        });
    }

    pub(super) fn watched(&self) -> bool {
        self.0.trials.kept().watched(&self.0.call)
    }

    /// Shows a picture, unless nobody watches or the one before is still on its way. `take` copies
    /// what it needs here; what it gives makes the JPEG elsewhere.
    pub(super) fn picture<M>(&self, take: impl FnOnce() -> M)
    where
        M: FnOnce() -> Option<Vec<u8>> + Send + 'static,
    {
        let mut kept = self.0.trials.kept();
        if !kept.watched(&self.0.call) {
            return;
        }
        match self.0.mine(&mut kept) {
            Some(running) if !running.making && !running.unseen => running.making = true,
            _ => return,
        }
        drop(kept);
        let make = take();
        let line = self.0.clone();
        tauri::async_runtime::spawn_blocking(move || line.pictured(make()));
    }
}

impl Line {
    /// Changes what is shown, and tells the windows when one watches. `change` says whether it did.
    fn change(&self, change: impl FnOnce(&mut TrialShown) -> bool) {
        let mut kept = self.trials.kept();
        let at = kept.next();
        let watched = kept.watched(&self.call);
        let Some(running) = self.mine(&mut kept) else {
            return;
        };
        if !change(&mut running.shown) {
            return;
        }
        running.shown.at = at;
        let told = watched.then(|| running.shown.words());
        drop(kept);
        if let Some(told) = told {
            (self.tell)(told);
        }
    }

    fn mine<'a>(&self, kept: &'a mut Kept) -> Option<&'a mut Running> {
        let running = kept.running.get_mut(&self.call);
        running.filter(|running| running.id == self.id)
    }

    fn pictured(&self, jpeg: Option<Vec<u8>>) {
        let picture = jpeg.map(|jpeg| base64::engine::general_purpose::STANDARD.encode(jpeg));
        let mut kept = self.trials.kept();
        let at = kept.next();
        let Some(running) = self.mine(&mut kept) else {
            return;
        };
        running.making = false;
        if picture.is_none() {
            return;
        }
        running.unseen = true;
        running.shown.pictured = at;
        running.shown.at = at;
        running.shown.picture = picture;
        let shown = running.shown.clone();
        drop(kept);
        (self.tell)(shown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;

    fn call() -> Call {
        ("chat-1".into(), "call-1".into())
    }

    fn staged(trials: &Arc<Trials>) -> (Stage, mpsc::Receiver<TrialShown>) {
        let (tell, told) = mpsc::channel();
        let tell = Mutex::new(tell);
        let tell: Tell = Arc::new(move |shown| {
            let _ = tell.lock().unwrap().send(shown);
        });
        (Stage::open(trials.clone(), call(), 2, tell), told)
    }

    fn soon(told: &mpsc::Receiver<TrialShown>) -> TrialShown {
        told.recv_timeout(Duration::from_secs(5)).expect("told")
    }

    #[test]
    fn nothing_is_made_or_sent_when_nobody_watches() {
        let trials = Arc::new(Trials::default());
        let (stage, told) = staged(&trials);
        stage.step(0);
        stage.picture(|| -> fn() -> Option<Vec<u8>> { panic!("a picture for nobody") });
        // Another call's view is no reason either.
        trials.watch(("chat-1".into(), "call-2".into()), "v".into(), Some(0));
        stage.picture(|| -> fn() -> Option<Vec<u8>> { panic!("a picture for nobody") });
        assert!(!stage.watched() && told.try_recv().is_err());
    }

    #[test]
    fn a_view_that_opens_in_the_middle_gets_the_step_and_the_last_picture() {
        let trials = Arc::new(Trials::default());
        assert!(trials.watch(call(), "first".into(), Some(0)).is_none());
        let (stage, told) = staged(&trials);
        assert_eq!(soon(&told).of, 2);
        stage.step(1);
        stage.lands(1, Some([0.5, 0.25]), None);
        stage.lands(0, None, None);
        assert_eq!(
            (soon(&told).step, soon(&told).lands),
            (Some(1), Some([0.5, 0.25]))
        );
        stage.picture(|| || Some(vec![1, 2, 3]));
        assert_eq!(soon(&told).picture.as_deref(), Some("AQID"));
        let late = trials.watch(call(), "late".into(), Some(0)).unwrap();
        assert_eq!(
            (late.step, late.picture.as_deref()),
            (Some(1), Some("AQID"))
        );
        assert!(late.lands == Some([0.5, 0.25]) && !late.away);
        let again = trials.watch(call(), "late".into(), Some(late.pictured));
        assert!(again.unwrap().picture.is_none(), "it has that picture");
        stage.went(1, "done".into());
        let over = soon(&told);
        assert!(over.step.is_none() && over.lands.is_none());
        assert_eq!(over.before, Some((1, "done".into())));
        drop(stage);
        assert!(trials.watch(call(), "late".into(), Some(0)).is_none());
        assert!(trials.kept().running.is_empty());
    }

    #[test]
    fn a_picture_is_left_out_while_the_one_before_is_on_its_way() {
        let trials = Arc::new(Trials::default());
        let (stage, told) = staged(&trials);
        trials.watch(call(), "v".into(), Some(0));
        let taken = AtomicUsize::new(0);
        let (go, wait) = mpsc::channel::<()>();
        stage.picture(|| {
            taken.fetch_add(1, Ordering::SeqCst);
            move || wait.recv().ok().map(|()| vec![1])
        });
        let more = || {
            stage.picture(|| {
                taken.fetch_add(1, Ordering::SeqCst);
                || Some(vec![2])
            })
        };
        more();
        assert_eq!(
            taken.load(Ordering::SeqCst),
            1,
            "the first is still being made"
        );
        go.send(()).unwrap();
        let first = soon(&told);
        more();
        assert_eq!(
            taken.load(Ordering::SeqCst),
            1,
            "nobody has drawn the first"
        );
        trials.watch(call(), "v".into(), Some(first.pictured));
        more();
        assert_eq!(taken.load(Ordering::SeqCst), 2);
        assert!(soon(&told).pictured > first.pictured);
    }

    #[tokio::test(start_paused = true)]
    async fn a_view_that_vanished_or_left_stops_counting() {
        let trials = Arc::new(Trials::default());
        let (stage, _told) = staged(&trials);
        trials.watch(call(), "v".into(), Some(0));
        tokio::time::advance(Duration::from_secs(4)).await;
        assert!(stage.watched());
        tokio::time::advance(Duration::from_secs(2)).await;
        assert!(!stage.watched(), "it said nothing for six seconds");
        trials.watch(call(), "v".into(), Some(0));
        assert!(stage.watched());
        trials.watch(call(), "v".into(), None);
        assert!(!stage.watched(), "it said that it goes");
    }

    #[test]
    fn a_trial_that_ends_late_leaves_the_next_one_of_the_same_call() {
        let trials = Arc::new(Trials::default());
        let (first, _) = staged(&trials);
        let (second, _) = staged(&trials);
        second.step(1);
        first.step(0);
        drop(first);
        let shown = trials.watch(call(), "v".into(), Some(0)).unwrap();
        assert_eq!(shown.step, Some(1));
    }
}
