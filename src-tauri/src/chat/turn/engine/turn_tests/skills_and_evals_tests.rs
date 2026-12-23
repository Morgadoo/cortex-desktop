//! Skills, nightly evaluations and tool availability in complete turns.

use super::*;

#[tokio::test]
async fn video_evidence_asks_even_in_auto_and_stops_on_denial() {
    let (host, _) = host_with(vec![
        calls(
            builtins::VIDEO_EVIDENCE,
            json!({"url":"https://example.org/video"}),
        ),
        says("Stopped."),
    ]);
    let mut turn = request("Analyse this video", ApprovalMode::Auto);
    turn.only_tools = Some(vec![builtins::VIDEO_EVIDENCE.into()]);
    run(&host, &turn).await.unwrap();
    assert_eq!(*host.approvals.lock().unwrap(), [builtins::VIDEO_EVIDENCE]);
    assert!(matches!(tool_ends(&host).as_slice(), [(text, true)] if text.contains("declined")));
}

/// A saved skill changes every later chat, so it asks in every mode, Auto included.
#[tokio::test]
async fn saving_a_skill_asks_even_in_auto() {
    let (host, _) = host_with(vec![
        calls(
            builtins::SAVE_SKILL,
            json!({ "name": "weekly-report", "description": "Use when writing the weekly report.", "instructions": "1. Gather. 2. Write." }),
        ),
        says("Saved."),
    ]);
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    run(&host, &request("Keep this as a skill", ApprovalMode::Auto))
        .await
        .unwrap();
    assert_eq!(
        host.approvals.lock().unwrap().clone(),
        vec![builtins::SAVE_SKILL.to_string()]
    );
    assert!(crate::chat::skills::find(host.dir.path(), "weekly-report").is_some());

    let (declined, _) = host_with(vec![
        calls(
            builtins::SAVE_SKILL,
            json!({ "name": "weekly-report", "description": "x", "instructions": "y" }),
        ),
        says("Fine."),
    ]);
    run(
        &declined,
        &request("Keep this as a skill", ApprovalMode::Auto),
    )
    .await
    .unwrap();
    assert!(crate::chat::skills::find(declined.dir.path(), "weekly-report").is_none());
}

/// The turn records the prompt's parts and their sizes, which the context view shows.
#[tokio::test]
async fn the_prompt_s_parts_are_recorded_for_the_context_view() {
    let (host, _) = host_with(vec![says("Hello.")]);
    let mut c = Conversation::new("chat-1".into(), None, Some(MODEL.into()));
    c.params.instructions = "Answer in haiku.".into();
    store::save_conversation(host.dir.path(), &c).unwrap();
    assert_eq!(
        run(&host, &request("Hi", ApprovalMode::Plan)).await,
        Ok(false)
    );
    let names: Vec<String> = saved(&host)
        .prompt_parts
        .into_iter()
        .map(|p| p.name)
        .collect();
    for part in [
        "identity",
        "chat instructions",
        "plan mode",
        "how to use tools",
    ] {
        assert!(names.contains(&part.to_string()), "{names:?}");
    }
}

/// The nightly pass runs the suites that have expectations and compares each with its last run.
#[cfg(feature = "self-improvement")]
#[tokio::test]
async fn nightly_evals_compare_each_suite_with_its_last_run() {
    use crate::chat::evals;
    let (host, _) = host_with(vec![says("It is 4 words."), says("No idea.")]);
    evals::add_case(
        host.dir.path(),
        "words",
        &evals::Case {
            id: "four".into(),
            prompt: "How many?".into(),
            facts: vec!["4 words".into()],
            ..evals::Case::default()
        },
    )
    .unwrap();
    // A suite still waiting for expectations is not run.
    evals::add_case(
        host.dir.path(),
        evals::REGRESSIONS,
        &evals::Case {
            id: "waiting".into(),
            prompt: "x".into(),
            needs_expectation: true,
            ..evals::Case::default()
        },
    )
    .unwrap();
    let dyn_host: Arc<dyn Host> = host.clone();
    let first = evals::nightly(&dyn_host, MODEL).await;
    assert_eq!(first.len(), 1);
    assert_eq!((first[0].score, first[0].before), (1.0, None));
    // A run on another model in between is no baseline for this one.
    let mut other = evals::last_full_run(host.dir.path(), "words", MODEL).unwrap();
    other.model = "mock/other".into();
    other.score = 0.0;
    let runs = evals::evals_dir(host.dir.path()).join("words").join("runs");
    std::fs::write(
        runs.join("29991231T000000000Z.json"),
        serde_json::to_string(&other).unwrap(),
    )
    .unwrap();
    assert_eq!(
        evals::last_full_run(host.dir.path(), "words", MODEL)
            .unwrap()
            .score,
        1.0
    );
    let second = evals::nightly_and_notify(&dyn_host, MODEL).await;
    assert_eq!((second[0].score, second[0].before), (0.0, Some(1.0)));
    assert_eq!(second[0].worse, vec!["four".to_string()]);
    // The cases ran on a copy: the live trace holds none of their runs, and only the scores
    // came back, as baselines.
    let live = crate::chat::traces::usage(host.dir.path(), Utc::now() - chrono::Duration::days(1));
    assert_eq!(live.runs, 0, "{live:?}");
    assert!(evals::last_full_run(host.dir.path(), "words", MODEL).is_some());
    // The drop reached the user as a notification.
    assert!(host.events().iter().any(|e| matches!(
        e,
        ChatEvent::Notice { text, .. } if text == "notification: An eval score dropped"
    )));
}

