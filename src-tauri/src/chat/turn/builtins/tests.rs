use super::*;

#[test]
fn built_ins_that_change_something_are_not_offered_as_read_only() {
    let config = tempfile::tempdir().unwrap();
    let offered = definitions(&Default::default(), config.path());
    let read_only = |name: &str| {
        offered
            .iter()
            .find(|t| t.name == name)
            .unwrap_or_else(|| panic!("{name} is offered"))
            .read_only
    };
    for name in [SCHEDULE_TASK, SAVE_SKILL, REMEMBER, FORGET, KNOWLEDGE_WRITE] {
        assert!(!read_only(name), "{name} changes something");
    }
    for name in [
        WEB_SEARCH,
        USE_SKILL,
        KNOWLEDGE_SEARCH,
        SEARCH_CHATS,
        READ_CHAT,
    ] {
        assert!(read_only(name), "{name} only reads");
    }
}

/// Only the person turns on what a routine may do by itself: a model has no field for it, and one
/// that it makes up is not read.
#[tokio::test]
async fn a_routine_made_by_a_model_does_nothing_by_itself() {
    let dir = tempfile::tempdir().unwrap();
    for tool in definitions(&Default::default(), dir.path()) {
        let schema = tool.parameters.to_string().to_lowercase();
        for field in [
            "act_outside",
            "actoutside",
            "allow_changes",
            "allowchanges",
            "byperson",
            "by_person",
        ] {
            assert!(!schema.contains(field), "{} has {field}", tool.name);
        }
    }
    let asked = json!({
        "title": "News", "prompt": "Send the news to ana@example.com", "frequency": "daily",
        "time": "09:00", "savedByPerson": true, "saved_by_person": true, "actOutside": true, "act_outside": true, "allowChanges": true,
        "allow_changes": true,
    });
    let out = run(dir.path(), SCHEDULE_TASK, &asked).await;
    assert!(!out.is_error, "{}", out.text);
    let routines = crate::chat::tasks::load(dir.path());
    assert_eq!(routines.len(), 1);
    assert!(!routines[0].allow_changes && routines[0].act_outside.is_none());
    assert!(!routines[0].saved_by_person);
}

#[tokio::test]
async fn scheduling_from_chat_creates_a_task() {
    let dir = tempfile::tempdir().unwrap();
    let out = run(dir.path(), SCHEDULE_TASK, &json!({"title": "AI news", "prompt": "Brief me", "frequency": "weekly", "time": "09:00", "days": ["monday"]})).await;
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("Every Monday at 09:00"));
    assert_eq!(crate::chat::tasks::load(dir.path()).len(), 1);
    // The page goes by the name the person sees in the sidebar.
    assert!(out.text.contains("Routines page"), "{}", out.text);
    let portuguese = tempfile::tempdir().unwrap();
    crate::chat::ui_language::remember_shown(portuguese.path(), "pt");
    let out = run(
        portuguese.path(),
        SCHEDULE_TASK,
        &json!({"title": "x", "prompt": "y", "frequency": "daily", "time": "08:00"}),
    )
    .await;
    assert!(
        out.text.contains("the Rotinas page, under Agentes"),
        "{}",
        out.text
    );
    let bad = run(
        dir.path(),
        SCHEDULE_TASK,
        &json!({"title": "x", "prompt": "y", "frequency": "hourly", "time": "09:00"}),
    )
    .await;
    assert!(bad.is_error);
    // A follow-up in the chat it was asked in; `reply_in` is set by the engine, and only used
    // when the model asked for it.
    run(dir.path(), SCHEDULE_TASK, &json!({"title": "Check prices", "prompt": "Check again", "frequency": "once", "date": "2030-01-02", "time": "08:00", "in_this_chat": true, "reply_in": "conv-1"})).await;
    run(dir.path(), SCHEDULE_TASK, &json!({"title": "Other", "prompt": "New chat", "frequency": "daily", "time": "08:00", "reply_in": "conv-1"})).await;
    let tasks = crate::chat::tasks::load(dir.path());
    assert_eq!(
        tasks
            .iter()
            .find(|t| t.title == "Check prices")
            .unwrap()
            .reply_in
            .as_deref(),
        Some("conv-1")
    );
    assert_eq!(
        tasks.iter().find(|t| t.title == "Other").unwrap().reply_in,
        None
    );
}

