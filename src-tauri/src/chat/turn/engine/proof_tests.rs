//! Answers checked with a program before the turn ends (change `one-prompt-loop`): what is
//! corrected, what stays as it was, and which answers are not checked at all.

use std::sync::Arc;

use rig_core::test_utils::{MockCompletionModel, MockStreamEvent};
use serde_json::json;

use super::turn_tests::{calls, host_with, request, run, saved, says};
use super::*;
use crate::chat::host::testing::TestHost;

const ASK: &str = "Sales were 10, 20, 30 and 45. Give me the total and each share.";
const ANSWER: &str =
    "The total is 104: 10, 20, 30 and 45.\n\nShares: 9.5 %, 19 %, 28.6 % and 42.9 %.";
const QUESTION: &str = "Before the answer below is handed over, question it.";

fn isolated(host: &TestHost) -> bool {
    let found = sandbox::isolated(&Default::default(), host.dir.path());
    if !found {
        eprintln!("not checked here: nothing isolates code on this computer");
    }
    found
}

/// A program that prints the total, as the model would write it.
fn adds() -> Vec<MockStreamEvent> {
    let code = "echo \"total = $((10 + 20 + 30 + 45)) -> the answer says 104: FAILS\"";
    calls(
        sandbox::RUN_CODE,
        json!({ "language": "bash", "code": code }),
    )
}

fn corrects(find: &str, with: &str, evidence: &str) -> Vec<MockStreamEvent> {
    let change = json!({ "find": find, "with": with, "evidence": evidence });
    says(&json!({ "changes": [change] }).to_string())
}

fn right() -> Vec<MockStreamEvent> {
    corrects("total is 104", "total is 105", "total = 105 -> the answer")
}

fn answer(host: &TestHost) -> String {
    context::message_text(saved(host).messages.last().unwrap())
}

fn asked(model: &MockCompletionModel, at: usize) -> String {
    serde_json::to_string(&model.requests()[at].chat_history).unwrap()
}

async fn turn_of(
    turns: Vec<Vec<MockStreamEvent>>,
    ask: TurnRequest,
) -> Option<(Arc<TestHost>, MockCompletionModel)> {
    let (host, model) = host_with(turns);
    if !isolated(&host) {
        return None;
    }
    assert_eq!(run(&host, &ask).await, Ok(false));
    Some((host, model))
}

fn auto() -> TurnRequest {
    request(ASK, ApprovalMode::Auto)
}

#[tokio::test]
async fn a_wrong_figure_is_corrected_and_the_rest_of_the_answer_stays() {
    let turns = vec![says(ANSWER), adds(), right()];
    let Some((host, model)) = turn_of(turns, auto()).await else {
        return;
    };
    let corrected = ANSWER.replace("104", "105");
    assert_eq!(answer(&host), corrected);
    assert_eq!(model.requests().len(), 3);
    let first = asked(&model, 1);
    assert!(first.contains(QUESTION) && first.contains(ASK) && first.contains("total is 104"));
    let tools = &model.requests()[1].tools;
    assert_eq!(
        (tools.len(), tools[0].name.as_str()),
        (1, sandbox::RUN_CODE)
    );
    assert!(asked(&model, 2).contains("total = 105"), "what it printed");
    // The chat keeps the answer and nothing of the check, but says that it was corrected.
    let chat = saved(&host);
    assert_eq!(chat.messages.len(), 2);
    let notice = &chat.notices.last().unwrap().1;
    assert!(
        notice.contains("“total is 104” → “total is 105”"),
        "{notice}"
    );
    // The page drops the first answer and gets the corrected one.
    let events = host.events();
    let gone = events.iter().position(
        |e| matches!(e, ChatEvent::Withdrawn { text, .. } if *text as usize == ANSWER.chars().count()),
    );
    let new = events
        .iter()
        .position(|e| matches!(e, ChatEvent::Text { text, .. } if *text == corrected));
    assert!(gone.is_some() && gone < new);
    assert!(host.approvals.lock().unwrap().is_empty(), "nobody is asked");
}