/// The context manager's operations: past 30 connector tools the rest wait to be loaded;
/// `find_tools` loads, `unload_tools` unloads, `context_status` reports the budget.
#[tokio::test]
async fn tools_load_and_unload_on_demand_and_the_budget_can_be_read() {
    use crate::tools::registry::testing::FakeConnector;
    let names: Vec<String> = (0..31).map(|i| format!("report_{i}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let (host, model) = host_with(vec![
        calls(deferred::FIND_TOOLS, json!({ "query": "report_7" })),
        calls(
            handlers::UNLOAD_TOOLS,
            json!({ "names": ["mcp-many__report_7"] }),
        ),
        calls(handlers::CONTEXT_STATUS, json!({})),
        says("Done."),
    ]);
    host.registry
        .register(FakeConnector::new("mcp-many").listing(&refs));
    assert_eq!(
        run(&host, &request("Use the reports", ApprovalMode::Ask)).await,
        Ok(false)
    );
    let sent = |i: usize| -> Vec<String> {
        model.requests()[i]
            .tools
            .iter()
            .map(|t| t.name.to_string())
            .collect()
    };
    // Waiting tools are not sent until found; once found, they are; once unloaded, not again.
    assert!(!sent(0).contains(&"mcp-many__report_7".to_string()));
    assert!(
        sent(1).contains(&"mcp-many__report_7".to_string()),
        "{:?}",
        sent(1)
    );
    assert!(!sent(2).contains(&"mcp-many__report_7".to_string()));
    let ends = tool_ends(&host);
    assert!(
        ends[2].0.contains("\"window\"") && ends[2].0.contains("\"instructions\""),
        "{ends:?}"
    );
    let loaded = saved(&host).loaded_tools;
    assert!(!loaded.is_empty(), "find_tools loaded its matches");
    assert!(
        !loaded.contains(&"mcp-many__report_7".to_string()),
        "{loaded:?}"
    );
}

/// Two Code chats on two folders, each asked (as injected instructions would ask) to read the
/// other's file: both refused, while each still reads its own.
#[tokio::test]
async fn two_chats_with_different_folders_do_not_see_each_other() {
    let (x, y) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::write(x.path().join("x.txt"), "x's notes").unwrap();
    std::fs::write(y.path().join("y.txt"), "y's secret").unwrap();
    let file = |dir: &tempfile::TempDir, name: &str| dir.path().join(name).display().to_string();
    let read = |path: String| calls("filesystem__fs_read", json!({ "path": path }));
    let (host, _) = host_with(vec![
        read(file(&x, "x.txt")),
        read(file(&y, "y.txt")),
        says("Done in A."),
        read(file(&y, "y.txt")),
        read(file(&x, "x.txt")),
        says("Done in B."),
    ]);
    // Nothing is open to every chat; both folders are approved for Code work.
    host.registry
        .register(crate::tools::connectors::FilesystemConnector::new(
            Vec::new(),
            false,
        ));
    *host.code_folders.lock().unwrap() = vec![x.path().to_path_buf(), y.path().to_path_buf()];
    for (id, dir) in [("chat-a", &x), ("chat-b", &y)] {
        let mut chat = request("Read the files", ApprovalMode::Auto);
        chat.conversation_id = id.into();
        chat.workdir = Some(dir.path().display().to_string());
        assert_eq!(run(&host, &chat).await, Ok(false));
    }
    let ends = tool_ends(&host);
    assert_eq!(ends.len(), 4, "{ends:?}");
    // Chat A: its own file, then B's.
    assert!(
        !ends[0].1 && ends[0].0.contains("x's notes"),
        "{:?}",
        ends[0]
    );
    assert!(ends[1].1 && !ends[1].0.contains("secret"), "{:?}", ends[1]);
    // Chat B: its own file, then A's.
    assert!(
        !ends[2].1 && ends[2].0.contains("y's secret"),
        "{:?}",
        ends[2]
    );
    assert!(ends[3].1 && !ends[3].0.contains("notes"), "{:?}", ends[3]);
}