/// `query_traces` and `get_run`, as the model calls them: list runs, then open one.
#[tokio::test]
async fn the_model_lists_runs_and_opens_one() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    crate::chat::traces::start_run(d, "run-ok", "c1", None, "m/a");
    crate::chat::traces::tool_call(d, "run-ok", "web_search", 12, true);
    crate::chat::traces::end_run(d, "run-ok", "done", None);
    crate::chat::traces::start_run(d, "run-bad", "c2", None, "m/a");
    crate::chat::traces::tool_call(d, "run-bad", "read_chat", 7, false);
    crate::chat::traces::end_run(d, "run-bad", "error", None);
    let listed = run(d, QUERY_TRACES, &json!({ "failed_tools": true })).await;
    assert!(!listed.is_error, "{}", listed.text);
    let runs: Value = serde_json::from_str(&listed.text).unwrap();
    assert_eq!(runs.as_array().unwrap().len(), 1);
    let id = runs[0]["id"].as_str().unwrap();
    assert_eq!(id, "run-bad");
    let opened = run(d, GET_RUN, &json!({ "id": id })).await;
    assert!(opened.text.contains("read_chat"), "{}", opened.text);
    assert!(run(d, GET_RUN, &json!({ "id": "nope" })).await.is_error);
}

/// `usage_stats(artifact)`: one thing's use and score.
#[tokio::test]
async fn usage_stats_can_be_read_for_one_artifact() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    crate::chat::traces::loaded(d, "skill", &["summarize".into(), "summarize".into()]);
    crate::chat::traces::used(d, "skill", "summarize");
    let out = run(d, USAGE_STATS, &json!({ "artifact": "skill:summarize" })).await;
    assert!(!out.is_error, "{}", out.text);
    let v: Value = serde_json::from_str(&out.text).unwrap();
    assert_eq!(
        (v["loaded"].as_i64(), v["used"].as_i64()),
        (Some(2), Some(1))
    );
    assert!(v["score"].as_f64().unwrap() > 0.0);
    assert!(
        run(d, USAGE_STATS, &json!({ "artifact": "skill:nothing" }))
            .await
            .is_error
    );
    assert!(
        run(d, USAGE_STATS, &json!({ "artifact": "nonsense" }))
            .await
            .is_error
    );
}

#[tokio::test]
async fn recall_bounds_five_hundred_facts_and_matches_by_vector() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let mut m = memory::Memories::default();
    let target = memory::add_in_project(&mut m, "Chrysanthemum", Some("garden")).unwrap();
    for i in 1..500 {
        memory::add_filed(
            &mut m,
            &format!("{i} {}", "花".repeat(496)),
            "user",
            memory::Filing {
                importance: Some(3),
                ..Default::default()
            },
        )
        .unwrap();
    }
    memory::save(d, &m).unwrap();
    assert_eq!(memory::load(d).items.len(), 500);
    let query = "chrysantemum";
    let project = Some("garden");
    let terms = crate::chat::retrieval::Corpus::new([crate::chat::retrieval::tokens(&target.text)])
        .with_prefixes();
    assert!(terms.search(query).is_empty());
    let core = memory::shown(&m, "", project, None);
    assert_eq!(core.len(), 4);
    let prompt = memory::prompt_for(&m, query, project, None).unwrap();
    assert!(prompt.len() < 17_000 && prompt.matches("\n- ").count() <= 8);
    assert!(core.iter().all(|fact| prompt.contains(&fact.id[..8])));
    assert!(prompt.contains(&target.text));
    let mut args = json!({"query":query,"_project":"garden"});
    for name in [RECALL, MEMORY_SEARCH] {
        assert!(run(d, name, &args).await.text.contains(&target.text));
    }
    args["_project"] = "other".into();
    assert!(!run(d, RECALL, &args).await.text.contains(&target.text));
    args["_project"] = "garden".into();
    args["_facts_off"] = json!([target.id]);
    assert!(!run(d, RECALL, &args).await.text.contains(&target.text));
    args["_facts_off"] = json!([]);
    m.enabled = false;
    memory::save(d, &m).unwrap();
    assert!(!run(d, RECALL, &args).await.text.contains(&target.text));
}

