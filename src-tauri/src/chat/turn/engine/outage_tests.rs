//! A service that goes away while a turn has work done, on a paused clock: the turn waits, and
//! what may end the wait does.

use std::sync::Mutex;
use std::time::Duration;

use chrono::{DateTime, TimeDelta};
use rig_core::test_utils::{MockCompletionModel, MockError, MockStreamEvent};
use serde_json::json;
use tokio::time::Instant;

use super::outage::{pause, Ended};
use super::turn_tests::{
    calls, host_with, refused, request, run, saved, says, silence, tool_ends, BACKUP,
};
use super::*;
use crate::chat::host::testing::TestHost;

type Calls = Vec<Vec<MockStreamEvent>>;

/// One finished step.
fn step() -> Vec<MockStreamEvent> {
    let plan = json!({ "steps": [{ "text": "Read", "status": "done" }] });
    calls(builtins::UPDATE_PLAN, plan)
}

/// A step, then `away` calls nothing answers, then `after`.
fn outage(away: usize, after: Calls) -> Calls {
    let silences = std::iter::repeat_with(silence).take(away);
    std::iter::once(step())
        .chain(silences)
        .chain(after)
        .collect()
}

fn ask() -> TurnRequest {
    request("Build it", ApprovalMode::Ask)
}

/// How many long waits the window was told of.
fn long_waits(host: &TestHost) -> usize {
    let long = |e: &&ChatEvent| matches!(e, ChatEvent::Retrying { since: Some(_), .. });
    host.events().iter().filter(long).count()
}

fn set_minutes(host: &TestHost, minutes: u32) {
    let mut settings = crate::chat::code::load_settings(host.dir.path());
    settings.turn_limits.outage_minutes = minutes;
    crate::chat::code::save_settings(host.dir.path(), settings).unwrap();
}

/// Runs `request` and, once a long wait has begun, `meanwhile`.
async fn during(
    host: &Arc<TestHost>,
    request: &TurnRequest,
    meanwhile: impl FnOnce(),
) -> (Result<bool, String>, Duration) {
    let waiting = async {
        while long_waits(host) == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let began = Instant::now();
        meanwhile();
        began
    };
    let (outcome, began) = tokio::join!(run(host, request), waiting);
    (outcome, began.elapsed())
}

#[tokio::test(start_paused = true)]
async fn work_done_waits_until_the_service_returns() {
    let (host, model) = host_with(outage(9, vec![says("Built.")]));
    let started = Instant::now();
    assert_eq!(run(&host, &ask()).await, Ok(false));
    // Two quick attempts, then ever longer waits, five minutes at most.
    let waits = [8, 16, 32, 64, 128, 256, 300];
    assert_eq!(long_waits(&host), waits.len());
    assert_eq!(
        started.elapsed().as_secs(),
        2 + 4 + waits.iter().sum::<u64>()
    );
    assert_eq!(model.requests().len(), 11);
    assert_eq!(tool_ends(&host).len(), 1, "no step ran twice");
    assert_eq!(host.streamed_text(), "Built.");
    let events = host.events();
    assert!(events
        .iter()
        .any(|e| matches!(e, ChatEvent::RetryEnded { .. })));
    // The wait sends the same call again and nothing else.
    let sent = |i: usize| serde_json::to_string(&model.requests()[i]).unwrap();
    assert_eq!(sent(1), sent(10));
}

#[tokio::test(start_paused = true)]
async fn the_wait_ends_at_its_limit_and_continue_waits_again() {
    let (host, model) = host_with(outage(40, vec![]));
    let started = Instant::now();
    let failed = run(&host, &ask()).await;
    assert!(failed.is_err(), "{failed:?}");
    assert_eq!(started.elapsed().as_secs(), 60 * 60);
    let first = model.requests().len();
    assert!(first < 25, "{first}");
    // Continue has the same work to lose.
    let resume = TurnRequest {
        text: String::new(),
        resume: true,
        ..ask()
    };
    set_minutes(&host, 5);
    let started = Instant::now();
    assert!(run(&host, &resume).await.is_err());
    assert_eq!(started.elapsed().as_secs(), 5 * 60);
    assert_eq!(tool_ends(&host).len(), 1);
}