#[tokio::test]
async fn an_answer_that_holds_and_a_correction_nobody_can_show_change_nothing() {
    let holds = vec![says(ANSWER), adds(), says("{\"changes\":[]}")];
    // Asked once more, it says the same again.
    let bare = || corrects("28.6 %", "28.7 %", "a careful count of the shares");
    let unshown = vec![says(ANSWER), adds(), bare(), bare()];
    let lost = vec![says(ANSWER), adds(), says("All of it is right.")];
    for turns in [holds, unshown, lost] {
        let calls = turns.len();
        let Some((host, model)) = turn_of(turns, auto()).await else {
            return;
        };
        assert_eq!(
            (answer(&host).as_str(), model.requests().len()),
            (ANSWER, calls)
        );
        assert!(saved(&host).notices.is_empty());
        let taken = |e: &ChatEvent| matches!(e, ChatEvent::Withdrawn { .. });
        assert!(!host.events().iter().any(taken));
    }
}

#[tokio::test]
async fn a_refused_correction_is_asked_for_once_more_with_the_reason() {
    let wrong = corrects("total is 104", "total is 105", "I added them up again");
    let turns = vec![says(ANSWER), adds(), wrong, right()];
    let Some((host, model)) = turn_of(turns, auto()).await else {
        return;
    };
    assert!(asked(&model, 3).contains("its evidence was not printed, sent or seen"));
    assert_eq!(answer(&host), ANSWER.replace("104", "105"));
}

#[tokio::test]
async fn what_has_nothing_to_prove_ends_as_before() {
    let plain = turn_of(vec![says("Canberra, since 1913.")], auto()).await;
    let planning = turn_of(vec![says(ANSWER)], request(ASK, ApprovalMode::Plan)).await;
    let unwatched = TurnRequest {
        unwatched: Some(Unwatched::Container),
        ..auto()
    };
    let (host, model) = host_with(vec![says(ANSWER); 3]);
    run(&host, &unwatched).await.unwrap();
    let texts = Vec::from_iter((0..model.requests().len()).map(|n| asked(&model, n)));
    assert!(!texts.iter().any(|text| text.contains(QUESTION)));
    for (_, model) in [plain, planning].into_iter().flatten() {
        assert_eq!(model.requests().len(), 1);
    }
}

/// Where a program would ask first, the check is not made, unless the person let code run.
#[tokio::test]
async fn a_check_never_asks_the_person() {
    for allowed in [false, true] {
        let (host, model) = host_with(vec![says(ANSWER), adds(), right()]);
        if !isolated(&host) {
            return;
        }
        sandbox::set_always_allowed(host.dir.path(), allowed).unwrap();
        let ask = request(ASK, ApprovalMode::Ask);
        assert_eq!(run(&host, &ask).await, Ok(false));
        assert_eq!(model.requests().len(), if allowed { 3 } else { 1 });
        assert!(host.approvals.lock().unwrap().is_empty());
    }
}

/// The service refuses a level the model does not have, and the check would end without a word.
#[tokio::test]
async fn the_check_asks_for_an_effort_that_the_model_takes() {
    for (model, level) in [
        ("mistral/zai-glm-5-3-flash", Effort::Low),
        ("anthropic/claude-sonnet-5-5", Effort::Medium),
    ] {
        let ask = TurnRequest {
            model: model.into(),
            speed: Speed::Think,
            ..auto()
        };
        let (host, mock) = host_with(vec![says(ANSWER), adds(), right()]);
        if !isolated(&host) {
            return;
        }
        host.model(model, mock.clone().erase());
        assert_eq!(run(&host, &ask).await, Ok(false));
        let asked = mock.requests()[1].options.reasoning;
        assert_eq!(asked, Some(level.into()), "{model}");
    }
}