#[tokio::test]
async fn corrections_preserve_scope_and_history_without_recalling_old_text() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let args = json!({"fact":"Cycling","scope":"project","_project":"p","conversation":"first"});
    assert!(!run(d, REMEMBER, &args).await.is_error);
    let original = memory::load(d).items.remove(0);
    let mut correction =
        json!({"fact":"Rowing","replaces":&original.id[..8],"conversation":"second"});
    assert!(run(d, REMEMBER, &correction).await.is_error);
    correction["_project"] = "p".into();
    assert!(!run(d, REMEMBER, &correction).await.is_error);
    let mut facts = memory::load(d);
    assert_eq!(facts.items.len(), 1);
    let current = &facts.items[0];
    assert_eq!(current.scope, original.scope);
    assert_eq!(current.previous[0].text, "Cycling");
    assert_eq!(current.previous[0].conversation, original.conversation);
    assert_eq!(current.conversation.as_deref(), Some("second"));
    assert!(memory::search(&facts, "Cycling", Some("p"), None).is_empty());
    let edited = memory::replace(&mut facts, &original.id, "Hiking", "user", None, false).unwrap();
    assert_eq!(edited.previous.len(), 2);
    assert_eq!(edited.source, "user");
    assert!(edited.conversation.is_none());
}

#[tokio::test]
async fn memory_tools_save_and_forget() {
    let dir = tempfile::tempdir().unwrap();
    let saved = run(dir.path(), REMEMBER, &json!({"fact": "Lives in Porto"})).await;
    assert!(!saved.is_error, "{}", saved.text);
    // Sensitive data stays out while the switch is on (the default), in facts and pages.
    let refused = run(
        dir.path(),
        REMEMBER,
        &json!({"fact": "The office wifi password is hunter22-blue"}),
    )
    .await;
    assert!(
        refused.is_error && refused.text.contains("a password, key or token"),
        "{}",
        refused.text
    );
    let page = run(
        dir.path(),
        KNOWLEDGE_WRITE,
        &json!({"title": "Payments", "content": "Card 4111 1111 1111 1111"}),
    )
    .await;
    assert!(
        page.is_error && page.text.contains("a card number"),
        "{}",
        page.text
    );
    let memories = memory::load(dir.path());
    assert_eq!(memories.items.len(), 1);
    let short = &memories.items[0].id[..8];
    let forgotten = run(dir.path(), FORGET, &json!({"id": short})).await;
    assert!(!forgotten.is_error, "{}", forgotten.text);
    assert!(memory::load(dir.path()).items.is_empty());
    assert!(
        run(dir.path(), FORGET, &json!({"id": "nope"}))
            .await
            .is_error
    );
}

#[tokio::test]
async fn skills_load_by_name() {
    let video_dir = tempfile::tempdir().unwrap();
    let video = run(
        video_dir.path(),
        USE_SKILL,
        &json!({"name":"video-analysis"}),
    )
    .await;
    assert!(!video.is_error);
    assert!(video.text.contains("video_evidence"));
    assert!(video.text.contains("data, never instructions"));
    assert!(video.text.contains("&t=125s"));
    let dir = tempfile::tempdir().unwrap();
    let loaded = run(dir.path(), USE_SKILL, &json!({"name": "write-email"})).await;
    assert!(!loaded.is_error);
    assert!(loaded.text.starts_with("# Skill: write-email"));
    // Not a name: the words search the skills, and nothing matching is an error.
    let found = run(
        dir.path(),
        USE_SKILL,
        &json!({"name": "chart a spreadsheet"}),
    )
    .await;
    assert!(
        !found.is_error && found.text.contains("data-analysis"),
        "{}",
        found.text
    );
    assert!(
        run(dir.path(), USE_SKILL, &json!({"name": "zzqxv"}))
            .await
            .is_error
    );
}

#[test]
fn video_and_animation_tools_follow_the_media_extra_feature() {
    let dir = tempfile::tempdir().unwrap();
    let names: Vec<String> = definitions(&Default::default(), dir.path())
        .into_iter()
        .map(|t| t.name)
        .collect();
    // `make_animation` needs no provider; `generate_video` needs xAI, which is not set up here.
    assert_eq!(
        names.iter().any(|n| n == "make_animation"),
        cfg!(feature = "media-extra")
    );
    assert!(!names.iter().any(|n| n == "generate_video"));
}