#[tokio::test(start_paused = true)]
async fn what_does_not_wait() {
    let empty = || {
        let body = r#"{"error":{"code":"insufficient_quota"}}"#;
        let status = reqwest::StatusCode::TOO_MANY_REQUESTS;
        vec![MockStreamEvent::Error(MockError::ProviderResponse(
            rig_core::ProviderResponseError::new(status, body),
        ))]
    };
    let answers = |answer: &dyn Fn() -> Vec<MockStreamEvent>, first: Option<Calls>| {
        let rest = std::iter::repeat_with(answer).take(4);
        first.into_iter().flatten().chain(rest).collect::<Calls>()
    };
    for (why, turns, minutes) in [
        ("a first question", answers(&silence, None), 60),
        ("out of credit", answers(&empty, Some(vec![step()])), 60),
        (
            "a refused key",
            answers(&|| refused(401), Some(vec![step()])),
            60,
        ),
        (
            "a refused model",
            answers(&|| refused(403), Some(vec![step()])),
            60,
        ),
        ("the setting", answers(&silence, Some(vec![step()])), 0),
    ] {
        let (host, _) = host_with(turns);
        set_minutes(&host, minutes);
        let started = Instant::now();
        assert!(run(&host, &ask()).await.is_err(), "{why}");
        assert_eq!(long_waits(&host), 0, "{why}");
        assert!(started.elapsed() < Duration::from_secs(10), "{why}");
    }
}

#[tokio::test(start_paused = true)]
async fn the_backup_takes_over_before_a_long_wait() {
    for backup in [vec![says("From the backup.")], {
        let mut away: Calls = std::iter::repeat_with(silence).take(5).collect();
        away.push(says("From the backup."));
        away
    }] {
        let waits = backup.len() > 1;
        let (host, model) = host_with(outage(3, vec![]));
        let second = MockCompletionModel::from_stream_turns(backup);
        host.model(BACKUP, second.clone().erase());
        let file = providers::ProvidersFile {
            backup_model: Some(BACKUP.into()),
            ..Default::default()
        };
        providers::save(host.dir.path(), &file).unwrap();
        assert_eq!(run(&host, &ask()).await, Ok(false));
        assert_eq!(host.streamed_text(), "From the backup.");
        assert_eq!(model.requests().len(), 4);
        // Only when the backup is away too, and then for the backup.
        assert_eq!(long_waits(&host) > 0, waits);
    }
}

/// A backup that cannot be connected, its key gone for one, does not cost the work.
#[tokio::test(start_paused = true)]
async fn a_backup_that_does_not_connect_leaves_the_wait() {
    let (host, model) = host_with(outage(5, vec![says("Built.")]));
    let file = providers::ProvidersFile {
        backup_model: Some(BACKUP.into()),
        ..Default::default()
    };
    providers::save(host.dir.path(), &file).unwrap();
    assert_eq!(run(&host, &ask()).await, Ok(false));
    assert_eq!(long_waits(&host), 2);
    assert_eq!(model.requests().len(), 7);
}

#[tokio::test(start_paused = true)]
async fn try_now_asks_at_once_and_once() {
    let (host, model) = host_with(outage(3, vec![says("Built.")]));
    let waits = host.state.part::<Waits>();
    assert!(!waits.try_now("chat-1"), "nothing waits yet");
    let (outcome, took) = during(&host, &ask(), || {
        assert!(!waits.try_now("another"));
        assert!(waits.try_now("chat-1"));
    })
    .await;
    assert_eq!(outcome, Ok(false));
    assert!(took < Duration::from_secs(1), "{took:?}");
    assert_eq!(model.requests().len(), 5);
    assert!(!waits.try_now("chat-1"), "the wait is over");
}

#[tokio::test(start_paused = true)]
async fn stop_ends_the_long_wait_and_keeps_the_work() {
    let (host, model) = host_with(outage(3, vec![says("Too late.")]));
    let (outcome, took) = during(&host, &ask(), || assert!(host.state.cancel("chat-1"))).await;
    assert_eq!(outcome, Ok(true));
    assert!(took < Duration::from_secs(1), "{took:?}");
    assert_eq!(model.requests().len(), 4);
    assert_eq!(saved(&host).messages.len(), 3, "the question and the step");
}

/// A reply that begins with `first` and breaks off.
fn broken_after(first: Vec<MockStreamEvent>) -> Vec<MockStreamEvent> {
    [first, silence()].concat()
}

fn broken() -> Vec<MockStreamEvent> {
    broken_after(vec![MockStreamEvent::text("Olá 👋 ")])
}