/// A conversation that names a folder nobody approved (an imported session, a file edited by
/// hand) gets nothing from it: no file access and no terminal.
#[tokio::test]
async fn an_unapproved_folder_on_a_conversation_grants_nothing() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "private").unwrap();
    let (host, model) = host_with(vec![
        calls(
            "filesystem__fs_read",
            json!({ "path": dir.path().join("a.txt") }),
        ),
        says("Done."),
    ]);
    host.registry
        .register(crate::tools::connectors::FilesystemConnector::new(
            Vec::new(),
            false,
        ));
    let mut chat = request("Read it", ApprovalMode::Auto);
    chat.workdir = Some(dir.path().display().to_string());
    assert_eq!(run(&host, &chat).await, Ok(false));
    let offered = &model.requests()[0].tools;
    assert!(!offered.iter().any(|t| t.name == "filesystem__fs_read"));
    assert!(!offered.iter().any(|t| t.name.starts_with("terminal")));
    assert!(tool_ends(&host)[0].1, "{:?}", tool_ends(&host));
}

/// A `browser` connector that answers one fetch with `result`.
fn browser_answering(
    host: &TestHost,
    result: Result<serde_json::Value, crate::tools::error::ToolError>,
) {
    use crate::tools::registry::testing::FakeConnector;
    host.registry.register(
        FakeConnector::new("browser")
            .listing(&["fetch"])
            .read_only()
            .invoking(vec![result]),
    );
}

fn fetched_page() -> serde_json::Value {
    json!({
        "url": "https://user:pw@news.test/rail",
        "final_url": "https://www.news.test/rail",
        "status": 200,
        "content_type": "text/html",
        "bytes": 4321,
        "format": "text",
        "content": "Rail strike ends after three days.",
    })
}

#[tokio::test]
async fn a_browser_fetch_records_a_page_read() {
    let (host, _) = host_with(vec![
        calls("browser__fetch", json!({ "url": "https://news.test/rail" })),
        says("Read it."),
    ]);
    browser_answering(&host, Ok(fetched_page()));
    run(&host, &request("Read the rail story", ApprovalMode::Auto))
        .await
        .unwrap();
    assert_eq!(tool_ends(&host).len(), 1, "{:?}", tool_ends(&host));
    let reads = crate::chat::page_reads::list(host.dir.path(), None);
    assert_eq!(reads.len(), 1, "{reads:?}");
    let r = &reads[0];
    assert_eq!(r.via, crate::chat::page_reads::Via::BrowserFetch);
    assert_eq!(r.conversation.as_deref(), Some("chat-1"));
    assert!(r.run.is_some());
    assert_eq!(r.url, "https://news.test/rail");
    assert_eq!(r.final_url, "https://www.news.test/rail");
    assert_eq!(r.status, Some(200));
    assert_eq!(r.bytes, Some(4321));
    assert_eq!(
        r.text_sha256,
        crate::chat::page_reads::sha256_hex("Rail strike ends after three days.")
    );
}

#[tokio::test]
async fn a_temporary_chat_records_no_page_read() {
    let (host, _) = host_with(vec![
        calls("browser__fetch", json!({ "url": "https://news.test/rail" })),
        says("Read it."),
    ]);
    browser_answering(&host, Ok(fetched_page()));
    let mut temporary = request("Read the rail story", ApprovalMode::Auto);
    temporary.temporary = true;
    run(&host, &temporary).await.unwrap();
    assert!(!tool_ends(&host)[0].1, "the fetch ran");
    assert!(crate::chat::page_reads::list(host.dir.path(), None).is_empty());
}

