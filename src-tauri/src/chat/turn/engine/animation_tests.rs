//! `make_animation` runs code a model wrote, so a turn protects it as it does `run_code`: the
//! same answer in every approval mode, in the sandbox and without one, for both engines.

use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::turn_tests::{calls, request, run, says, tool_ends, with_reviewer};
use super::*;
use crate::chat::animation::testing::{
    call, downloads, fake_programs, folder, videos, without_sandbox,
};
use crate::chat::animation::MAKE_ANIMATION;
use crate::chat::host::testing::TestHost;
use crate::chat::scheduled_runs::{ScheduledRun, ScheduledRuns};
use crate::tools::registry::ApprovalDecision;

const MODEL: &str = "mock/main";
const CHAT: &str = "chat-1";

/// A chat whose model makes one animation with `engine`, with stand-in programs; the user
/// answers `answer` to a card.
fn chat(engine: &str, sandboxed: bool, answer: ApprovalDecision) -> Arc<TestHost> {
    let host = Arc::new(TestHost::new());
    let turns = vec![calls(MAKE_ANIMATION, call(engine)), says("Done.")];
    host.model(MODEL, MockCompletionModel::from_stream_turns(turns).erase());
    fake_programs(host.dir.path(), "");
    if !sandboxed {
        without_sandbox(host.dir.path());
    }
    *host.answer.lock().unwrap() = answer;
    host
}

/// What the turn did: the cards shown, with their reasons, and whether a video was made. Nothing
/// may have started or been written when none was.
fn outcome(host: &TestHost) -> (Vec<String>, bool, String) {
    let d = host.dir.path();
    let cards = host.approvals.lock().unwrap().clone();
    assert!(cards.iter().all(|c| c == MAKE_ANIMATION), "{cards:?}");
    let made = videos(d, CHAT) == 1;
    if !made {
        assert!(downloads(d).is_empty(), "a download started");
        assert!(!folder(d, CHAT).exists(), "the source was written");
    }
    let reasons = host.reasons.lock().unwrap().clone();
    (reasons, made, tool_ends(host)[0].0.clone())
}

fn has_sandbox(sandboxed: bool) -> bool {
    !sandboxed || sandbox::bubblewrap().is_some()
}

/// Every mode, in the sandbox and without one: who is asked, why, and that a declined or refused
/// render started nothing. The expected answers are written out, one by one.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_animation_follows_the_one_decision_in_every_mode() {
    use ApprovalMode::*;
    let mut cases = Vec::new();
    for engine in ["html", "manim"] {
        for sandboxed in [true, false].into_iter().filter(|s| has_sandbox(*s)) {
            for always in [false, true] {
                for mode in [Ask, AcceptEdits, Plan, Auto, Unattended, Autonomous] {
                    let case = follows_the_gate(engine, sandboxed, always, mode);
                    cases.push(tokio::spawn(case));
                }
            }
        }
    }
    for case in cases {
        case.await.unwrap();
    }
}