/// Runs a whole turn and gives the error its card shows.
async fn failure(host: &Arc<TestHost>, request: TurnRequest) -> Option<String> {
    run_turn_on(host.clone(), request, watch::channel(false).1).await;
    host.events().into_iter().find_map(|e| match e {
        ChatEvent::Error { message, .. } => Some(message),
        _ => None,
    })
}

const BROKE_OFF: &str = "The connection broke off 3 times, so the reply was not started again.";

/// A service that answers and breaks off is not away, and charges for every start.
#[tokio::test(start_paused = true)]
async fn a_reply_that_always_breaks_off_is_started_again_twice() {
    let id = || "tool-call-1".to_string();
    let begins = [
        ("text", vec![MockStreamEvent::text("Olá")]),
        (
            "thinking",
            vec![MockStreamEvent::ReasoningDelta {
                id: "r1".into(),
                reasoning: "First".into(),
            }],
        ),
        (
            "thinking not shown",
            vec![MockStreamEvent::Reasoning {
                id: "r1".into(),
                text: String::new(),
            }],
        ),
        (
            "tool arguments",
            vec![
                MockStreamEvent::ToolCallNameDelta {
                    id: id(),
                    name: builtins::UPDATE_PLAN.into(),
                },
                MockStreamEvent::ToolCallArgumentsDelta {
                    id: id(),
                    arguments: "{\"steps\":".into(),
                },
            ],
        ),
    ];
    for (what, first) in begins {
        let breaks = || broken_after(first.clone());
        let turns = vec![step(), breaks(), breaks(), breaks(), says("Never asked.")];
        let (host, model) = host_with(turns);
        let started = Instant::now();
        let error = failure(&host, ask()).await.expect(what);
        assert!(error.ends_with(BROKE_OFF), "{what}: {error}");
        assert_eq!(model.requests().len(), 1 + 3, "{what}");
        assert_eq!(long_waits(&host), 0, "{what}");
        assert_eq!(started.elapsed().as_secs(), 2 + 4, "{what}");
        assert_eq!(tool_ends(&host).len(), 1, "{what}");
    }
}

/// Where nobody watches, twelve attempts are for calls nobody answers.
#[tokio::test(start_paused = true)]
async fn a_run_nobody_watches_starts_a_broken_reply_again_twice_too() {
    let headless = || TurnRequest {
        unwatched: Some(Unwatched::Container),
        ..ask()
    };
    let (host, model) = host_with((0..5).map(|_| broken()).collect());
    let error = failure(&host, headless()).await.unwrap();
    assert!(error.ends_with(BROKE_OFF), "{error}");
    assert_eq!(model.requests().len(), 3);
    let (host, model) = host_with((0..14).map(|_| silence()).collect());
    let error = failure(&host, headless()).await.unwrap();
    assert!(!error.contains("broke off"), "{error}");
    assert_eq!(model.requests().len(), 12);
}

#[tokio::test(start_paused = true)]
async fn a_reply_that_breaks_off_and_then_silence_waits() {
    let turns = |before: usize, after: usize| {
        let silences = |n| std::iter::repeat_with(silence).take(n);
        let mut turns = vec![step()];
        turns.extend(silences(before));
        turns.push(broken());
        turns.extend(silences(after));
        turns.push(says("Built."));
        turns
    };
    let (host, model) = host_with(turns(0, 5));
    let started = Instant::now();
    assert_eq!(run(&host, &ask()).await, Ok(false));
    // After the break, two quick attempts and the long wait, as for any outage.
    assert_eq!(started.elapsed().as_secs(), 2 + (2 + 4) + (8 + 16 + 32));
    assert_eq!(long_waits(&host), 3);
    assert_eq!(model.requests().len(), 8);
    // An answer that breaks off ends the outage before it: the intervals start small again.
    let (host, _) = host_with(turns(5, 3));
    let started = Instant::now();
    assert_eq!(run(&host, &ask()).await, Ok(false));
    let first = 2 + 4 + 8 + 16 + 32;
    assert_eq!(started.elapsed().as_secs(), first + 2 + 2 + 4 + 8);
}

