//! Tools whose approval cannot be checked wait for a new one.

use super::*;
use crate::chat::error::ChatError;
use crate::tools::auth::{DeniedSecrets, InMemorySecrets};

async fn approved(d: &Path, name: &str) {
    let draft = json!({
        "name": name,
        "description": format!("The tool {name}."),
        "script": "function main() { return 1; }",
        "http_hosts": ["api.example.com"],
        "new_anyway": true,
    });
    create(d, "", &draft).await.unwrap();
    promote(d, name, Some(3)).await.unwrap();
}

/// The app closed: what it keeps in memory about this folder is gone.
fn close(d: &Path) {
    forget_signing_key(d);
}

fn why(d: &Path, name: &str) -> Option<Waits> {
    waits(d, &load(d, name).unwrap())
}

fn seen(d: &Path, name: &str) -> String {
    let view = views(d).into_iter().find(|v| v.name == name).unwrap();
    view.waits.expect("it waits").seen
}

fn offered(d: &Path) -> usize {
    definitions(d).len()
}

#[tokio::test]
async fn without_the_key_an_approved_tool_waits_and_stays() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let store = InMemorySecrets::with(&[]);
    ensure_signing_key_in(d, &store).await;
    approved(d, "counted").await;
    keep_latest(d, &store).await;
    let file = std::fs::read(path(d, "counted").unwrap()).unwrap();
    close(d);
    ensure_signing_key_in(d, &DeniedSecrets::shared()).await;
    assert_eq!(why(d, "counted"), Some(Waits::NoKey));
    assert_eq!(offered(d), 0);
    let refused = call(d, "counted", &json!({}), None).await.unwrap_err();
    assert!(refused.to_string().contains("keychain"), "{refused}");
    let listed = &views(d)[0];
    assert_eq!((listed.name.as_str(), listed.status), ("counted", "active"));
    assert_eq!(
        listed.waits.as_ref().unwrap().access.http_hosts,
        ["api.example.com"]
    );
    // With the key back it is approved as before: nothing was written meanwhile.
    assert_eq!(std::fs::read(path(d, "counted").unwrap()).unwrap(), file);
    close(d);
    ensure_signing_key_in(d, &store).await;
    assert_eq!((why(d, "counted"), offered(d)), (None, 1));
}

#[tokio::test]
async fn an_approval_without_a_keychain_lasts_until_the_app_closes() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    approved(d, "for_now").await;
    assert_eq!(offered(d), 1);
    assert_eq!(call(d, "for_now", &json!({}), None).await.unwrap(), "1");
    // Changed outside the app, it waits at once.
    let mut changed = load(d, "for_now").unwrap();
    changed.granted.http_hosts.push("other.example.com".into());
    let text = serde_json::to_string(&changed).unwrap();
    let kept = std::fs::read(path(d, "for_now").unwrap()).unwrap();
    std::fs::write(path(d, "for_now").unwrap(), text).unwrap();
    assert_eq!((why(d, "for_now"), offered(d)), (Some(Waits::NoKey), 0));
    std::fs::write(path(d, "for_now").unwrap(), kept).unwrap();
    assert_eq!(offered(d), 1);
    close(d);
    assert_eq!((why(d, "for_now"), offered(d)), (Some(Waits::NoKey), 0));
}

#[tokio::test]
async fn an_approval_is_signed_when_the_key_arrives() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let store = InMemorySecrets::with(&[]);
    approved(d, "signed_later").await;
    assert!(load(d, "signed_later").unwrap().signature.is_none());
    ensure_signing_key_in(d, &store).await;
    assert!(load(d, "signed_later").unwrap().signature.is_some());
    keep_latest(d, &store).await;
    close(d);
    ensure_signing_key_in(d, &store).await;
    assert_eq!(offered(d), 1);
}