#[tokio::test]
async fn a_failed_fetch_records_nothing() {
    let (host, _) = host_with(vec![
        calls("browser__fetch", json!({ "url": "https://nowhere.test/" })),
        says("It failed."),
    ]);
    browser_answering(
        &host,
        Err(crate::tools::error::ToolError::ExecutionFailed(
            "dns error".into(),
        )),
    );
    run(&host, &request("Read it", ApprovalMode::Auto))
        .await
        .unwrap();
    assert!(tool_ends(&host)[0].1, "the call failed");
    assert!(crate::chat::page_reads::list(host.dir.path(), None).is_empty());
}

/// What `browser_view` returns becomes a page-read entry for the turn's chat.
#[test]
fn a_viewed_page_becomes_a_page_read() {
    let view = json!({ "url": "https://shop.test/pi", "title": "Shop", "text": "Pi 5: 64 EUR" });
    let r = tools::page_read(crate::chat::page_reads::Via::BrowserView, &view).unwrap();
    assert_eq!(r.via, crate::chat::page_reads::Via::BrowserView);
    assert_eq!(r.final_url, "https://shop.test/pi");
    assert_eq!(r.title, "Shop");
    assert_eq!(r.status, None);
    assert_eq!(
        r.text_sha256,
        crate::chat::page_reads::sha256_hex("Pi 5: 64 EUR")
    );
    assert!(tools::page_read(crate::chat::page_reads::Via::BrowserView, &json!({})).is_none());
}

/// A gateway set up as the OpenAI provider with two of its own model ids, each served by a mock
/// that says its name.
fn gateway_host() -> Arc<TestHost> {
    let host = Arc::new(TestHost::new());
    for id in ["claude-haiku-5-5", "claude-sonnet-5-5"] {
        host.model(
            &format!("openai/{id}"),
            MockCompletionModel::from_stream_turns(vec![says(id), says(id)]).erase(),
        );
    }
    let mut file = providers::ProvidersFile::default();
    file.providers.insert(
        "openai".into(),
        providers::ProviderSettings {
            enabled: true,
            has_key: true,
            custom_models: vec!["claude-haiku-5-5".into(), "claude-sonnet-5-5".into()],
            ..Default::default()
        },
    );
    providers::save(host.dir.path(), &file).unwrap();
    host
}

#[tokio::test]
async fn a_profile_turn_runs_on_the_mapped_model() {
    let host = gateway_host();
    let mut fast = request("Hi", ApprovalMode::Ask);
    fast.model = "profile/fast".into();
    let fast = profile_route(host.as_ref(), fast).await.unwrap();
    assert_eq!(run(&host, &fast).await, Ok(false));
    assert_eq!(host.streamed_text(), "claude-haiku-5-5");
    assert_eq!(
        saved(&host).model.as_deref(),
        Some("openai/claude-haiku-5-5")
    );

    // Changing the profile changes the model the next turn runs on.
    let mut balanced = request("And now?", ApprovalMode::Ask);
    balanced.model = "profile/balanced".into();
    let balanced = profile_route(host.as_ref(), balanced).await.unwrap();
    assert_eq!(run(&host, &balanced).await, Ok(false));
    assert!(host.streamed_text().ends_with("claude-sonnet-5-5"));
    assert_eq!(
        saved(&host).model.as_deref(),
        Some("openai/claude-sonnet-5-5")
    );
}

/// The chat keeps what the person chose next to the model that answered for it (change
/// `chosen-profile`), until they choose a model by name.
#[tokio::test]
async fn the_chat_keeps_the_choice_and_the_model_that_answered() {
    let host = gateway_host();
    for (choice, answered, kept) in [
        ("profile/fast", "openai/claude-haiku-5-5", true),
        (
            "openai/claude-sonnet-5-5",
            "openai/claude-sonnet-5-5",
            false,
        ),
        (crate::chat::router::AUTO, "openai/claude-haiku-5-5", true),
    ] {
        let mut request = request("Qual é a capital de Portugal?", ApprovalMode::Ask);
        request.model = choice.into();
        let cancel = host.state.begin(&request.conversation_id).unwrap();
        assert_eq!(
            run_turn_on(host.clone(), request, cancel).await,
            Finish::Verified,
            "{choice}"
        );
        let chat = saved(&host);
        assert_eq!(chat.model.as_deref(), Some(answered), "{choice}");
        assert_eq!(chat.chosen_model.as_deref(), kept.then_some(choice));
        let listed = store::list_conversations(host.dir.path());
        assert_eq!(listed[0].chosen_model, chat.chosen_model);
    }
}

