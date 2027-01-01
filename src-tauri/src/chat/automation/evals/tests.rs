//! Evaluation suites, trial copies and regression cases.

use super::*;

#[test]
fn suites_live_outside_the_folder_tools_write() {
    let dir = tempfile::tempdir().unwrap();
    ensure_starter(dir.path()).unwrap();
    assert_eq!(suites(dir.path()), vec![STARTER.to_string()]);
    assert_eq!(cases(dir.path(), STARTER).len(), 3);
    assert!(!evals_dir(dir.path()).starts_with(crate::chat::store::chat_dir(dir.path())));
    // Running the starter again keeps the user's edits.
    let mut edited = cases(dir.path(), STARTER)[0].clone();
    edited.facts = vec!["1.99".into()];
    add_case(dir.path(), STARTER, &edited).unwrap();
    ensure_starter(dir.path()).unwrap();
    assert!(cases(dir.path(), STARTER)
        .iter()
        .any(|c| c.facts == vec!["1.99".to_string()]));
}

#[cfg(feature = "self-improvement")]
#[test]
fn the_first_nightly_run_has_the_starter_suite_to_run() {
    let dir = tempfile::tempdir().unwrap();
    assert!(suites(dir.path()).is_empty());
    assert_eq!(nightly_suites(dir.path()), vec![STARTER.to_string()]);
    assert_eq!(cases(dir.path(), STARTER).len(), 3);
    // A user's own suites are run as they are; the starter is not added beside them.
    let other = tempfile::tempdir().unwrap();
    let mut case = cases(dir.path(), STARTER)[0].clone();
    case.id = "mine".into();
    add_case(other.path(), "office", &case).unwrap();
    assert_eq!(nightly_suites(other.path()), vec!["office".to_string()]);
    // The cases run on a copy of the data taken afterwards: the starter is in it.
    let copy = trial_folder(dir.path()).unwrap();
    assert_eq!(cases(&copy.dir, STARTER).len(), 3);
}

/// What is kept to go back in the person's folders can take gigabytes and is not needed.
#[test]
fn a_trial_leaves_the_restore_points() {
    let dir = tempfile::tempdir().unwrap();
    let points = dir.path().join("chat/restore-points");
    std::fs::create_dir_all(&points).unwrap();
    std::fs::write(points.join("a"), "a copy").unwrap();
    std::fs::write(dir.path().join("chat/settings.json"), "{}").unwrap();
    let copy = trial_folder(dir.path()).unwrap();
    assert!(copy.dir.join("chat/settings.json").exists());
    assert!(!copy.dir.join("chat/restore-points").exists());
}

/// A top-level link that leads back up to the data folder, or above it, is left out of a
/// trial's copy rather than copying the copy into itself.
#[test]
#[cfg(unix)]
fn a_link_back_up_to_the_data_folder_is_not_copied() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    std::fs::create_dir_all(d.join("chat")).unwrap();
    std::fs::write(d.join("chat").join("memories.json"), "{}").unwrap();
    // A `skills` link to the data folder itself, or one above it, would copy the copy.
    std::os::unix::fs::symlink(d, d.join("skills")).unwrap();
    std::os::unix::fs::symlink(d.parent().unwrap(), d.join("evals")).unwrap();
    let folder = trial_folder(d).unwrap();
    assert!(folder.dir.join("chat").join("memories.json").exists());
    assert!(!folder.dir.join("skills").exists());
    assert!(!folder.dir.join("evals").exists());
}