#[tokio::test]
async fn a_waiting_tool_is_approved_as_it_was_shown() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    approved(d, "again").await;
    let until = load(d, "again").unwrap().granted_until;
    assert!(until.is_some());
    close(d);
    let shown = seen(d, "again");
    // Changed after it was shown: not approved.
    let mut changed = load(d, "again").unwrap();
    changed.granted.http_hosts.push("other.example.com".into());
    let kept = std::fs::read(path(d, "again").unwrap()).unwrap();
    std::fs::write(
        path(d, "again").unwrap(),
        serde_json::to_string(&changed).unwrap(),
    )
    .unwrap();
    assert!(approve_again(d, "again", &shown).await.is_err());
    assert_eq!(offered(d), 0);
    std::fs::write(path(d, "again").unwrap(), kept).unwrap();
    approve_again(d, "again", &shown).await.unwrap();
    assert_eq!((why(d, "again"), offered(d)), (None, 1));
    let tool = load(d, "again").unwrap();
    assert_eq!(tool.granted.http_hosts, ["api.example.com"]);
    assert_eq!(tool.granted_until, until, "access still ends when it did");
}

#[tokio::test]
async fn a_tool_of_a_lost_key_is_approved_without_being_written_again() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    ensure_signing_key_in(d, &InMemorySecrets::with(&[])).await;
    approved(d, "of_before").await;
    close(d);
    let new = InMemorySecrets::with(&[]);
    ensure_signing_key_in(d, &new).await;
    assert_eq!(why(d, "of_before"), Some(Waits::NotAsApproved));
    approve_again(d, "of_before", &seen(d, "of_before"))
        .await
        .unwrap();
    assert_eq!(offered(d), 1);
    keep_latest(d, &new).await;
    close(d);
    ensure_signing_key_in(d, &new).await;
    assert_eq!(offered(d), 1);
}

#[tokio::test]
async fn the_list_says_until_when_the_access_lasts() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    ensure_signing_key_in(d, &InMemorySecrets::with(&[])).await;
    approved(d, "dated").await;
    close(d);
    ensure_signing_key_in(d, &DeniedSecrets::shared()).await;
    let until = || views(d)[0].waits.as_ref().unwrap().until;
    let ends = until().expect("given for three days");
    assert!(ends > Utc::now() && ends < Utc::now() + chrono::Duration::days(4));
    // The date taken out of the file: said, before it is approved.
    let mut tool = load(d, "dated").unwrap();
    tool.expires.clear();
    tool.granted_until = None;
    let text = serde_json::to_string(&tool).unwrap();
    std::fs::write(path(d, "dated").unwrap(), text).unwrap();
    assert_eq!(until(), None);
}

/// An approval and Private are two questions, and neither answers the other: a tool that waits does
/// not run because Private keeps it here, and one approved again with the hosts that were shown
/// reaches none of them while Private is on.
#[tokio::test]
async fn an_approval_and_private_are_both_asked() {
    let dir = crate::chat::egress::private_folder(false);
    let d = dir.path();
    // The sandbox looks at the host first and then refuses the method, so nothing is looked up or
    // sent, also where the host is allowed.
    let script = "function main() { return fetch('PUT', 'https://tool.invalid/', ''); }";
    let draft = json!({ "name": "rates", "description": "Rates.", "script": script, "http_hosts": ["tool.invalid"], "new_anyway": true });
    create(d, "", &draft).await.unwrap();
    promote(d, "rates", None).await.unwrap();
    close(d);
    let said = async || {
        let refused = call(d, "rates", &json!({}), None).await.unwrap_err();
        refused.to_string()
    };
    let waiting = said().await;
    assert!(waiting.contains("waits for approval"), "{waiting}");
    approve_again(d, "rates", &seen(d, "rates")).await.unwrap();
    let private = said().await;
    assert!(private.contains("no http capability"), "{private}");
    // Private off, it is the tool that was approved.
    crate::chat::egress::set_private(d, false);
    let allowed = said().await;
    assert!(allowed.contains("method `PUT` is not allowed"), "{allowed}");
}

/// "Test and save" in the edit window, where the refusals send the person.
async fn test_and_save(d: &Path, name: &str, script: &str) -> Result<String, ChatError> {
    let tool = json!({ "name": name, "description": "Mine.", "parameters": { "type": "object" }, "script": script });
    match replacing(d, tool, None).await? {
        Tested::On(output) => Ok(output),
        Tested::Asks(gives) => panic!("it asks: {gives}"),
    }
}

async fn replacing(d: &Path, mut tool: Value, yes: Option<&str>) -> Result<Tested, ChatError> {
    tool["replace"] = json!(yes);
    write(d, serde_json::from_value(tool).unwrap()).await
}