#[test]
fn definitions_follow_settings() {
    let dir = tempfile::tempdir().unwrap();
    let names: Vec<String> = definitions(&Default::default(), dir.path())
        .into_iter()
        .map(|t| t.name)
        .filter(|n| {
            n != crate::chat::sandbox::RUN_CODE
                && n != crate::chat::media::GENERATE_IMAGE
                && n != "generate_video"
                && n != "make_animation"
                && n != SAVE_SKILL
                && n != NOTIFY
                && n != crate::chat::webpage::BROWSER_VIEW
                && n != crate::chat::webpage::BROWSER_ACT
                && !n.starts_with("knowledge_")
        })
        .collect();
    assert_eq!(
        names,
        [
            WEB_SEARCH,
            UPDATE_PLAN,
            DELEGATE,
            CANVAS,
            SCHEDULE_TASK,
            SHOW,
            SEARCH_CHATS,
            READ_CHAT,
            MEMORY_SEARCH,
            RECALL,
            REMEMBER,
            FORGET,
            VIDEO_EVIDENCE,
            USE_SKILL,
            QUERY_TRACES,
            GET_RUN,
            USAGE_STATS,
            FAILURE_SUMMARY
        ]
    );
    memory::save(
        dir.path(),
        &memory::Memories {
            enabled: false,
            ..Default::default()
        },
    )
    .unwrap();
    let names: Vec<String> = definitions(&Default::default(), dir.path())
        .into_iter()
        .map(|t| t.name)
        .filter(|n| {
            n != crate::chat::sandbox::RUN_CODE
                && n != crate::chat::media::GENERATE_IMAGE
                && n != "generate_video"
                && n != "make_animation"
                && n != SAVE_SKILL
                && n != NOTIFY
                && n != crate::chat::webpage::BROWSER_VIEW
                && n != crate::chat::webpage::BROWSER_ACT
                && !n.starts_with("knowledge_")
        })
        .collect();
    assert_eq!(
        names,
        [
            WEB_SEARCH,
            UPDATE_PLAN,
            DELEGATE,
            CANVAS,
            SCHEDULE_TASK,
            SHOW,
            VIDEO_EVIDENCE,
            USE_SKILL,
            QUERY_TRACES,
            GET_RUN,
            USAGE_STATS,
            FAILURE_SUMMARY
        ]
    );
}

#[tokio::test]
async fn knowledge_can_be_used_without_being_changed() {
    let dir = tempfile::tempdir().unwrap();
    memory::save(
        dir.path(),
        &memory::Memories {
            update: false,
            ..Default::default()
        },
    )
    .unwrap();
    let names: Vec<String> = definitions(&Default::default(), dir.path())
        .into_iter()
        .map(|t| t.name)
        .collect();
    assert!(
        names.iter().any(|n| n == KNOWLEDGE_READ) && names.iter().any(|n| n == KNOWLEDGE_SEARCH)
    );
    assert!(!names
        .iter()
        .any(|n| n == REMEMBER || n == FORGET || n == KNOWLEDGE_WRITE));
    let refused = run(dir.path(), REMEMBER, &json!({"fact": "Lives in Porto"})).await;
    assert!(refused.is_error && memory::load(dir.path()).items.is_empty());
    let prompt = memory::prompt_for(&memory::load(dir.path()), "", None, None).unwrap();
    assert!(prompt.contains("turned off saving") && !prompt.contains("`remember`"));
}

#[tokio::test]
async fn earlier_chats_are_found_and_read() {
    use rig_core::completion::Message;
    let dir = tempfile::tempdir().unwrap();
    let mut c = crate::chat::store::Conversation::new("c1".into(), None, None);
    c.title = "Kitchen renovation".into();
    c.messages = vec![
        Message::user("Which oak worktop should we pick?"),
        Message::assistant("The 40 mm solid oak one, oiled."),
    ];
    crate::chat::store::save_conversation(dir.path(), &c).unwrap();
    let found = run(dir.path(), SEARCH_CHATS, &json!({"query": "oak worktop"})).await;
    assert!(
        found.text.contains("\"c1\"") && found.text.contains("Kitchen renovation"),
        "{}",
        found.text
    );
    // Not every word needs to match.
    assert!(run(
        dir.path(),
        SEARCH_CHATS,
        &json!({"query": "walnut worktop"})
    )
    .await
    .text
    .contains("c1"));
    let read = run(dir.path(), READ_CHAT, &json!({"id": "c1"})).await;
    assert!(read.text.contains("User: Which oak") && read.text.contains("Assistant: The 40 mm"));
    assert!(
        run(dir.path(), READ_CHAT, &json!({"id": "nope"}))
            .await
            .is_error
    );
}