/// A trial's copy has what shapes an answer and none of the conversations or traces, and is
/// gone once dropped, however the trial ended.
#[test]
fn a_trial_copy_is_partial_and_removed_when_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let chat = d.join("chat");
    std::fs::create_dir_all(chat.join("conversations")).unwrap();
    std::fs::write(chat.join("conversations").join("c.json"), "{}").unwrap();
    std::fs::write(chat.join("memories.json"), "{}").unwrap();
    std::fs::write(chat.join("traces.db"), "x").unwrap();
    add_case(
        d,
        "s",
        &Case {
            id: "a".into(),
            prompt: "p".into(),
            facts: vec!["f".into()],
            ..Case::default()
        },
    )
    .unwrap();
    let of_agents = ["acp-bin", "agent-envs", "browser-profiles", "machines"];
    for folder in of_agents {
        std::fs::create_dir_all(chat.join(folder)).unwrap();
    }
    std::fs::create_dir_all(chat.join("trash")).unwrap();
    // On macOS the local models share this folder.
    std::fs::create_dir_all(d.join("models")).unwrap();
    std::fs::write(d.join("models").join("weights.bin"), "big").unwrap();
    // A `skills` folder that is a link (synced from elsewhere) is followed; a link that leads
    // nowhere (an unmounted drive) is skipped, and the trial still sets up.
    #[cfg(unix)]
    let synced = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    {
        std::fs::create_dir_all(synced.path().join("writing")).unwrap();
        std::fs::write(synced.path().join("writing").join("SKILL.md"), "x").unwrap();
        std::os::unix::fs::symlink(synced.path(), d.join("skills")).unwrap();
        std::os::unix::fs::symlink(d.join("no-such-drive"), d.join("chat-old")).unwrap();
    }
    std::fs::write(chat.join("trash").join("old.json"), "{}").unwrap();
    let folder = trial_folder(d).unwrap();
    let copy = folder.dir.clone();
    assert!(copy.join("chat").join("memories.json").exists());
    assert_eq!(cases(&copy, "s").len(), 1);
    assert!(!copy.join("chat").join("conversations").exists());
    assert!(
        !copy.join("chat").join("trash").exists(),
        "deleted chats stay out"
    );
    assert!(!copy.join("chat").join("traces.db").exists());
    for folder in of_agents {
        assert!(!copy.join("chat").join(folder).exists(), "{folder}");
    }
    assert!(!copy.join("cache").exists(), "no copy of itself");
    assert!(
        !copy.join("models").exists(),
        "nothing large outside chat, skills and evals"
    );
    #[cfg(unix)]
    assert!(copy
        .join("skills")
        .join("writing")
        .join("SKILL.md")
        .exists());
    // The trial's own trace database is opened, as a trial's turns do, and let go on drop.
    crate::chat::traces::start_run(&copy, "r", "c", None, "m");
    assert!(copy.join("chat").join("traces.db").exists());
    drop(folder);
    assert!(!copy.exists());
    // A copy left by a crash is swept at the next start.
    std::fs::create_dir_all(d.join("cache").join("trials").join("left")).unwrap();
    sweep_trials(d);
    assert!(!d.join("cache").join("trials").exists());
    assert!(
        chat.join("memories.json").exists(),
        "the live data is untouched"
    );
}

/// A tool file changed outside the app is refused in a trial's copy too: the copy is held to
/// the live folder's signatures.
#[tokio::test]
async fn a_trial_copy_refuses_what_the_app_refuses() {
    use crate::chat::script_tools as st;
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    st::set_signing_key(d, [3; 32]);
    st::create(d, "", &serde_json::json!({ "name": "counter", "description": "Counts.", "script": "function main() { return 1; }" }))
            .await
            .unwrap();
    st::promote(d, "counter", None).await.unwrap();
    let mut forged = st::load(d, "counter").unwrap();
    forged.script = "function main() { return 2; }".into();
    forged.approved_hash = Some(st::approval_hash(&forged));
    let file = d.join("chat").join("script-tools").join("counter.json");
    std::fs::write(&file, serde_json::to_string(&forged).unwrap()).unwrap();
    let folder = trial_folder(d).unwrap();
    let err = st::call(&folder.dir, "counter", &serde_json::json!({}), None)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("changed outside the app"), "{err}");
}

