//! Tests of the control states while the app runs: waiting, the review pause, Esc twice, events.

use super::*;

const LIMIT: Duration = Duration::from_secs(60);

#[tokio::test(start_paused = true)]
async fn an_agent_that_holds_its_machine_goes_at_once() {
    let c = Controls::default();
    let (after, _busy) = c.wait_turn("a1", LIMIT).await;
    assert_eq!(after, AfterWait::Run);
}

#[tokio::test(start_paused = true)]
async fn the_agent_waits_while_the_person_holds_the_machine() {
    let c = Controls::default();
    c.request("a1", ControlRequest::Take);
    let waiting = tokio::spawn({
        let c = c.clone();
        async move { c.wait_turn("a1", LIMIT).await.0 }
    });
    tokio::time::sleep(Duration::from_secs(30)).await;
    assert!(!waiting.is_finished(), "it waits while the person holds it");
    c.request("a1", ControlRequest::GiveBack);
    assert_eq!(waiting.await.unwrap(), AfterWait::LookAgain);
}

#[tokio::test(start_paused = true)]
async fn a_resumed_pause_lets_the_action_run() {
    let c = Controls::default();
    c.request("a1", ControlRequest::Pause);
    let waiting = tokio::spawn({
        let c = c.clone();
        async move { c.wait_turn("a1", LIMIT).await.0 }
    });
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(!waiting.is_finished());
    c.request("a1", ControlRequest::Resume);
    assert_eq!(waiting.await.unwrap(), AfterWait::Run);
}

#[tokio::test(start_paused = true)]
async fn taken_during_a_pause_means_look_again() {
    let c = Controls::default();
    c.request("a1", ControlRequest::Pause);
    let waiting = tokio::spawn({
        let c = c.clone();
        async move { c.wait_turn("a1", LIMIT).await.0 }
    });
    tokio::task::yield_now().await;
    c.request("a1", ControlRequest::Take);
    c.request("a1", ControlRequest::GiveBack);
    assert_eq!(waiting.await.unwrap(), AfterWait::LookAgain);
}

#[tokio::test(start_paused = true)]
async fn nobody_giving_it_back_ends_the_wait() {
    let c = Controls::default();
    c.request("a1", ControlRequest::Take);
    let (after, _busy) = c.wait_turn("a1", LIMIT).await;
    assert_eq!(after, AfterWait::GaveUp);
}

#[tokio::test(start_paused = true)]
async fn the_review_pause_runs_out_or_is_cancelled() {
    let c = Controls::default();
    let mut events = c.events();
    let started = Instant::now();
    assert_eq!(
        c.review("a1", Some((10, 20)), Duration::from_secs(4)).await,
        Review::Go
    );
    assert!(started.elapsed() >= Duration::from_secs(4));
    match events.recv().await.unwrap() {
        ControlEvent::Countdown { seconds, x, y, .. } => {
            assert_eq!((seconds, x, y), (4, Some(10), Some(20)))
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        events.recv().await.unwrap(),
        ControlEvent::CountdownEnd { .. }
    ));

    let review = tokio::spawn({
        let c = c.clone();
        async move { c.review("a1", None, Duration::from_secs(4)).await }
    });
    tokio::task::yield_now().await;
    let started = Instant::now();
    c.request("a1", ControlRequest::Cancel);
    assert_eq!(review.await.unwrap(), Review::Cancelled);
    assert!(started.elapsed() < Duration::from_secs(4));
    // A cancel with no countdown changes nothing.
    assert_eq!(c.request("a1", ControlRequest::Cancel), Control::Agent);
}