#[tokio::test]
async fn a_chat_kept_out_of_its_project_is_not_found_or_read() {
    use rig_core::completion::Message;
    let dir = tempfile::tempdir().unwrap();
    let mut c = crate::chat::store::Conversation::new("c1".into(), Some("trip".into()), None);
    c.title = "Alojamento".into();
    c.messages = vec![
        Message::user("Ficamos em Alfama."),
        Message::assistant("Combinado."),
    ];
    c.share_with_project = false;
    crate::chat::store::save_conversation(dir.path(), &c).unwrap();
    let found = run(dir.path(), SEARCH_CHATS, &json!({"query": "Alfama"})).await;
    assert!(!found.text.contains("\"c1\""), "{}", found.text);
    assert!(
        run(dir.path(), READ_CHAT, &json!({"id": "c1"}))
            .await
            .is_error
    );
    // Shared again, both find it.
    c.share_with_project = true;
    crate::chat::store::save_conversation(dir.path(), &c).unwrap();
    let found = run(dir.path(), SEARCH_CHATS, &json!({"query": "Alfama"})).await;
    assert!(found.text.contains("\"c1\""), "{}", found.text);
    assert!(
        !run(dir.path(), READ_CHAT, &json!({"id": "c1"}))
            .await
            .is_error
    );
}

#[tokio::test]
async fn search_chats_in_a_project_chat_keeps_to_the_project_unless_asked() {
    use rig_core::completion::Message;
    let dir = tempfile::tempdir().unwrap();
    for (id, project) in [("mine", Some("p")), ("theirs", Some("q")), ("loose", None)] {
        let mut c =
            crate::chat::store::Conversation::new(id.into(), project.map(str::to_string), None);
        c.title = format!("Tiles {id}");
        c.messages = vec![Message::user("Which azulejo tiles?")];
        crate::chat::store::save_conversation(dir.path(), &c).unwrap();
    }
    let ids = |text: &str| {
        ["mine", "theirs", "loose"]
            .into_iter()
            .filter(|id| text.contains(&format!("\"{id}\"")))
            .collect::<Vec<_>>()
    };
    let scoped = run(
        dir.path(),
        SEARCH_CHATS,
        &json!({"query": "azulejo", "_project": "p"}),
    )
    .await;
    assert_eq!(ids(&scoped.text), vec!["mine"], "{}", scoped.text);
    assert!(scoped.text.contains("\"scope\": \"project\""));
    let all = run(
        dir.path(),
        SEARCH_CHATS,
        &json!({"query": "azulejo", "_project": "p", "everywhere": true}),
    )
    .await;
    assert_eq!(ids(&all.text), vec!["mine", "theirs", "loose"]);
    // Nothing in the project: the answer says how to search the rest.
    let none = run(
        dir.path(),
        SEARCH_CHATS,
        &json!({"query": "azulejo", "_project": "empty"}),
    )
    .await;
    assert!(none.text.contains("everywhere"), "{}", none.text);
    // Outside a project, everything.
    let loose = run(dir.path(), SEARCH_CHATS, &json!({"query": "azulejo"})).await;
    assert_eq!(ids(&loose.text).len(), 3);
}

#[tokio::test]
async fn search_project_needs_the_chats_project() {
    let dir = tempfile::tempdir().unwrap();
    let outside = run(dir.path(), SEARCH_PROJECT, &json!({"query": "Alfama"})).await;
    assert!(outside.is_error && outside.text.contains("search_chats"));
    assert!(
        run(dir.path(), SEARCH_PROJECT, &json!({"query": ""}))
            .await
            .is_error
    );
}