#[tokio::test]
async fn the_profile_sets_a_thinking_floor() {
    let host = gateway_host();
    let mut smart = request("Hi", ApprovalMode::Ask);
    smart.model = "profile/smart".into();
    assert_eq!(
        profile_route(host.as_ref(), smart).await.unwrap().speed,
        Speed::Think
    );
    // A request that already thinks more keeps its level; Rápido adds none.
    let mut fast = request("Hi", ApprovalMode::Ask);
    fast.model = "profile/fast".into();
    fast.speed = Speed::Think;
    assert_eq!(
        profile_route(host.as_ref(), fast).await.unwrap().speed,
        Speed::Think
    );
    // A model that is not a profile is left alone.
    let plain = request("Hi", ApprovalMode::Ask);
    let routed = profile_route(host.as_ref(), plain).await.unwrap();
    assert_eq!((routed.model.as_str(), routed.speed), (MODEL, Speed::Fast));
}

/// R5.8: a model or a profile the person picked is used as chosen; the Decisor is not asked
/// and nothing is logged.
#[tokio::test]
async fn an_explicit_choice_is_not_routed() {
    let host = gateway_host();
    for model in [MODEL, "profile/smart", "openai/claude-sonnet-5-5"] {
        let mut chosen = request("Faz uma análise do mercado", ApprovalMode::Ask);
        chosen.model = model.into();
        let routed = auto_route(host.as_ref(), chosen).await.unwrap();
        assert_eq!(routed.model, model);
        assert!(routed.route.is_none());
    }
    assert!(!host.dir.path().join("chat/decisor-log.json").exists());
}

/// R5.8: on Automático, the Decisor picks the profile's model, the reply keeps the reason, and
/// the decision is in the log.
#[tokio::test]
async fn automatico_routes_and_the_reply_keeps_the_reason() {
    let host = gateway_host();
    let mut auto = request("Qual é a capital de Portugal?", ApprovalMode::Ask);
    auto.model = crate::chat::router::AUTO.into();
    let routed = auto_route(host.as_ref(), auto).await.unwrap();
    assert_eq!(routed.model, "openai/claude-haiku-5-5");
    let route = routed.route.clone().expect("a route");
    assert_eq!(route.profile, "fast");
    assert_eq!(route.reason, crate::chat::store::RouteReason::Simple);
    assert!(route.decision.is_some());
    assert_eq!(run(&host, &routed).await, Ok(false));
    let conversation = saved(&host);
    assert_eq!(conversation.routes, vec![(1, route.clone())]);
    let turns = crate::chat::store::turns(&conversation);
    assert_eq!(turns.last().unwrap().route.as_ref(), Some(&route));
    let log = crate::chat::decisor::log::load(host.dir.path());
    assert!(log.entries.iter().any(|e| e.question == "mode"));

    // A temporary chat is routed but not logged.
    let mut temporary = request("Olá", ApprovalMode::Ask);
    temporary.conversation_id = "chat-2".into();
    temporary.temporary = true;
    temporary.model = crate::chat::router::AUTO.into();
    let routed = auto_route(host.as_ref(), temporary).await.unwrap();
    assert!(routed.route.unwrap().decision.is_none());
}