/// The count is the step's, whatever the model, and its last start is the backup's.
#[tokio::test(start_paused = true)]
async fn the_last_start_of_a_broken_reply_goes_to_the_backup() {
    for (answer, answers) in [(says("From the backup."), true), (broken(), false)] {
        let (host, model) = host_with(vec![step(), broken(), broken(), says("Never asked.")]);
        let second = MockCompletionModel::from_stream_turns(vec![answer, says("Never asked.")]);
        host.model(BACKUP, second.clone().erase());
        let file = providers::ProvidersFile {
            backup_model: Some(BACKUP.into()),
            ..Default::default()
        };
        providers::save(host.dir.path(), &file).unwrap();
        let error = failure(&host, ask()).await;
        assert_eq!(error.is_none(), answers, "{error:?}");
        assert!(error.is_none_or(|e| e.ends_with(BROKE_OFF)));
        assert_eq!((model.requests().len(), second.requests().len()), (3, 1));
    }
}

/// An outage often begins in the middle of a reply.
#[tokio::test(start_paused = true)]
async fn the_words_of_a_reply_that_breaks_off_are_taken_back() {
    let turns = |first: Calls| [first, vec![broken(), says("Built.")]].concat();
    let withdrawn = |host: &TestHost| {
        let events = host.events();
        let found = events.iter().find_map(|e| match e {
            ChatEvent::Withdrawn {
                text, reasoning, ..
            } => Some((*text, *reasoning)),
            _ => None,
        });
        found
    };
    let (host, _) = host_with(turns(vec![step()]));
    assert_eq!(run(&host, &ask()).await, Ok(false));
    // As the window counts: the wave is two units.
    assert_eq!(withdrawn(&host), Some((7, 0)));
    // The window draws between two events: the words never go without the notice.
    let place = |of: fn(&ChatEvent) -> bool| host.events().iter().position(of).unwrap();
    let notice = place(|e| matches!(e, ChatEvent::Retrying { .. }));
    assert!(notice < place(|e| matches!(e, ChatEvent::Withdrawn { .. })));
    let said = serde_json::to_string(&saved(&host).messages).unwrap();
    assert!(said.contains("Built.") && !said.contains("Olá"), "{said}");
    // With nothing done yet, the person has the words and the turn ends, as before.
    let (host, _) = host_with(turns(vec![]));
    assert!(run(&host, &ask()).await.is_err());
    assert_eq!(withdrawn(&host), None);
}

/// The person has read them: they stay in the chat, a temporary one's too, and Continue goes on
/// from them with the same work to lose.
#[tokio::test(start_paused = true)]
async fn what_a_failed_reply_had_said_stays_in_the_chat() {
    let broken_off = || vec![broken(), broken(), broken()];
    let turns = || {
        [
            vec![step()],
            broken_off(),
            vec![silence(); 4],
            vec![says("Built.")],
        ]
        .concat()
    };
    for temporary in [false, true] {
        let (host, model) = host_with(turns());
        let request = TurnRequest { temporary, ..ask() };
        failure(&host, request.clone()).await.expect("a failure");
        let chat = saved(&host);
        assert_eq!(
            context::message_text(chat.messages.last().unwrap()).trim(),
            "Olá 👋"
        );
        assert!(matches!(
            chat.unanswered(),
            Some(store::Unanswered::Failed { .. })
        ));
        assert_eq!(crate::chat::partials::get(host.dir.path(), "chat-1"), None);
        let resume = TurnRequest {
            text: String::new(),
            resume: true,
            ..request
        };
        let asked = model.requests().len();
        assert_eq!(run(&host, &resume).await, Ok(false));
        let sent = serde_json::to_string(&model.requests()[asked]).unwrap();
        assert!(
            sent.contains("Olá") && sent.contains(store::NUDGE),
            "{sent}"
        );
        assert_eq!(long_waits(&host), 2, "the step is still work done");
        // The window is told where what each turn adds begins.
        let begins: Vec<usize> = host
            .events()
            .iter()
            .filter_map(|e| match e {
                ChatEvent::Submitted { from, .. } => Some(*from),
                _ => None,
            })
            .collect();
        assert_eq!(begins, [1, 5]);
    }
}

/// Were Cortex to close during the wait, the chat would show words that were taken back.
#[tokio::test(start_paused = true)]
async fn words_taken_back_leave_the_disk_before_the_wait() {
    let (host, _) = host_with(Vec::new());
    let kept = || crate::chat::partials::get(host.dir.path(), "chat-1");
    crate::chat::partials::save(host.dir.path(), "chat-1", "The list").unwrap();
    let dyn_host: Arc<dyn Host> = host.clone();
    let mut notice = RetryNotice::new(&dyn_host, "chat-1", "mock/main");
    notice.shown.text = 8;
    notice.broke_off();
    let error = rig_core::ProviderError::Truncated;
    let (_stop, mut cancel) = watch::channel(false);
    let started = Instant::now();
    let waited = notice.wait(&error, 1, 3, &mut cancel);
    let during = async {
        tokio::time::sleep(Duration::from_millis(1)).await;
        assert_eq!(kept(), None);
    };
    tokio::join!(waited, during);
    assert_eq!(started.elapsed().as_secs(), 2);
}