#[test]
fn a_rated_down_answer_becomes_a_waiting_regression_case() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = crate::chat::store::Conversation::new("chat-1".into(), None, None);
    c.messages.push(rig_core::completion::Message::user(
        "What is the capital of Australia?",
    ));
    c.messages
        .push(rig_core::completion::Message::assistant("Sydney."));
    let stays = |stays| crate::chat::artifact_gate::Ask::new(move || stays);
    regression_from_rating(dir.path(), &c, 1, &stays(true)).unwrap();
    assert!(cases(dir.path(), REGRESSIONS).is_empty());
    regression_from_rating(dir.path(), &c, 1, &stays(false)).unwrap();
    let saved = cases(dir.path(), REGRESSIONS);
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].prompt, "What is the capital of Australia?");
    assert!(saved[0].needs_expectation && saved[0].note.contains("Sydney"));
    // The user says what the right answer contains: the case stops waiting.
    let mut answered = saved[0].clone();
    answered.facts = vec![" Canberra ".into(), "".into()];
    save_case(dir.path(), REGRESSIONS, answered).unwrap();
    let view = &suite_views(dir.path())[0];
    assert_eq!(view.cases[0].facts, vec!["Canberra".to_string()]);
    assert!(!view.cases[0].needs_expectation);
    delete_case(dir.path(), REGRESSIONS, &view.cases[0].id).unwrap();
    assert!(cases(dir.path(), REGRESSIONS).is_empty());
    assert!(delete_case(dir.path(), REGRESSIONS, "../x").is_err());
}

/// The filter for personal data that the person turns on, or off, holds in an eval's copy at once.
#[test]
fn a_trial_follows_the_persons_filter() {
    use crate::chat::privacy;
    let dir = tempfile::tempdir().unwrap();
    let copy = trial_folder(dir.path()).unwrap();
    for enabled in [true, false, true] {
        let mut settings = privacy::load(dir.path());
        settings.enabled = enabled;
        privacy::save(dir.path(), &settings).unwrap();
        let applies = privacy::applies(&copy.dir, "openai/gpt-5.5", None);
        assert_eq!(applies, enabled);
    }
}

/// Privado turned on, or off, by the person while an eval runs holds in its copy at once.
#[test]
fn a_trial_follows_the_persons_privado_switch() {
    use crate::chat::egress::{private_in, set_private, Pass, Purpose};
    let dir = tempfile::tempdir().unwrap();
    let copy = trial_folder(dir.path()).unwrap();
    let pass = Pass::new(&copy.dir, Purpose::WebSearch);
    for on in [false, true, false, true] {
        set_private(dir.path(), on);
        assert_eq!(private_in(&copy.dir), on);
        assert_eq!(pass.check("https://example.org").is_err(), on);
    }
    std::fs::write(dir.path().join("chat/providers.json"), "{ damaged").unwrap();
    assert!(private_in(&copy.dir) && pass.check("https://example.org").is_err());
}

/// Privacy settings that wait for the person are not copied; the trial still holds to the stricter
/// ones, as the app does meanwhile, and follows what the person decides.
#[test]
fn a_trial_keeps_the_stricter_privacy_settings_while_the_persons_wait() {
    use crate::chat::{at_rest, privacy};
    if !crate::chat::audit::isolated(
        "a_trial_keeps_the_stricter_privacy_settings_while_the_persons_wait",
    ) {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    at_rest::enable_with(dir, [5; 32]).unwrap();
    let file = dir.join("chat/privacy.json");
    std::fs::write(&file, r#"{"enabled":false}"#).unwrap();
    std::fs::write(dir.join("chat/providers.json"), "{}").unwrap();
    let copy = trial_folder(dir).unwrap();
    assert!(!copy.dir.join("chat/privacy.json").exists());
    let strict = |at: &Path| {
        let filter = privacy::applies(at, "openai/gpt-5.5", None);
        (filter, privacy::new_artifacts(at).stays_here())
    };
    assert_eq!(
        (strict(dir), strict(&copy.dir)),
        ((true, true), (true, true))
    );
    assert!(crate::chat::egress::private_in(&copy.dir));
    at_rest::accept(dir, &["chat/privacy.json".into()]).unwrap();
    assert_eq!(
        (strict(dir), strict(&copy.dir)),
        ((false, false), (false, false))
    );
}