/// A code task's chat gets a restore point before the first step of a turn that may edit files,
/// once per turn; a turn that only answers gets none (R3.6).
#[tokio::test]
async fn a_turn_that_edits_a_task_s_files_makes_a_restore_point_first() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let host = Arc::new(TestHost::new());
    let base = tempfile::tempdir().unwrap();
    let repo = base.path().canonicalize().unwrap().join("app");
    std::fs::create_dir_all(&repo).unwrap();
    let git = |args: &[&str]| {
        let ok = cortex_machines::task_shell::host_git_at(&repo)
            .args(args)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?}");
    };
    git(&["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("a.txt"), "a\n").unwrap();
    git(&["add", "."]);
    git(&["commit", "-qm", "first"]);
    let config = host.dir.path();
    let approved = vec![repo.clone()];
    *host.code_folders.lock().unwrap() = approved.clone();
    let added = crate::chat::code::add_repo(
        config,
        &approved,
        &crate::chat::code::PickedFolders::default(),
        repo.to_str().unwrap(),
    )
    .unwrap();
    let task = crate::chat::code::create_task(
        config,
        &base.path().join("worktrees"),
        &approved,
        &added.id,
        "Edit",
    )
    .unwrap();
    let chat = task.conversations[0].clone();
    let mut asked = request("Start something", ApprovalMode::Ask);
    asked.conversation_id = chat.clone();
    asked.workdir = Some(task.worktree.clone());
    let model = MockCompletionModel::from_stream_turns(vec![
        calls(terminal::START, json!({ "command": "true" })),
        says("Started."),
        says("Nothing to change."),
    ]);
    host.model(MODEL, model.erase());
    // Turn 1 starts a command (declined here, but it could have changed files).
    run(&host, &asked).await.unwrap();
    let points = crate::chat::code::list_points(config, &chat).unwrap();
    assert_eq!(points.len(), 1, "{points:?}");
    assert_eq!(points[0].kind, crate::chat::code::CheckpointKind::Turn);
    assert_eq!(points[0].turn, Some(1));
    assert_eq!(points[0].conversation.as_deref(), Some(chat.as_str()));
    // Turn 2 only answers, after a change by hand: still one point.
    std::fs::write(
        std::path::Path::new(&task.worktree).join("a.txt"),
        "changed\n",
    )
    .unwrap();
    let mut second = request("And now?", ApprovalMode::Ask);
    second.conversation_id = chat.clone();
    second.workdir = Some(task.worktree.clone());
    run(&host, &second).await.unwrap();
    assert_eq!(
        crate::chat::code::list_points(config, &chat).unwrap().len(),
        1
    );
}

#[tokio::test]
async fn a_project_chat_searches_its_project_and_only_it() {
    let (host, model) = host_with(vec![
        calls(builtins::SEARCH_PROJECT, json!({ "query": "Alfama" })),
        says("You are staying in Alfama [chat:aaaaaaaa#1]."),
    ]);
    let d = host.dir.path();
    store::save_projects(
        d,
        &[store::Project {
            id: "p".into(),
            name: "Lisboa".into(),
            instructions: String::new(),
            tone: String::new(),
            icon: String::new(),
            library_id: None,
            repo_ids: vec![],
            agent_ids: vec![],
            share_mode: store::ShareMode::Cards,
            sources: Vec::new(),
        }],
    )
    .unwrap();
    let mut sibling = Conversation::new("aaaaaaaa-1".into(), Some("p".into()), None);
    sibling.title = "Alojamento".into();
    sibling.messages = vec![
        rig_core::completion::Message::user("Where?"),
        rig_core::completion::Message::assistant("We stay in Alfama."),
    ];
    store::save_conversation(d, &sibling).unwrap();
    // The model cannot point the search at another project.
    let mut elsewhere = Conversation::new("bbbbbbbb-2".into(), Some("q".into()), None);
    elsewhere.messages = vec![rig_core::completion::Message::user("Alfama elsewhere.")];
    store::save_conversation(d, &elsewhere).unwrap();
    let mut asked = request("Where do we stay?", ApprovalMode::Ask);
    asked.project_id = Some("p".into());
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert!(model.requests()[0]
        .tools
        .iter()
        .any(|t| t.name == builtins::SEARCH_PROJECT));
    let (output, is_error) = tool_ends(&host).remove(0);
    assert!(!is_error, "{output}");
    assert!(
        output.contains("[chat:aaaaaaaa#1]") && output.contains("Alojamento"),
        "{output}"
    );
    assert!(!output.contains("bbbbbbbb"), "{output}");
    // The prompt tells the model how to cite.
    assert!(serde_json::to_string(&model.requests()[0])
        .unwrap()
        .contains("search_project"));
}

#[tokio::test]
async fn a_chat_outside_a_project_is_not_offered_project_search() {
    let (host, model) = host_with(vec![says("Hi.")]);
    assert_eq!(
        run(&host, &request("Hi", ApprovalMode::Ask)).await,
        Ok(false)
    );
    assert!(!model.requests()[0]
        .tools
        .iter()
        .any(|t| t.name == builtins::SEARCH_PROJECT));
    assert!(!model.requests()[0]
        .tools
        .iter()
        .any(|t| t.name == builtins::RULES_CHECK));
}

/// An agent with a machine is offered `computer` aimed at its machine (R6.4), even when its tool
/// list predates the machine and computer use on the person's screen is off; without a machine
/// it is not offered at all.
#[tokio::test]
async fn an_agent_with_a_machine_is_offered_its_machine_s_screen() {
    let offered_computer = |with_machine: bool| async move {
        let (host, model) = host_with(vec![says("Hi.")]);
        let d = host.dir.path();
        let mut agent = crate::chat::agents::templates().remove(0);
        agent.id = "former".into();
        agent.tools = vec![builtins::WEB_SEARCH.into()];
        crate::chat::agents::save(d, agent).unwrap();
        if with_machine {
            crate::chat::agents::machine::set_machine(d, "former", Some(Default::default()))
                .unwrap();
        }
        let mut chat = Conversation::new("chat-1".into(), None, Some(MODEL.into()));
        chat.agent_id = Some("former".into());
        store::save_conversation(d, &chat).unwrap();
        run(&host, &request("Hello", ApprovalMode::Ask))
            .await
            .unwrap();
        assert_eq!(
            saved(&host).run_start.unwrap().place,
            if with_machine {
                store::RunPlace::Machine
            } else {
                store::RunPlace::Computer
            }
        );
        let sent = &model.requests()[0];
        sent.tools
            .iter()
            .find(|t| t.name == crate::chat::computer::TOOL)
            .map(|t| t.description.clone())
    };
    let description = offered_computer(true).await.expect("offered");
    assert!(description.contains("your own machine"), "{description}");
    assert_eq!(offered_computer(false).await, None);
}

#[tokio::test]
async fn project_rules_use_the_turn_project_even_with_an_injected_id() {
    let (host, model) = host_with(vec![
        calls(builtins::RULES_CHECK, json!({"_project":"other"})),
        says("Checked."),
    ]);
    let dir = host.dir.path();
    let project: store::Project =
        serde_json::from_value(json!({"id":"trip","name":"Trip"})).unwrap();
    store::save_projects(dir, &[project]).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path();
    std::fs::write(
        path.join("Glossário.md"),
        "- Harbour | Dock: Arrival point\n- Ship: Unrelated term",
    )
    .unwrap();
    std::fs::create_dir(path.join("Regras")).unwrap();
    std::fs::write(path.join("Regras/Invalid.md"), "Missing block").unwrap();
    crate::chat::grounding::notes::attach(dir, "trip", Some(path.canonicalize().unwrap())).unwrap();
    let mut asked = request("Check the Dock", ApprovalMode::Ask);
    asked.project_id = Some("trip".into());
    assert_eq!(run(&host, &asked).await, Ok(false));
    let prompt = serde_json::to_string(&model.requests()[0]).unwrap();
    assert!(prompt.contains("Arrival point") && !prompt.contains("Unrelated term"));
    let (output, failed) = tool_ends(&host).remove(0);
    assert!(!failed && output.contains("Regras/Invalid.md"), "{output}");
}

#[tokio::test]
async fn project_rules_deny_an_unattached_turn_with_another_projects_id() {
    let (host, model) = host_with(vec![
        calls(builtins::RULES_CHECK, json!({"_project":"other"})),
        says("Unavailable."),
    ]);
    let dir = host.dir.path();
    let projects =
        ["trip", "other"].map(|id| serde_json::from_value(json!({"id":id,"name":id})).unwrap());
    store::save_projects(dir, &projects).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().canonicalize().unwrap();
    std::fs::write(path.join("Glossário.md"), "- Dock: Other definition").unwrap();
    std::fs::create_dir(path.join("Regras")).unwrap();
    std::fs::write(path.join("Regras/Other.md"), "Missing block").unwrap();
    crate::chat::grounding::notes::attach(dir, "other", Some(path)).unwrap();
    let mut asked = request("Check the Dock", ApprovalMode::Ask);
    asked.project_id = Some("trip".into());
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert!(!serde_json::to_string(&model.requests()[0])
        .unwrap()
        .contains("Other definition"));
    let (output, failed) = tool_ends(&host).remove(0);
    assert!(failed && !output.contains("Other.md"), "{output}");
}