/// The model there is starts the reply again: what it had said must not be there twice.
#[tokio::test(start_paused = true)]
async fn a_backup_that_does_not_connect_takes_the_words_back_too() {
    let (host, model) = host_with(vec![step(), broken(), broken(), says("Built.")]);
    let file = providers::ProvidersFile {
        backup_model: Some(BACKUP.into()),
        ..Default::default()
    };
    providers::save(host.dir.path(), &file).unwrap();
    assert_eq!(run(&host, &ask()).await, Ok(false));
    assert_eq!(model.requests().len(), 4);
    let events = host.events();
    let taken = |e: &&ChatEvent| matches!(e, ChatEvent::Withdrawn { .. });
    assert_eq!(events.iter().filter(taken).count(), 2);
}

/// What Cortex closed on is part of the chat, whether the person goes on or writes something else.
#[tokio::test]
async fn what_cortex_closed_on_stays_in_the_chat() {
    let closed = |host: &TestHost| {
        let mut chat = Conversation::new("chat-1".into(), None, None);
        chat.messages.push(Message::user("Build it"));
        store::save_conversation(host.dir.path(), &chat).unwrap();
        crate::chat::partials::save(host.dir.path(), "chat-1", "The list").unwrap();
    };
    let again = |text: &str, resume, edit_index| TurnRequest {
        text: text.into(),
        resume,
        edit_index,
        ..ask()
    };
    for (request, stays) in [
        (again("", true, None), true),
        (again("And the gate", false, None), true),
        (again("", false, None), false),
        (again("Build that", false, Some(0)), false),
    ] {
        let (host, _) = host_with(vec![says("Built.")]);
        closed(&host);
        run(&host, &request).await.unwrap();
        let said = context::message_text(&saved(&host).messages[1]) == "The list";
        assert_eq!(said, stays, "{:?}", request.text);
    }
}

/// A sub-agent's first call is already part of its parent's work, and the chat's button is the
/// only one there is.
#[tokio::test(start_paused = true)]
async fn a_worker_waits_and_try_now_reaches_it() {
    let delegate = json!({ "tasks": [{ "title": "Dates", "instructions": "Look it up." }] });
    let report = "The release is planned for March, according to the project's roadmap page.";
    let mut turns = vec![calls(builtins::DELEGATE, delegate)];
    turns.extend(std::iter::repeat_with(silence).take(3));
    turns.extend([says(report), says("In March.")]);
    let (host, _) = host_with(turns);
    let row = |host: &TestHost| {
        let events = host.events();
        events.iter().any(
            |e| matches!(e, ChatEvent::Subagent { activity, .. } if activity.contains("No answer since")),
        )
    };
    let asked = async {
        while !row(&host) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let began = Instant::now();
        assert!(host.state.part::<Waits>().try_now("chat-1"));
        began
    };
    let ask = ask();
    let (outcome, began) = tokio::join!(run(&host, &ask), asked);
    assert_eq!(outcome, Ok(false));
    assert!(began.elapsed() < Duration::from_secs(1));
    assert_eq!(host.streamed_text(), "In March.");
}

/// `--time-limit` is a promise to whoever started the run: it ends before, with the error.
#[tokio::test(start_paused = true)]
async fn a_headless_run_ends_before_its_time_limit() {
    let (host, _) = host_with(outage(40, vec![]));
    let limited = TurnRequest {
        unwatched: Some(Unwatched::Container),
        time_limit: Some(Duration::from_secs(1200)),
        ..ask()
    };
    let started = Instant::now();
    assert!(run(&host, &limited).await.is_err());
    let took = started.elapsed().as_secs();
    assert!((1000..1200).contains(&took), "{took}");
}

/// The wall clock of a computer that sleeps `asleep` once `awake` has passed.
fn wall(awake: Duration, asleep: Duration) -> impl Fn() -> DateTime<Utc> {
    let (clock, wall) = (Instant::now(), Utc::now());
    move || {
        let passed = clock.elapsed();
        let slept = if passed >= awake {
            asleep
        } else {
            Duration::ZERO
        };
        wall + TimeDelta::from_std(passed + slept).unwrap()
    }
}