/// A tool whose signed test gives 1, in an app that the keychain gives no key: closed and opened.
async fn without_its_key(d: &Path, name: &str) {
    ensure_signing_key_in(d, &InMemorySecrets::with(&[])).await;
    approved(d, name).await;
    close(d);
    ensure_signing_key_in(d, &DeniedSecrets::shared()).await;
}

fn gives(name: &str, result: u8) -> Value {
    json!({ "name": name, "description": "Mine.", "parameters": { "type": "object" }, "script": format!("function main() {{ return {result}; }}") })
}

fn expected(checks: &[Check]) -> Vec<&str> {
    checks.iter().map(|c| c.expected.as_str()).collect()
}

/// Before, "Test and save" kept whatever the script gave now as the test, without a word.
#[tokio::test]
async fn a_test_that_cannot_be_checked_is_kept_and_the_person_is_asked_before_it_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    without_its_key(d, "earlier").await;
    let asked = replacing(d, gives("earlier", 2), None).await.unwrap();
    let asks = "{} gave 2 instead of 1";
    assert_eq!(asked, Tested::Asks(asks.into()));
    // Off until the person answers, with the earlier test as it was; asked again, the same.
    let held = load(d, "earlier").unwrap();
    assert_eq!((offered(d), held.status), (0, Status::Candidate));
    assert_eq!(expected(&held.unchecked), ["1"]);
    assert!(held.checks.is_empty() && views(d)[0].unchecked_test);
    // A yes to something else is no yes to this.
    let other = replacing(d, gives("earlier", 3), Some(asks)).await.unwrap();
    assert_eq!(other, Tested::Asks("{} gave 3 instead of 1".into()));
    assert_eq!(offered(d), 0);
    let done = replacing(d, gives("earlier", 2), Some(asks)).await.unwrap();
    assert_eq!(done, Tested::On("2".into()));
    let now = load(d, "earlier").unwrap();
    assert_eq!((expected(&now.checks), offered(d)), (vec!["2"], 1));
    assert!(now.unchecked.is_empty() && !views(d)[0].unchecked_test);
}

/// A rewrite by the assistant, and the card that the person accepts, do not replace it either.
#[tokio::test]
async fn the_assistant_cannot_replace_a_test_that_cannot_be_checked() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    without_its_key(d, "rewritten").await;
    let report = create(d, "chat", &gives("rewritten", 2)).await.unwrap();
    assert!(report.contains("gave 2 instead of 1"), "{report}");
    let refused = promote(d, "rewritten", None).await.unwrap_err().to_string();
    assert!(refused.contains("gave 2 instead of 1"), "{refused}");
    assert_eq!(offered(d), 0);
    // The same result as the earlier test, run again now: it is vouched for from here.
    create(d, "chat", &gives("rewritten", 1)).await.unwrap();
    promote(d, "rewritten", None).await.unwrap();
    let tool = load(d, "rewritten").unwrap();
    assert_eq!((expected(&tool.checks), offered(d)), (vec!["1"], 1));
    assert!(tool.unchecked.is_empty());
}

/// What was approved again without the key keeps its test marked, and the mark is signed with the
/// rest: a file with the mark taken off is not the one that was approved.
#[tokio::test]
async fn approving_again_does_not_vouch_for_the_test() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    without_its_key(d, "marked").await;
    approve_again(d, "marked", &seen(d, "marked"))
        .await
        .unwrap();
    let marked = load(d, "marked").unwrap();
    assert!(marked.checks.is_empty() && offered(d) == 1);
    assert_eq!(expected(&marked.unchecked), ["1"]);
    let file = path(d, "marked").unwrap();
    let kept = std::fs::read(&file).unwrap();
    let edits: [fn(&mut ScriptTool); 2] = [
        |t| t.checks = std::mem::take(&mut t.unchecked),
        |t| t.unchecked.clear(),
    ];
    for edit in edits {
        let mut changed = marked.clone();
        edit(&mut changed);
        std::fs::write(&file, serde_json::to_string(&changed).unwrap()).unwrap();
        assert_eq!(offered(d), 0);
    }
    std::fs::write(&file, kept).unwrap();
    assert_eq!(offered(d), 1);
}