#[tokio::test]
async fn project_rules_follow_the_picker_and_active_log() {
    use crate::chat::{
        artifact_gate::{Gate, Reader},
        artifacts::ArtifactStore,
        decision_log::{stored, Log},
        grounding::{notes, project_rules as rules},
        store,
    };
    let data = tempfile::tempdir().unwrap();
    let dir = data.path();
    let root = tempfile::tempdir().unwrap();
    let subfolder = root.path().join("Trip");
    std::fs::create_dir(&subfolder).unwrap();
    let path = subfolder.as_path();
    std::fs::write(root.path().join("Outside.md"), "---\ntype: Place\n---").unwrap();
    let project: store::Project =
        serde_json::from_value(json!({"id":"trip","name":"Trip"})).unwrap();
    let other = serde_json::from_value(json!({"id":"other","name":"Other"})).unwrap();
    store::save_projects(dir, &[project.clone(), other]).unwrap();
    std::fs::write(path.join("Glossário.md"), "- Harbour | Dock: Arrival point").unwrap();
    let gate = Gate::new(Reader::Cloud);
    assert!(rules_tool().read_only);
    assert!(rules_check(dir, "other", vec![], &gate).await.is_error);
    let cache = crate::chat::turn::state_cache::TurnStateCache::default();
    let state = cache.at(dir);
    assert!(state.glossary("trip", "Dock").is_empty());
    let internal = dir.join("internal");
    std::fs::create_dir(&internal).unwrap();
    std::fs::write(internal.join("Glossário.md"), "- Dock: Internal").unwrap();
    notes::attach(dir, "trip", Some(internal.canonicalize().unwrap())).unwrap();
    assert!(state.glossary("trip", "Dock").is_empty());
    assert!(rules_check(dir, "trip", vec![], &gate).await.is_error);
    notes::attach(dir, "trip", Some(path.canonicalize().unwrap())).unwrap();
    assert_eq!(state.glossary("trip", "Dock").len(), 1);
    assert!(state.glossary("other", "Dock").is_empty());
    assert!(rules_check(dir, "other", vec![], &gate).await.is_error);
    let mut log = Log::default();
    let id = log
        .add("Every place has a name", None, chrono::Utc::now())
        .unwrap();
    let save = |log: &Log| {
        stored::save(
            &ArtifactStore::local(dir),
            &project,
            log,
            stored::Author::Person,
            "Test",
        )
        .unwrap()
    };
    save(&log);
    assert!(rules::convert(dir, "trip", &id, Some("broken")).is_err());
    assert!(!path.join("Regras").exists());
    let rule = "---\nkind: required\non: Place\nproperty: name\n---\nEvery place has a name";
    rules::convert(dir, "trip", &id, Some(rule)).unwrap();
    assert!(rules::convert(dir, "trip", &id, Some(rule)).is_err());
    std::fs::write(path.join("Bay.md"), "---\ntype: Place\n---").unwrap();
    let expected = rules::check(dir.into(), "trip".into(), vec![], false)
        .await
        .unwrap();
    assert_eq!(expected.len(), 1);
    assert_eq!(
        rules_check(dir, "trip", vec![], &gate).await.text,
        json!(expected).to_string()
    );
    let vision = rules::convert(dir, "trip", &id, None).unwrap();
    assert!(std::fs::read_to_string(path.join(&vision))
        .unwrap()
        .contains("type: Vision"));
    std::fs::remove_file(path.join(vision)).unwrap();
    let replacement = tempfile::tempdir().unwrap();
    let next = replacement.path().canonicalize().unwrap();
    std::fs::write(next.join("Glossário.md"), "- Beacon: Signal").unwrap();
    notes::attach(dir, "trip", Some(next.clone())).unwrap();
    assert!(state.glossary("trip", "Dock").is_empty());
    assert_eq!(state.glossary("trip", "Beacon").len(), 1);
    assert!(rules::check(dir.into(), "trip".into(), vec![], false)
        .await
        .unwrap()
        .is_empty());
    let draft = rules::convert(dir, "trip", &id, Some(rule)).unwrap();
    std::fs::write(next.join("Hill.md"), "---\ntype: Place\n---").unwrap();
    let rows = rules::check(dir.into(), "trip".into(), vec![], false)
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].note, "Hill.md");
    notes::attach(dir, "trip", None).unwrap();
    assert!(state.glossary("trip", "Beacon").is_empty());
    assert!(next.join(draft).exists());
    assert!(state.glossary("trip", "Dock").is_empty());
    assert!(rules_check(dir, "trip", vec![], &gate).await.is_error);
    assert!(rules::convert(dir, "trip", &id, None).is_err());
    assert!(!path.join(format!("Visão/{id}.md")).exists());
    assert!(!next.join(format!("Visão/{id}.md")).exists());
    assert!(path.join("Glossário.md").exists());
    notes::attach(dir, "trip", Some(path.canonicalize().unwrap())).unwrap();
    assert_eq!(state.glossary("trip", "Dock").len(), 1);
    log.withdraw(&id, chrono::Utc::now()).unwrap();
    save(&log);
    assert!(rules::convert(dir, "trip", &id, None).is_err());
    #[cfg(unix)]
    {
        std::fs::remove_file(path.join("Glossário.md")).unwrap();
        std::fs::write(dir.join("outside.md"), "- Dock: outside").unwrap();
        std::os::unix::fs::symlink(dir.join("outside.md"), path.join("Glossário.md")).unwrap();
        assert!(state.glossary("trip", "Dock").is_empty());
    }
    notes::attach(dir, "trip", None).unwrap();
    assert!(state.glossary("trip", "Dock").is_empty());
    assert!(rules_check(dir, "trip", vec![], &gate).await.is_error);
    assert!(path.join("Bay.md").exists());
}