/// Why the first card asks where one does, or what the model is told where none may.
enum Answer {
    Runs,
    Asks(&'static str),
    Refuses(&'static str),
}

fn expected(mode: ApprovalMode, sandboxed: bool, always: bool) -> Answer {
    use ApprovalMode::*;
    match (mode, sandboxed) {
        (Plan, _) => Answer::Refuses("Plan mode"),
        (Unattended, true) => Answer::Refuses("may not make changes"),
        // Allowing changes would not let it either.
        (Unattended | Autonomous, false) => Answer::Refuses("files and the internet, and nobody"),
        (_, false) => Answer::Asks(NOT_ISOLATED),
        (Ask | AcceptEdits, true) if !always => Answer::Asks(""),
        _ => Answer::Runs,
    }
}

const NOT_ISOLATED: &str =
    "it runs on your computer, with access to your files and the internet; it asks every time";

async fn follows_the_gate(engine: &'static str, sandboxed: bool, always: bool, mode: ApprovalMode) {
    let case = format!("{engine} {mode:?} sandboxed={sandboxed} always={always}");
    let gate = expected(mode, sandboxed, always);
    // Where nobody is asked, a user who would decline shows that nobody was.
    let answers: &[_] = match gate {
        Answer::Asks(_) => &[ApprovalDecision::Deny, ApprovalDecision::Once],
        _ => &[ApprovalDecision::Deny],
    };
    for answer in answers {
        let host = chat(engine, sandboxed, *answer);
        with_reviewer(&host, "ALLOW");
        sandbox::set_always_allowed(host.dir.path(), always).unwrap();
        run(&host, &request("Animate it", mode)).await.unwrap();
        let (reasons, made, text) = outcome(&host);
        match gate {
            Answer::Runs => {
                assert!(reasons.is_empty() && made, "{case}: {text}");
            }
            Answer::Refuses(why) => {
                assert!(reasons.is_empty() && !made, "{case}");
                assert!(text.contains(why), "{case}: {text}");
            }
            Answer::Asks(why) => {
                assert_eq!(reasons, [why], "{case}");
                assert_eq!(made, *answer == ApprovalDecision::Once, "{case}");
                let declined = text.starts_with("The user declined to run this code.");
                assert_eq!(declined, !made, "{case}: {text}");
            }
        }
    }
}

/// The answers above where they matter most, so a change of `expected` is noticed here.
#[tokio::test]
async fn an_unsandboxed_animation_asks_in_auto_and_never_runs_unwatched() {
    for engine in ["html", "manim"] {
        let host = chat(engine, false, ApprovalDecision::Deny);
        with_reviewer(&host, "ALLOW");
        sandbox::set_always_allowed(host.dir.path(), true).unwrap();
        run(&host, &request("Animate it", ApprovalMode::Auto))
            .await
            .unwrap();
        let (reasons, made, _) = outcome(&host);
        assert_eq!(reasons, [NOT_ISOLATED]);
        assert!(!made);
        for mode in [
            ApprovalMode::Autonomous,
            ApprovalMode::Unattended,
            ApprovalMode::Plan,
        ] {
            let host = chat(engine, false, ApprovalDecision::Once);
            run(&host, &request("Animate it", mode)).await.unwrap();
            let (reasons, made, _) = outcome(&host);
            assert!(reasons.is_empty() && !made, "{engine} {mode:?}");
        }
    }
}

/// Auto's reviewer and its check for commands that are hard to undo see the source too.
#[tokio::test]
async fn auto_asks_when_the_source_or_the_reviewer_gives_a_reason() {
    if !has_sandbox(true) {
        return;
    }
    let host = chat("manim", true, ApprovalDecision::Deny);
    let reviewer = with_reviewer(&host, "ASK: it reads more than it was asked to.");
    run(&host, &request("Animate it", ApprovalMode::Auto))
        .await
        .unwrap();
    let (reasons, made, _) = outcome(&host);
    assert!(reasons.len() == 1 && !made, "{reasons:?}");
    assert_eq!(reviewer.requests().len(), 1);

    let mut risky = call("manim");
    risky["source"] = json!("class Main: pass\nimport os; os.system('rm -rf x')");
    let host = chat("manim", true, ApprovalDecision::Deny);
    let turns = vec![calls(MAKE_ANIMATION, risky), says("Done.")];
    host.model(MODEL, MockCompletionModel::from_stream_turns(turns).erase());
    with_reviewer(&host, "ALLOW");
    run(&host, &request("Animate it", ApprovalMode::Auto))
        .await
        .unwrap();
    let (reasons, made, _) = outcome(&host);
    assert_eq!(
        reasons,
        ["it deletes files recursively; it asks every time"]
    );
    assert!(!made);
}

/// "Always allow" is the one kept for isolated code; a render without a sandbox keeps nothing.
#[tokio::test]
async fn always_allow_is_kept_only_for_isolated_renders() {
    for sandboxed in [true, false].into_iter().filter(|s| has_sandbox(*s)) {
        let host = chat("manim", sandboxed, ApprovalDecision::Always);
        run(&host, &request("Animate it", ApprovalMode::Ask))
            .await
            .unwrap();
        assert!(outcome(&host).1);
        assert_eq!(sandbox::always_allowed(host.dir.path()), sandboxed);
    }
}

/// A scheduled run that pauses for approval asks on a card, isolated or not (R6.19).
#[tokio::test]
async fn an_animation_in_a_pausing_run_asks_instead_of_refusing() {
    for sandboxed in [true, false].into_iter().filter(|s| has_sandbox(*s)) {
        for mode in [ApprovalMode::Unattended, ApprovalMode::Autonomous] {
            let host = chat("manim", sandboxed, ApprovalDecision::Once);
            let runs = host.state.part::<ScheduledRuns>();
            assert!(runs.begin(ScheduledRun {
                task_id: "t1".into(),
                title: "Film".into(),
                wait: Some(std::time::Duration::from_secs(3600)),
                keep_awake: false,
            }));
            runs.attach("t1", CHAT);
            super::unattended_tests::save_routine(&host, mode == ApprovalMode::Autonomous);
            run(&host, &request("Animate it", mode)).await.unwrap();
            let (reasons, made, text) = outcome(&host);
            let asks = mode == ApprovalMode::Unattended || !sandboxed;
            assert_eq!(reasons.len(), usize::from(asks), "{mode:?} {sandboxed}");
            assert!(made, "{text}");
        }
    }
}

/// Workers are not offered animations: one that calls it anyway runs nothing and asks nobody,
/// even where the chat itself would run it.
#[tokio::test]
async fn a_worker_makes_no_animation() {
    for mode in [
        ApprovalMode::Ask,
        ApprovalMode::Auto,
        ApprovalMode::Autonomous,
    ] {
        let host = chat("manim", true, ApprovalDecision::Once);
        with_reviewer(&host, "ALLOW");
        let delegate = json!({ "tasks": [{ "title": "Film", "instructions": "Animate it." }] });
        let model = MockCompletionModel::from_stream_turns(vec![
            calls(builtins::DELEGATE, delegate),
            calls(MAKE_ANIMATION, call("manim")),
            says("The animation was not made, because this worker has no tool for it."),
            says("Done."),
        ]);
        host.model(MODEL, model.clone().erase());
        run(&host, &request("Animate it", mode)).await.unwrap();
        assert_eq!(model.requests().len(), 4, "{mode:?}");
        assert!(host.approvals.lock().unwrap().is_empty(), "{mode:?}");
        let written = walkdir::WalkDir::new(host.dir.path())
            .into_iter()
            .filter_map(Result::ok)
            .any(|e| e.file_name() == "scene.py");
        assert!(!written, "{mode:?}");
    }
}

/// With Privado on, a call that would need the network is refused before the user is asked.
#[tokio::test]
async fn privado_refuses_before_asking() {
    for (engine, sandboxed) in [("html", true), ("html", false), ("manim", false)] {
        if !has_sandbox(sandboxed) {
            continue;
        }
        let host = chat(engine, sandboxed, ApprovalDecision::Once);
        let mut file = providers::load(host.dir.path());
        file.profiles.private = true;
        providers::save(host.dir.path(), &file).unwrap();
        // A model here, as Privado needs one.
        let here = "ollama/qwen3.5-4b";
        let turns = vec![calls(MAKE_ANIMATION, call(engine)), says("Done.")];
        host.model(here, MockCompletionModel::from_stream_turns(turns).erase());
        let mut asked = request("Animate it", ApprovalMode::Ask);
        asked.model = here.into();
        run(&host, &asked).await.unwrap();
        let (reasons, made, text) = outcome(&host);
        assert!(reasons.is_empty() && !made, "{text}");
        assert!(text.contains("Priva"), "{text}");
    }
}