#[tokio::test(start_paused = true)]
async fn pausing_or_taking_during_the_review_stops_it() {
    for request in [ControlRequest::Pause, ControlRequest::Take] {
        let c = Controls::default();
        let review = tokio::spawn({
            let c = c.clone();
            async move { c.review("a1", None, Duration::from_secs(5)).await }
        });
        tokio::task::yield_now().await;
        c.request("a1", request);
        assert_eq!(review.await.unwrap(), Review::Stopped, "{request:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn esc_twice_pauses_only_agents_that_act() {
    let c = Controls::default();
    // a1 acts (its action waits on a review); b2 acted long ago; c3 never did.
    let _review = tokio::spawn({
        let c = c.clone();
        async move {
            let (_, _busy) = c.wait_turn("a1", LIMIT).await;
            c.review("a1", None, Duration::from_secs(5)).await
        }
    });
    {
        let (_, _busy) = c.wait_turn("b2", LIMIT).await;
    }
    c.control("c3");
    tokio::time::sleep(Duration::from_secs(1)).await;
    // b2's last action is a second old: it still counts as acting.
    let mut paused = c.pause_acting();
    paused.sort();
    assert_eq!(paused, ["a1", "b2"]);
    assert_eq!(c.control("a1"), Control::Paused);
    assert_eq!(c.control("c3"), Control::Agent);

    let idle = Controls::default();
    {
        let (_, _busy) = idle.wait_turn("b2", LIMIT).await;
    }
    tokio::time::sleep(policy::ACTING + Duration::from_secs(1)).await;
    assert!(
        idle.pause_acting().is_empty(),
        "an idle agent is left alone"
    );
    assert_eq!(idle.control("b2"), Control::Agent);
}

#[tokio::test]
async fn changes_are_told_once() {
    let c = Controls::default();
    let mut events = c.events();
    c.request("a1", ControlRequest::Take);
    c.request("a1", ControlRequest::Take);
    c.request("a1", ControlRequest::Pause);
    c.request("a1", ControlRequest::GiveBack);
    let mut seen = Vec::new();
    while let Ok(event) = events.try_recv() {
        seen.push(event);
    }
    assert_eq!(
        seen,
        [
            ControlEvent::State {
                agent: "a1".into(),
                control: Control::Person,
                cause: "take_control"
            },
            ControlEvent::State {
                agent: "a1".into(),
                control: Control::Agent,
                cause: "give_back"
            },
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn taken_before_the_action_waited_still_means_look_again() {
    // Found in the real run: the person took the machine while the agent's approval card was
    // open, left the page (which paused the agent) and resumed it; the approved click must not
    // land on a screen the agent has not seen.
    let c = Controls::default();
    drop(c.wait_turn("a1", LIMIT).await);
    c.request("a1", ControlRequest::Take);
    c.apply("a1", Change::StreamEnded);
    assert_eq!(c.control("a1"), Control::Paused);
    let waiting = tokio::spawn({
        let c = c.clone();
        async move { c.wait_turn("a1", LIMIT).await.0 }
    });
    tokio::task::yield_now().await;
    c.request("a1", ControlRequest::Resume);
    assert_eq!(waiting.await.unwrap(), AfterWait::LookAgain);
    // The next action has looked again: it runs.
    assert_eq!(c.wait_turn("a1", LIMIT).await.0, AfterWait::Run);
}

/// Whatever is asked while a stop is not over, and however many there are.
#[test]
fn until_a_stop_is_over_the_machine_is_nobodys() {
    use ControlRequest::*;
    let c = Controls::default();
    for held in [GiveBack, Take, Pause] {
        c.request("a1", held);
        let (one, two) = (c.ending("a1"), c.ending("a1"));
        for asked in [Resume, Take, GiveBack, Resume] {
            assert_eq!(c.request("a1", asked), Control::Paused, "{asked:?}");
        }
        one.done();
        assert_eq!(c.control("a1"), Control::Paused, "the other is not over");
        two.done();
        assert_eq!(c.control("a1"), Control::Agent);
    }
    // One that failed leaves the agent paused, and only then can it go on.
    let failed = c.ending("a1");
    c.request("a1", Take);
    drop(failed);
    assert_eq!(c.control("a1"), Control::Paused);
    assert_eq!(c.request("a1", Resume), Control::Agent);
}

#[test]
fn a_moments_pause_is_lifted_only_when_nothing_was_asked_meanwhile() {
    let c = Controls::default();
    let asked = c.pause_for_a_moment("a1").unwrap();
    c.resume_after("a1", asked);
    assert_eq!(c.control("a1"), Control::Agent);
    // The person pauses the agent themselves: it stays so.
    let asked = c.pause_for_a_moment("a1").unwrap();
    c.request("a1", ControlRequest::Pause);
    c.resume_after("a1", asked);
    assert_eq!(c.control("a1"), Control::Paused);
    assert!(c.pause_for_a_moment("a1").is_none());
    c.request("a1", ControlRequest::Resume);
    // A stop that came and failed meanwhile.
    let asked = c.pause_for_a_moment("a1").unwrap();
    drop(c.ending("a1"));
    c.resume_after("a1", asked);
    assert_eq!(c.control("a1"), Control::Paused);
}

/// A removal that failed and a stop that did not, asked for at once: in whatever order they end,
/// the agent waits for the person.
#[test]
fn one_failure_counts_among_several_endings() {
    let c = Controls::default();
    for failure_last in [false, true] {
        let (removal, stop) = (c.ending("a1"), c.ending("a1"));
        if failure_last {
            stop.done();
            drop(removal);
        } else {
            drop(removal);
            stop.done();
        }
        assert_eq!(c.control("a1"), Control::Paused, "{failure_last}");
        assert_eq!(c.request("a1", ControlRequest::Resume), Control::Agent);
    }
    // What failed before says nothing of the next one.
    c.ending("a1").done();
    assert_eq!(c.control("a1"), Control::Agent);
}

#[tokio::test(start_paused = true)]
async fn a_stop_is_seen_also_when_it_is_over_again() {
    let c = Controls::default();
    let before = c.stops("a1");
    let early = tokio::time::timeout(LIMIT, c.until_stop("a1", before)).await;
    assert!(early.is_err(), "nobody asked");
    c.ending("a1").done();
    c.until_stop("a1", before).await;
}
