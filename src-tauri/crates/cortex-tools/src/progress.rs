//! How far a tool call got, and its clock. It begins once every gate let it through: who stops a
//! call can then say whether it may have done something, and the time in which the person was
//! asked is not taken for the call's own work.

use std::future::Future;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use tokio::time::Instant;

tokio::task_local! {
    static CALL: Progress;
}

/// How far one call got. It outlives the call, which Stop drops. Each part is set once and read
/// after, so a call and those above it share it with nothing to hold.
#[derive(Clone)]
pub struct Progress(Arc<Clock>);

struct Clock {
    began: OnceLock<Instant>,
    waits: OnceLock<Box<Waited>>,
    /// The call in which this one was made: what this one waits for, that one waits for too.
    above: Option<Progress>,
    place: OnceLock<&'static str>,
    error: OnceLock<&'static str>,
}

/// One of the waits of a call, and those that began after it.
struct Waited {
    wait: Arc<Wait>,
    next: OnceLock<Box<Waited>>,
}

struct Wait {
    from: Instant,
    until: OnceLock<Instant>,
}

/// What the clock of a call says at its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Took {
    /// Since it began, without its waits; `None` when it never did.
    pub ran: Option<Duration>,
    /// The time in which the person was asked at least one thing, also before it began.
    pub waited: Duration,
}

impl Default for Progress {
    fn default() -> Self {
        Self(Arc::new(Clock {
            began: OnceLock::new(),
            waits: OnceLock::new(),
            above: Self::current(),
            place: OnceLock::new(),
            error: OnceLock::new(),
        }))
    }
}

impl Progress {
    /// Runs `call` as the one this follows.
    pub async fn of<F: Future>(&self, call: F) -> F::Output {
        CALL.scope(self.clone(), call).await
    }

    /// The call of this task. Another task has none: hand it this one.
    pub fn current() -> Option<Self> {
        CALL.try_with(Clone::clone).ok()
    }

    pub fn begun(&self) -> bool {
        self.0.began.get().is_some()
    }

    /// Where it ran ([`runs_at`]).
    pub fn place(&self) -> Option<&'static str> {
        self.0.place.get().copied()
    }

    /// The kind of its error ([`fails`]).
    pub fn error(&self) -> Option<&'static str> {
        self.0.error.get().copied()
    }

    /// Cortex waited as long as it waits for this call and those made in it, and lets go of them.
    pub fn gives_up(&self) {
        let _ = self.0.error.set("timeout");
    }

    /// Whether it, or a call above it, was given up on ([`Self::gives_up`]).
    pub fn given_up(&self) -> bool {
        let above = || self.0.above.as_ref().is_some_and(Self::given_up);
        self.error() == Some("timeout") || above()
    }

    /// Its times until now. Waits at the same moment count once.
    pub fn took(&self) -> Took {
        let now = Instant::now();
        let mut waits = Vec::new();
        let mut next = self.0.waits.get();
        while let Some(at) = next {
            waits.push((at.wait.from, *at.wait.until.get().unwrap_or(&now)));
            next = at.next.get();
        }
        waits.sort();
        let waited_since = |start: Option<Instant>| {
            let (mut sum, mut counted) = (Duration::ZERO, start);
            for (from, until) in &waits {
                let from = counted.map_or(*from, |counted| counted.max(*from));
                sum += until.saturating_duration_since(from);
                counted = counted.max(Some(*until));
            }
            sum
        };
        let began = self.0.began.get();
        Took {
            ran: began.map(|began| (now - *began).saturating_sub(waited_since(Some(*began)))),
            waited: waited_since(None),
        }
    }

    fn add(&self, wait: &Arc<Wait>) {
        let mut end = &self.0.waits;
        let mut new = Box::new(Waited {
            wait: wait.clone(),
            next: OnceLock::new(),
        });
        while let Err(back) = end.set(new) {
            new = back;
            let Some(taken) = end.get() else { return };
            end = &taken.next;
        }
    }
}

/// The call of this task passed its last gate: from here on it may act.
pub fn begins() {
    let _ = CALL.try_with(|call| call.0.began.set(Instant::now()));
}