/// Nobody is asked when the daily pass brings an earlier version back, so a test that cannot be
/// checked does not say that the version is good: the tool goes off instead.
#[tokio::test]
async fn an_unchecked_test_brings_no_version_back_by_itself() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    approved(d, "daily").await;
    create(d, "", &gives("daily", 1)).await.unwrap();
    promote(d, "daily", None).await.unwrap();
    let mut broken = load(d, "daily").unwrap();
    broken.script = "function main() { return 2; }".into();
    broken.approved_hash = Some(approval_hash(&broken));
    broken.unchecked = std::mem::take(&mut broken.checks);
    save(d, &broken).unwrap();
    let done = check_all(d).await;
    assert_eq!(
        (done.reverted.len(), done.demoted),
        (0, vec!["daily".to_string()])
    );
    assert_eq!(offered(d), 0);
}

/// What the button's window shows (`String::from`): a sentence for the person, and below its mark the
/// exact cause.
#[tokio::test]
async fn a_refusal_says_what_happened_in_plain_words_and_the_cause_apart() {
    let plain = |said: &str| {
        let words = ["regression", "promot", "create_tool", "signed", "`"];
        assert!(words.iter().all(|w| !said.contains(w)), "{said}");
    };
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    // With the key, the test stays the one Cortex signed when the script changes outside it.
    ensure_signing_key_in(d, &InMemorySecrets::with(&[])).await;
    approved(d, "counted").await;
    let mut tool = load(d, "counted").unwrap();
    tool.script = "function main() { return 2; }".into();
    let text = serde_json::to_string(&tool).unwrap();
    std::fs::write(path(d, "counted").unwrap(), text).unwrap();
    let refused = approve_again(d, "counted", &seen(d, "counted")).await;
    let said = String::from(refused.unwrap_err());
    let (advice, cause) = said
        .split_once("\n[said:counted]\n")
        .expect("the cause is apart");
    assert!(
        advice.contains("no longer gives the result of its test"),
        "{advice}"
    );
    assert!(advice.contains("Test and save"), "what to do: {advice}");
    plain(advice);
    assert_eq!(cause, "{} gave 2 instead of 1");
    assert_eq!(offered(d), 0);

    // The assistant still reads the exact cause in its own words.
    let told = promote(d, "counted", None).await.unwrap_err().to_string();
    assert!(
        told.contains("regression checks") && told.contains("gave 2 instead of 1"),
        "{told}"
    );

    let changed = String::from(
        approve_again(d, "counted", "another state")
            .await
            .unwrap_err(),
    );
    assert!(changed.contains("open it again"), "{changed}");
    plain(&changed);

    // What it says to do turns the tool on, and only that.
    let unchanged = String::from(test_and_save(d, "counted", &tool.script).await.unwrap_err());
    let (advice, cause) = unchanged.split_once("\n[said:counted]\n").expect("apart");
    assert!(advice.contains("no longer gives the result"), "{advice}");
    plain(advice);
    assert_eq!(cause, "{} gave 2 instead of 1");
    assert_eq!(offered(d), 0);
    let corrected = "function main() { return 1; }";
    test_and_save(d, "counted", corrected).await.unwrap();
    assert_eq!(offered(d), 1);
}

#[tokio::test]
async fn a_changed_tool_with_no_earlier_copy_says_how_to_go_on() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    ensure_signing_key_in(d, &InMemorySecrets::with(&[])).await;
    approved(d, "changed").await;
    let mut tool = load(d, "changed").unwrap();
    tool.granted.http_hosts.push("other.example.com".into());
    std::fs::write(
        path(d, "changed").unwrap(),
        serde_json::to_string(&tool).unwrap(),
    )
    .unwrap();
    std::fs::remove_dir_all(chat_dir(d).join("script-tools-signed")).unwrap();
    // The versions are kept there.
    std::fs::remove_dir_all(chat_dir(d).join("artifact-store")).unwrap();
    let refused = approve_again(d, "changed", &seen(d, "changed")).await;
    let said = String::from(refused.unwrap_err());
    assert!(
        said.contains("changed outside Cortex") && said.contains("Test and save"),
        "{said}"
    );
    assert!(!said.contains("create_tool"), "{said}");
    let same = "function main() { return 1; }";
    test_and_save(d, "changed", same).await.unwrap();
    assert_eq!(offered(d), 1);
}