#[tokio::test(start_paused = true)]
async fn waking_from_sleep_asks_at_once() {
    let waits = Arc::new(Waits::default());
    let wait = Duration::from_secs(300);
    for (asleep, ended, took) in [
        // Eight hours with the lid closed, a minute into the wait.
        (8 * 3600, Ended::Woke, 60..70),
        // Asleep for two of the five minutes: the moment the person was told still holds.
        (120, Ended::Woke, 180..190),
        (0, Ended::Due, 300..301),
    ] {
        let (_stop, mut cancel) = watch::channel(false);
        let now = wall(Duration::from_secs(60), Duration::from_secs(asleep));
        let started = Instant::now();
        assert_eq!(pause(&waits, "chat", wait, &mut cancel, now).await, ended);
        let passed = started.elapsed().as_secs();
        assert!(took.contains(&passed), "asleep {asleep} s: {passed} s");
    }
}

/// Three workers that wait together cost their parent the time once.
#[tokio::test(start_paused = true)]
async fn time_waited_together_counts_once() {
    let shared = Arc::new(crate::chat::turn::shared_budget::SharedBudget::unlimited());
    let ended = Mutex::new(Vec::new());
    let wait = |from: u64, to: u64| {
        let (shared, ended) = (&shared, &ended);
        async move {
            tokio::time::sleep(Duration::from_secs(from)).await;
            let _idle = shared.wait();
            tokio::time::sleep(Duration::from_secs(to - from)).await;
            ended.lock().unwrap().push(to);
        }
    };
    tokio::join!(wait(0, 100), wait(50, 150), wait(200, 210));
    assert_eq!(ended.into_inner().unwrap(), [100, 150, 210]);
    assert_eq!(shared.idled().as_secs(), 160);
}

/// A refusal that asks to be left alone, as a 429 with `Retry-After` arrives.
fn busy(retry_after: &str) -> Vec<MockStreamEvent> {
    let status = reqwest::StatusCode::TOO_MANY_REQUESTS;
    let mut error = rig_core::ProviderResponseError::new(status, "slow down");
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert("retry-after", retry_after.parse().unwrap());
    error.headers = Some(headers);
    vec![MockStreamEvent::Error(MockError::ProviderResponse(error))]
}

/// How far ahead of `from` each wait the window was told of ends, in whole seconds.
fn told_waits(host: &TestHost, from: DateTime<chrono::Utc>) -> Vec<i64> {
    let until = |e: &ChatEvent| match e {
        ChatEvent::Retrying { until, .. } => Some((until - from.timestamp_millis()) / 1000),
        _ => None,
    };
    host.events().iter().filter_map(until).collect()
}

#[tokio::test(start_paused = true)]
async fn a_wait_the_service_asks_for_is_waited_and_shown() {
    // Seconds, a date, and more than a quick attempt waits.
    for (asked, least, most) in [("40", 40, 40), ("date", 35, 55), ("86400", 60, 60)] {
        // A date is measured by the wall clock, which goes on while a busy machine gets the turn
        // ready: the margin is for that.
        let date = (chrono::Utc::now() + TimeDelta::seconds(55))
            .format("%a, %d %b %Y %H:%M:%S GMT")
            .to_string();
        let asked = if asked == "date" { &*date } else { asked };
        let (host, _) = host_with(vec![busy(asked), says("Here it is.")]);
        let (from, started) = (chrono::Utc::now(), Instant::now());
        assert_eq!(run(&host, &ask()).await, Ok(false));
        let waited = started.elapsed().as_secs() as i64;
        assert!((least..=most).contains(&waited), "{asked}: {waited}");
        let told = told_waits(&host, from);
        // The wall clock goes on while the turn gets ready, so the moment told may be a bit later.
        assert!((least..=most + 20).contains(&told[0]), "{asked}: {told:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn the_long_wait_asks_no_sooner_than_the_service_said() {
    let turns = std::iter::once(step())
        .chain([busy("200"), busy("200"), busy("200"), busy("86400")])
        .chain([says("Built.")])
        .collect();
    let (host, _) = host_with(turns);
    let started = Instant::now();
    assert_eq!(run(&host, &ask()).await, Ok(false));
    // Two quick attempts at their own ceiling, then the long wait: what was asked while it is
    // under the longest interval, and that interval when it is more.
    assert_eq!(started.elapsed().as_secs(), 60 + 60 + 200 + 300);
    assert_eq!(long_waits(&host), 2);
}