/// The call of this task runs in `place`.
pub fn runs_at(place: &'static str) {
    let _ = CALL.try_with(|call| call.0.place.set(place));
}

/// The call of this task ended in an error of this kind.
pub fn fails(kind: &'static str) {
    let _ = CALL.try_with(|call| call.0.error.set(kind));
}

/// Waits for the person's `answer`, which is not time of the call of this task, nor of those above.
/// Letting go of it ends the wait.
pub async fn waits<F: Future>(answer: F) -> F::Output {
    struct Open(Arc<Wait>);
    impl Drop for Open {
        fn drop(&mut self) {
            let _ = self.0.until.set(Instant::now());
        }
    }
    let open = Open(Arc::new(Wait {
        from: Instant::now(),
        until: OnceLock::new(),
    }));
    let mut call = Progress::current();
    while let Some(waiting) = call {
        waiting.add(&open.0);
        call = waiting.0.above.clone();
    }
    answer.await
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::time::sleep;

    const S: fn(u64) -> Duration = Duration::from_secs;

    fn took(call: &Progress) -> (Option<u64>, u64) {
        let took = call.took();
        (took.ran.map(|ran| ran.as_secs()), took.waited.as_secs())
    }

    #[tokio::test(start_paused = true)]
    async fn a_card_is_not_time_of_the_call() {
        let call = Progress::default();
        let work = async {
            waits(sleep(S(600))).await;
            sleep(S(1)).await; // Read again after the answer.
            begins();
            sleep(S(2)).await;
            waits(sleep(S(30))).await;
            sleep(S(3)).await;
        };
        call.of(work).await;
        assert_eq!(took(&call), (Some(5), 630));
    }

    #[tokio::test(start_paused = true)]
    async fn a_call_that_was_refused_ran_for_no_time() {
        let call = Progress::default();
        call.of(waits(sleep(S(60)))).await;
        assert_eq!(took(&call), (None, 60));
        assert!(!call.begun());
    }

    /// Two workers of a `delegate`, each with a card: from 2 to 12 and from 7 to 17.
    #[tokio::test(start_paused = true)]
    async fn cards_at_once_count_once_in_the_call_above() {
        let above = Progress::default();
        let below = |before: u64| async move {
            let call = Progress::default();
            let work = async {
                sleep(S(before)).await;
                waits(sleep(S(10))).await;
                begins();
                sleep(S(1)).await;
            };
            call.of(work).await;
            took(&call)
        };
        let work = async {
            begins();
            let both = tokio::join!(below(2), below(7));
            sleep(S(4)).await;
            both
        };
        assert_eq!(above.of(work).await, ((Some(1), 10), (Some(1), 10)));
        // 22 seconds in all, 15 of them with a card open.
        assert_eq!(took(&above), (Some(7), 15));
    }

    #[tokio::test(start_paused = true)]
    async fn a_card_inside_another_counts_once() {
        let call = Progress::default();
        let work = async {
            begins();
            let inner = async {
                sleep(S(2)).await;
                waits(sleep(S(3))).await;
                sleep(S(5)).await;
            };
            waits(inner).await;
        };
        call.of(work).await;
        assert_eq!(took(&call), (Some(0), 10));
    }

    #[tokio::test(start_paused = true)]
    async fn stop_ends_the_wait() {
        let call = Progress::default();
        let work = async {
            begins();
            sleep(S(1)).await;
            waits(std::future::pending::<()>()).await;
        };
        let stopped = tokio::time::timeout(S(5), call.of(work)).await;
        assert!(stopped.is_err());
        sleep(S(3)).await;
        assert_eq!(took(&call), (Some(4), 4), "the wait ended with the call");
    }

    /// Another task has the clock only when it is handed over.
    #[tokio::test(start_paused = true)]
    async fn a_call_on_another_task_is_handed_over() {
        let call = Progress::default();
        let work = async {
            begins();
            let handed = Progress::current().unwrap();
            let there = async move { waits(sleep(S(8))).await };
            let there = tokio::spawn(async move {
                assert!(Progress::current().is_none());
                handed.of(there).await
            });
            there.await.unwrap();
            sleep(S(1)).await;
        };
        call.of(work).await;
        assert_eq!(took(&call), (Some(1), 8));
    }
}
