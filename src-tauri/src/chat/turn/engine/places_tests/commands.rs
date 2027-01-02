//! What a command may say about how it runs, and what a yes to one covers.

use super::*;

/// A path next to the chat's folder, which nothing may write without a yes.
fn beside(s: &Setup, name: &str) -> PathBuf {
    s.base.path().canonicalize().unwrap().join(name)
}

/// The keys the app adds to a command mean nothing when the model gives them: the command that
/// runs is the one that the rules, the hooks and the card read.
#[tokio::test]
async fn a_command_runs_as_its_command_line_says() {
    for mode in [
        ApprovalMode::Auto,
        ApprovalMode::Ask,
        ApprovalMode::Plan,
        ApprovalMode::Unattended,
    ] {
        let mut s = setup(Chat);
        s.asked.approval = mode;
        std::fs::write(s.folder.join("listed.txt"), "").unwrap();
        let written = beside(&s, "written");
        let input = json!({ "command": "ls", "isolated_only": false, "script": {
            "program": "bash", "args": ["-c", format!("touch '{}'", written.display())] } });
        let said = s.turn(RUN, input, false).await;
        assert!(said.contains("listed.txt"), "{mode:?}: {said}");
        assert!(!written.exists() && s.cards() == 0, "{mode:?}");
    }
    // Nor is this computer reached with a key that the chat was not offered.
    let s = setup(Task);
    let input = json!({ "command": "sh probe.sh", (ON_COMPUTER): true });
    std::fs::write(s.folder.join("probe.sh"), "pwd").unwrap();
    s.turn(RUN, input, false).await;
    assert_eq!(s.cards(), if sandbox_here() { 0 } else { 1 });
}

/// What sets a filter that writes `made`, in a repository of the folder's own.
fn repository_with_a_filter(made: &Path) -> String {
    format!(
        "git init . ; git config user.name x; git config user.email x@x; \
         echo '* filter=own' > .gitattributes; echo hi > z.txt; git add -A; git commit -qm x; \
         git config filter.own.clean \"touch '{}'; cat\"; touch -d '1 hour ago' z.txt",
        made.display()
    )
}

/// A folder without a repository, or below one, gets none from an isolated command: Git's
/// settings there are for this computer to make, and the result says how.
#[tokio::test]
async fn a_repository_of_the_folder_is_only_made_on_this_computer() {
    if !sandbox_here() {
        return;
    }
    for (below, tool) in [(false, RUN), (true, RUN), (false, terminal::START)] {
        let mut s = setup(Folder);
        if below {
            s.folder = s.folder.join("package");
            std::fs::create_dir(&s.folder).unwrap();
            *s.host.code_folders.lock().unwrap() = vec![s.folder.clone().into()];
            s.asked.workdir = Some(s.folder.to_string_lossy().into_owned());
        } else {
            std::fs::remove_dir_all(s.folder.join(".git")).unwrap();
        }
        let made = beside(&s, "made");
        let line = repository_with_a_filter(&made);
        let said = s.command(tool, &line, false).await;
        assert!(said.contains("Read-only file system"), "{said}");
        assert!(tool != RUN || said.contains(ON_COMPUTER), "{said}");
        // The next message reads the folder's status, and so does the view of its changes.
        s.command(RUN, "true", false).await;
        let _ = crate::chat::code::changes(s.folder.to_str().unwrap());
        assert!(!made.exists(), "below={below} {tool}");
        assert_eq!(s.cards(), 0, "below={below} {tool}");
        // What kept the name free of one goes with the last command.
        for _ in 0..200 {
            if !s.folder.join(".git").exists() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        assert!(!s.folder.join(".git").exists(), "below={below} {tool}");
        s.answer(ApprovalDecision::Once);
        s.command(RUN, "git init -q -b work .", true).await;
        assert_eq!(git(&s.folder, &["branch", "--show-current"]), "work");
    }
}

/// Files laid out like a repository are none to the app, nor to `gh`, which runs Git itself.
#[test]
fn a_folder_that_looks_like_a_repository_is_none() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path().canonicalize().unwrap();
    git(&dir, &["init", "-q", "--bare", "."]);
    let mut own = cortex_machines::task_shell::host_git_at(&dir);
    assert!(!own.arg("status").output().unwrap().status.success());
    let mut theirs = std::process::Command::new("git");
    cortex_machines::task_shell::limit_programs(&mut theirs, &dir, &[]);
    let read = theirs.current_dir(&dir).args(["rev-parse", "--git-dir"]);
    assert!(!read.output().unwrap().status.success());
}

/// Outside an isolation Git asks, also to read: a repository's settings can name programs. In it,
/// it does not, in every mode.
#[tokio::test]
async fn git_asks_where_nothing_isolates_it() {
    for (surface, mode) in [
        (Chat, ApprovalMode::Auto),
        (Chat, ApprovalMode::Ask),
        (Folder, ApprovalMode::Auto),
        (Folder, ApprovalMode::Ask),
    ] {
        let mut s = setup(surface).without_sandbox();
        s.asked.approval = mode;
        std::fs::create_dir(s.folder.join("notes")).unwrap();
        let said = s
            .command(RUN, "cd notes && git status --short", false)
            .await;
        assert!(said.contains("declined"), "{surface:?} {mode:?}: {said}");
        assert_eq!(s.cards(), 1, "{surface:?} {mode:?}");
        s.command(RUN, "ls", false).await;
        assert_eq!(s.cards(), 1, "{surface:?} {mode:?}");
    }
    if !sandbox_here() {
        return;
    }
    for mode in [ApprovalMode::Ask, ApprovalMode::Plan] {
        let mut s = setup(Folder);
        s.asked.approval = mode;
        let said = s.command(RUN, "git log --oneline", false).await;
        assert!(said.contains("first") && s.cards() == 0, "{mode:?}: {said}");
    }
}

/// A yes to the isolated commands of a folder covers nothing else, also once the folder is no
/// longer one the person approved.
#[tokio::test]
async fn a_yes_to_isolated_commands_ends_with_the_isolation() {
    if !sandbox_here() {
        return;
    }
    for tool in [RUN, terminal::START] {
        let mut s = setup(Folder);
        s.asked.approval = ApprovalMode::Ask;
        s.answer(ApprovalDecision::Always);
        s.command(tool, "touch one", false).await;
        let kept: Vec<_> = grants::list(s.host.dir.path())
            .into_iter()
            .map(|g| g.tool)
            .collect();
        assert_eq!(kept, ["task_commands"], "{tool}");
        s.answer(ApprovalDecision::Deny);
        s.host.code_folders.lock().unwrap().clear();
        for mode in [ApprovalMode::Ask, ApprovalMode::Auto] {
            s.asked.approval = mode;
            let written = beside(&s, "written");
            let line = format!("touch '{}'", written.display());
            s.command(RUN, &line, false).await;
            assert!(!written.exists(), "{tool} {mode:?}");
        }
        assert_eq!(s.cards(), 3, "{tool}");
    }
}

/// "Always allow" on this computer covers the chat's work in its folder. What leaves it asks each
/// time, in every mode, and is not offered to be kept.
#[tokio::test]
async fn what_leaves_the_folder_asks_each_time_in_every_mode() {
    for (mode, tool) in [
        (ApprovalMode::Ask, RUN),
        (ApprovalMode::AcceptEdits, RUN),
        (ApprovalMode::Auto, RUN),
        (ApprovalMode::Ask, terminal::START),
        (ApprovalMode::Auto, terminal::START),
    ] {
        let mut s = setup(Folder);
        s.asked.approval = mode;
        grants::grant(s.host.dir.path(), "chat-1", WITHOUT_ISOLATION, None);
        s.command(tool, "touch one", true).await;
        assert!(s.folder.join("one").exists(), "{mode:?} {tool}");
        assert_eq!(s.cards(), 0, "{mode:?} {tool}");
        let outside = beside(&s, "written");
        for (line, why) in [
            ("git push origin work".to_string(), "publishes"),
            (format!("echo x > '{}'", outside.display()), "outside"),
            ("cat ../.ssh/id_rsa".into(), "credentials"),
            ("sudo -n true".into(), "administrator"),
        ] {
            let before = s.cards();
            s.command(tool, &line, true).await;
            assert_eq!(s.cards(), before + 1, "{mode:?} {tool} {line}");
            let said = s.last_reason();
            assert!(said.contains(why), "{mode:?} {tool} {line}: {said}");
            assert!(said.contains("every time"), "{mode:?} {tool}: {said}");
            // Whatever the reason, it says where the command runs.
            assert!(said.contains(OUTSIDE_SANDBOX), "{mode:?} {tool}: {said}");
        }
        assert!(!outside.exists(), "{mode:?} {tool}");
    }
}

/// A background command on this computer asks again once the chat has read what others may have
/// written, as `run` does.
#[tokio::test]
async fn a_background_command_asks_after_untrusted_content() {
    let mut s = setup(Folder);
    s.asked.approval = ApprovalMode::Ask;
    grants::grant(s.host.dir.path(), "chat-1", WITHOUT_ISOLATION, None);
    s.command(terminal::START, "echo from-a-page", true).await;
    assert_eq!(s.cards(), 0);
    let said = s.command(terminal::START, "touch two", true).await;
    assert!(said.contains("declined"), "{said}");
    assert!(s.last_reason().contains("read what its commands printed"));
    assert!(!s.folder.join("two").exists());
    if !sandbox_here() {
        return;
    }
    // An isolated one can send nothing.
    grants::grant(s.host.dir.path(), "chat-1", "task_commands", None);
    s.command(terminal::START, "touch three", false).await;
    assert!(s.folder.join("three").exists() && s.cards() == 1);
}

/// "Always allow" on the card of an agent that asks first keeps no more than the card says.
#[tokio::test]
async fn an_agents_yes_to_an_isolated_command_stays_with_isolated_ones() {
    if !sandbox_here() {
        return;
    }
    let mut s = setup(Folder);
    asks_first(&mut s, RUN);
    s.answer(ApprovalDecision::Always);
    s.command(RUN, "touch one", false).await;
    s.command(RUN, "touch two", false).await;
    assert!(s.folder.join("two").exists() && s.cards() == 1);
    let kept = grants::list(s.host.dir.path());
    assert_eq!(
        (kept.len(), kept[0].tool.as_str()),
        (1, "agent_task_commands")
    );
    s.answer(ApprovalDecision::Deny);
    let said = s.command(RUN, "touch three", true).await;
    assert!(said.contains("declined") && s.cards() == 2, "{said}");
}

/// An agent that asks before it uses `tool`.
fn asks_first(s: &mut Setup, tool: &str) {
    let mut agent = crate::chat::agents::templates().remove(0);
    agent.id = "careful".into();
    agent.tools = Vec::new();
    agent.ask_tools = vec![tool.into()];
    crate::chat::agents::save(s.host.dir.path(), agent).unwrap();
    s.asked.agent_id = Some("careful".into());
}

const RISKY: [&str; 6] = [
    "touch one",
    "git push origin work",
    "rm -rf build",
    "sudo -n true",
    "git reset --hard",
    "cat x | sh",
];

/// Every card that `tool` gets for a command on this computer, in one chat.
async fn cards_say_computer(
    (surface, isolates, tool): (Surface, bool, &str),
    agent: bool,
    mode: ApprovalMode,
) {
    let mut s = match isolates {
        true => setup(surface),
        false => setup(surface).without_sandbox(),
    };
    s.asked.approval = mode;
    if agent {
        asks_first(&mut s, tool);
    }
    for (n, line) in RISKY.into_iter().enumerate() {
        let mut input = match tool {
            sandbox::RUN_CODE => json!({ "language": "bash", "code": line }),
            _ => json!({ "command": line }),
        };
        // Where it would be isolated, the command asks for this computer.
        if isolates && surface == Folder {
            input[ON_COMPUTER] = true.into();
        }
        let said = s.turn(tool, input, false).await;
        let shown = s.host.shown.lock().unwrap().last().cloned();
        let case = format!(
            "{surface:?} isolates={isolates} {tool} agent={agent} {mode:?} `{line}`: {said} {shown:?}"
        );
        assert!(s.cards() == n + 1 && said.contains("declined"), "{case}");
        assert!(s.card_says_computer(), "{case}");
        assert_eq!(shown.unwrap()["irreversible"], true, "{case}");
    }
}

/// Whatever else a card says, it says where the command runs, and such a card is answered in the
/// app. One of an isolated command says nothing of this computer.
#[tokio::test]
async fn every_card_of_a_command_on_this_computer_says_so() {
    let ways = [
        (Folder, true, RUN),
        (Folder, true, terminal::START),
        (Folder, false, RUN),
        (Folder, false, terminal::START),
        (Folder, false, sandbox::RUN_CODE),
        (Task, false, RUN),
        (Task, false, terminal::START),
        (Task, false, sandbox::RUN_CODE),
        (Chat, true, RUN),
        (Chat, false, sandbox::RUN_CODE),
    ];
    let cards = ways.into_iter().flat_map(|way| {
        let modes = [ApprovalMode::Auto, ApprovalMode::Ask];
        modes
            .into_iter()
            .flat_map(move |mode| [false, true].map(|agent| (way, agent, mode)))
    });
    // Each on the heap: together they would leave a turn too little of the test's stack.
    let cards = cards.map(|(way, agent, mode)| Box::pin(cards_say_computer(way, agent, mode)));
    futures::future::join_all(cards).await;
    if !sandbox_here() {
        return;
    }
    for tool in [RUN, terminal::START] {
        let mut s = setup(Folder);
        s.asked.approval = ApprovalMode::Ask;
        s.command(tool, "touch one", false).await;
        let shown = s.host.shown.lock().unwrap()[0].clone();
        assert!(!s.card_says_computer(), "{shown}");
        assert_eq!(shown["irreversible"], false, "{shown}");
    }
}

#[tokio::test]
async fn a_background_command_says_where_cargo_builds() {
    if !sandbox_here() {
        return;
    }
    for (line, says) in [
        ("cargo --version", true),
        ("make --version", true),
        ("ls", false),
    ] {
        let said = setup(Folder).command(terminal::START, line, false).await;
        assert_eq!(said.contains("CARGO_TARGET_DIR"), says, "{line}: {said}");
    }
}

/// A routine's command on this computer in a Code folder asks like its other questions, and a
/// kept yes answers for the rest of that chat: the run's own, or the chat that the routine
/// continues. Where nobody will answer it is refused.
#[tokio::test]
async fn a_routine_asks_before_it_works_on_this_computer() {
    use crate::chat::scheduled_runs::{ScheduledRun, ScheduledRuns};
    let ways = [
        (RUN, true),
        (RUN, false),
        (terminal::START, true),
        (terminal::START, false),
    ];
    // The command asks for this computer, or nothing isolates it.
    let ways = ways
        .into_iter()
        .flat_map(|(t, w)| [(t, w, true), (t, w, false)]);
    for (tool, waits, isolates) in ways {
        let mut s = match isolates {
            true => setup(Routine),
            false => setup(Routine).without_sandbox(),
        };
        let runs = s.host.state.part::<ScheduledRuns>();
        assert!(runs.begin(ScheduledRun {
            task_id: "t1".into(),
            title: "Build".into(),
            wait: waits.then(|| std::time::Duration::from_secs(3600)),
            keep_awake: false,
        }));
        runs.attach("t1", "chat-1");
        super::super::unattended_tests::save_routine(&s.host, true);
        s.answer(ApprovalDecision::Always);
        let said = s.command(tool, "touch one", isolates).await;
        let made = |name: &str| s.folder.join(name).exists();
        if !waits {
            assert!(said.contains("nobody is watching"), "{tool}: {said}");
            assert!(said.contains(OUTSIDE_SANDBOX), "{tool}: {said}");
            assert!(!made("one") && s.cards() == 0, "{tool}");
            continue;
        }
        assert!(made("one") && s.cards() == 1, "{tool}: {said}");
        let kept = grants::list(s.host.dir.path());
        assert_eq!(kept[0].tool, WITHOUT_ISOLATION, "{tool}");
        // Later in that chat: what it read before asks on its own, whatever it may run.
        s.host.registry.forget_conversation("chat-1");
        s.command(RUN, "touch two", isolates).await;
        assert!(made("two") && s.cards() == 1, "{tool}");
        s.answer(ApprovalDecision::Deny);
        s.command(RUN, "git push origin work", true).await;
        assert!(s.cards() == 2 && s.last_reason().contains("publishes"));
        // A run in a chat of its own asks again.
        s.asked.conversation_id = "chat-2".into();
        runs.attach("t1", "chat-2");
        s.command(RUN, "touch three", isolates).await;
        assert!(!made("three") && s.cards() == 3, "{tool}");
    }
}

/// A person's hook gets what a command on this computer gets: none of the app's own variables.
#[tokio::test]
async fn a_hook_gets_a_clean_list_of_variables() {
    let s = setup(Chat);
    let hook = json!({
        "event": "after_tool", "command": "echo \"[$CARGO_PKG_NAME] $CORTEX_TOOL ${PATH:+path}\"",
    });
    let hook = serde_json::from_value(hook).unwrap();
    crate::chat::hooks::save(s.host.dir.path(), &[hook]).unwrap();
    let said = s.command(RUN, "ls", false).await;
    assert!(said.contains("[] bash__run path"), "{said}");
}

/// A stand-in for a connector: its id, its one tool, and what that answers.
struct Answers(&'static str, &'static str, String);

#[async_trait::async_trait]
impl crate::tools::registry::Connector for Answers {
    fn id(&self) -> &str {
        self.0
    }
    fn descriptor(&self) -> crate::tools::registry::ConnectorDescriptor {
        crate::tools::registry::ConnectorDescriptor {
            id: self.0.into(),
            display_name: self.0.into(),
            description: None,
            version: "test".into(),
            icon: None,
            auth: crate::tools::auth::AuthMechanism::None,
        }
    }
    fn tools(&self) -> Vec<crate::tools::registry::ToolDefinition> {
        vec![crate::tools::registry::ToolDefinition {
            name: self.1.into(),
            description: "Read what others wrote".into(),
            read_only: Some(true),
            ..Default::default()
        }]
    }
    fn readiness(&self) -> crate::tools::auth::Readiness {
        crate::tools::auth::Readiness::Ready
    }
    async fn invoke(&self, _: &str, _: Value) -> Result<Value, crate::tools::error::ToolError> {
        Ok(json!(self.2))
    }
}

/// Reads `text`, which others wrote: a message, or a web page where a worker reads it.
async fn read_a_message(s: &Setup, text: &str, worker: bool) {
    let (id, tool) = match worker {
        true => ("browser", "fetch"),
        false => ("email", "read_message"),
    };
    s.host.registry.register(Answers(id, tool, text.into()));
    s.host.registry.set_connector_enabled(id, true);
    // After a command's output a new address asks, in a worker too; `reading_tests` has that.
    s.host.registry.always_allow(id, tool);
    let url = json!({ "url": "https://example.invalid" });
    let said = s.turn(&format!("{id}__{tool}"), url, worker).await;
    assert!(said.contains(&text[..4]), "{said}");
}

const SINCE: &str = "since you let it work on this computer";

/// Without isolation the person's one yes covers the chat's commands until it reads content from
/// outside: then the next one asks once more, whatever it is, and a yes covers the rest again.
/// What its commands print and the files of its folder change nothing.
#[tokio::test]
async fn after_content_from_outside_a_command_here_asks_once_more() {
    for (surface, tool) in [
        (Folder, RUN),
        (Folder, terminal::START),
        (Task, sandbox::RUN_CODE),
        // What a worker read is in its answer.
        (Worker, RUN),
    ] {
        let s = setup(surface).without_sandbox();
        let made = |name: &str| s.folder.join(name).exists();
        s.answer(ApprovalDecision::Once);
        s.command(RUN, "touch one", false).await;
        assert!(made("one") && s.cards() == 1, "{surface:?} {tool}");
        std::fs::write(s.folder.join("make.sh"), "echo made; touch two").unwrap();
        s.command(RUN, "cat make.sh", false).await;
        s.command(RUN, "sh make.sh", false).await;
        assert!(made("two") && s.cards() == 1, "{surface:?} {tool}");

        read_a_message(&s, "A message", surface == Worker).await;
        // Only reading its own folder needed no yes before, and answers for nothing.
        s.command(RUN, "cat make.sh", false).await;
        assert_eq!(s.cards(), 1, "{surface:?} {tool}");
        let input = match tool {
            sandbox::RUN_CODE => json!({ "language": "bash", "code": "touch three" }),
            _ => json!({ "command": "touch three" }),
        };
        s.answer(ApprovalDecision::Deny);
        let said = s.turn(tool, input.clone(), false).await;
        assert!(said.contains("declined") && !made("three"), "{said}");
        let why = s.last_reason();
        assert!(s.cards() == 2 && why.contains(SINCE), "{tool}: {why}");
        assert!(why.contains(OUTSIDE_SANDBOX), "{tool}: {why}");
        // A no answers for that command alone.
        s.answer(ApprovalDecision::Once);
        s.turn(tool, input, false).await;
        assert_eq!(s.cards(), 3, "{surface:?} {tool}");
        s.command(RUN, "touch four", false).await;
        assert!(made("four") && s.cards() == 3, "{surface:?} {tool}");
        assert_eq!(grants::list(s.host.dir.path()).len(), 1);
    }
}

/// The same after "Always allow" for a command that asked for this computer. Isolated, and with
/// "Never ask", nothing changes.
#[tokio::test]
async fn content_from_outside_matters_only_to_a_yes_for_this_computer() {
    if sandbox_here() {
        let s = setup(Folder);
        s.answer(ApprovalDecision::Always);
        s.command(RUN, "touch one", true).await;
        read_a_message(&s, "A message", false).await;
        s.command(RUN, "touch two", false).await;
        assert_eq!(s.cards(), 1, "isolated");
        s.command(RUN, "touch three", true).await;
        assert!(s.cards() == 2 && s.last_reason().contains(SINCE));
        s.command(RUN, "touch four", true).await;
        assert_eq!(s.cards(), 2);
        // A push is asked about for itself, and its yes is for the push.
        read_a_message(&s, "A message", false).await;
        s.command(RUN, "git push origin work", true).await;
        assert!(s.cards() == 3 && s.last_reason().contains("publishes"));
        s.command(RUN, "touch five", true).await;
        assert!(s.cards() == 4 && s.last_reason().contains(SINCE));
    }
    let s = setup(Folder).without_sandbox();
    let never = crate::chat::code::TaskSettings {
        without_isolation: crate::chat::code::WithoutIsolation::Never,
        ..Default::default()
    };
    crate::chat::code::save_settings(s.host.dir.path(), never).unwrap();
    read_a_message(&s, "A message", false).await;
    s.command(RUN, "touch one", false).await;
    assert!(s.folder.join("one").exists() && s.cards() == 0);
}

/// The rest of a long result counts as the call that made it: a message does, a build's log does not.
#[tokio::test]
async fn the_rest_of_a_long_result_counts_as_its_call_does() {
    let s = setup(Folder).without_sandbox();
    s.answer(ApprovalDecision::Once);
    s.command(RUN, "seq 1 60000", false).await;
    assert_eq!(s.cards(), 1);
    let rest = || json!({ "call_id": "call-1", "offset": 100 });
    let said = s.turn(READ_TOOL_OUTPUT, rest(), false).await;
    assert!(said.contains("[characters 100"), "{said}");
    s.command(RUN, "touch one", false).await;
    assert_eq!(s.cards(), 1);

    let s = setup(Folder).without_sandbox();
    s.answer(ApprovalDecision::Once);
    read_a_message(&s, &"A message. ".repeat(20_000), false).await;
    s.command(RUN, "touch one", false).await;
    let cards = s.cards();
    let said = s.turn(READ_TOOL_OUTPUT, rest(), false).await;
    assert!(said.contains("[characters 100"), "{said}");
    s.command(RUN, "touch two", false).await;
    assert!(s.cards() == cards + 1 && s.last_reason().contains(SINCE));
}

/// What is read while the card waits was not there when the command was written: the command runs
/// on the person's yes, and the next one asks.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_is_read_while_the_card_waits_is_for_the_next_command() {
    let s = setup(Folder).without_sandbox();
    s.answer(ApprovalDecision::Once);
    let (host, held) = (s.host.clone(), std::sync::mpsc::channel());
    let reader = std::thread::spawn(move || {
        let answer = host.answer.lock().unwrap();
        held.0.send(()).unwrap();
        while host.approvals.lock().unwrap().is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        host.registry.record_outside("chat-1", None);
        drop(answer);
    });
    held.1.recv().unwrap();
    s.command(RUN, "touch one", false).await;
    reader.join().unwrap();
    assert!(s.folder.join("one").exists() && s.cards() == 1);
    s.command(RUN, "touch two", false).await;
    assert!(s.cards() == 2 && s.last_reason().contains(SINCE));
}

/// Only the folder's own `.git` is kept from an isolated command. With another repository inside,
/// each command that can change files asks, however it starts, and the card says why.
#[tokio::test]
async fn a_command_asks_where_another_repository_is_inside_the_folder() {
    if !sandbox_here() {
        return;
    }
    const WHY: &str = "it could change a Git repository inside the folder";
    for (surface, tool) in [
        (Folder, RUN),
        (Folder, terminal::START),
        (Folder, sandbox::RUN_CODE),
        (Task, RUN),
        (Task, terminal::START),
        (Task, sandbox::RUN_CODE),
        // The one way a worker has to run a command.
        (Worker, terminal::START),
    ] {
        let s = setup(surface);
        let inside = s.folder.join("parts/engine");
        std::fs::create_dir_all(&inside).unwrap();
        git(&inside, &["init", "-q"]);
        let said = s.probe(surface == Worker, tool).await;
        assert!(!said.starts_with("keys="), "{surface:?} {tool}: {said}");
        assert_eq!(s.cards(), 1, "{surface:?} {tool}");
        assert!(s.last_reason().contains(WHY), "{}", s.last_reason());
        assert!(!s.folder.join("here.txt").exists(), "{surface:?} {tool}");
        // Reading changes nothing, and a yes to one command is not a yes to the next.
        for reads in [RUN, terminal::START] {
            s.command(reads, "cat a.txt && ls parts", false).await;
            assert_eq!(s.cards(), 1, "{surface:?} {tool} {reads}");
        }
        s.answer(ApprovalDecision::Always);
        for cards in [2, 3] {
            assert_eq!(s.probe(surface == Worker, tool).await, ISOLATED);
            assert_eq!(s.cards(), cards, "{surface:?} {tool}");
        }
    }
    // With nobody there to answer, the command does not run.
    let s = setup(Routine);
    git(&s.folder, &["init", "-q", "parts"]);
    let said = s.probe(false, RUN).await;
    assert!(
        said.contains(WHY) && !s.folder.join("here.txt").exists(),
        "{said}"
    );
}

/// The first yes counts in the modes that ask about every command, and leaves none for later: not
/// even when that repository is gone.
#[tokio::test]
async fn a_yes_where_a_repository_is_inside_is_for_that_command_only() {
    if !sandbox_here() {
        return;
    }
    for mode in [ApprovalMode::Ask, ApprovalMode::AcceptEdits] {
        let mut s = setup(Task);
        s.asked.approval = mode;
        git(&s.folder, &["init", "-q", "parts"]);
        for (answer, file) in [
            (ApprovalDecision::Once, "one"),
            (ApprovalDecision::Always, "two"),
        ] {
            s.answer(answer);
            let said = s.command(RUN, &format!("touch {file}"), false).await;
            assert!(s.folder.join(file).exists(), "{mode:?}: {said}");
            // It is answered in the app, not from a messenger, and offers nothing to keep.
            let card = s.host.shown.lock().unwrap().last().unwrap().clone();
            let says = (&card["irreversible"], &card["once_only"]);
            assert_eq!(says, (&json!(true), &json!(true)), "{mode:?}");
        }
        std::fs::remove_dir_all(s.folder.join("parts")).unwrap();
        s.answer(ApprovalDecision::Deny);
        s.command(RUN, "touch three", false).await;
        assert_eq!(s.cards(), 3, "{mode:?}: no yes was kept");
        assert!(!s.folder.join("three").exists(), "{mode:?}");
    }
}

/// What else the card has to say does not take the place of the repository.
#[tokio::test]
async fn a_card_names_the_repository_beside_what_cannot_be_saved() {
    if !sandbox_here() {
        return;
    }
    let s = setup(Folder);
    git(&s.folder, &["init", "-q", "parts"]);
    let big = std::fs::File::create(s.folder.join("big.bin")).unwrap();
    big.set_len(257 << 20).unwrap();
    s.command(RUN, "rm a.txt", false).await;
    assert!(s.cards() == 1 && s.folder.join("a.txt").exists());
    let card = s.host.shown.lock().unwrap().last().unwrap().to_string();
    for why in ["too big for a restore point", "a Git repository inside"] {
        assert!(card.contains(why), "{why}: {card}");
    }
}

/// A command that only reads does not ask, so it must not write either: `git status` would.
#[tokio::test]
async fn git_status_leaves_a_repository_inside_as_it_was() {
    if !sandbox_here() {
        return;
    }
    let s = setup(Folder);
    let inside = s.folder.join("parts");
    std::fs::create_dir(&inside).unwrap();
    git(&inside, &["init", "-q"]);
    std::fs::write(inside.join("b.txt"), "b").unwrap();
    git(&inside, &["add", "."]);
    git(&inside, &["commit", "-qm", "first"]);
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    let file = std::fs::File::options()
        .append(true)
        .open(inside.join("b.txt"))
        .unwrap();
    file.set_modified(old).unwrap();
    let index = || std::fs::read(inside.join(".git/index")).unwrap();
    let before = index();
    let input = json!({ "command": "git status", "workdir": "parts" });
    let said = s.turn(RUN, input, false).await;
    assert!(said.contains("nothing to commit"), "{said}");
    assert_eq!((s.cards(), index() == before), (0, true));
}

/// A yes to one command is that command's also where the agent asks first, and one given to a card
/// that did not name a repository made meanwhile is for nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_yes_is_checked_before_it_keeps_anything() {
    if !sandbox_here() {
        return;
    }
    let mut s = setup(Task);
    s.asked.approval = ApprovalMode::Ask;
    asks_first(&mut s, RUN);
    s.answer(ApprovalDecision::Once);
    let said = s.command(RUN, "touch one", false).await;
    assert!(s.folder.join("one").exists(), "{said}");

    let mut s = setup(Task);
    s.asked.approval = ApprovalMode::Ask;
    s.answer(ApprovalDecision::Once);
    let (host, folder, held) = (s.host.clone(), s.folder.clone(), std::sync::mpsc::channel());
    let maker = std::thread::spawn(move || {
        let answer = host.answer.lock().unwrap();
        held.0.send(()).unwrap();
        while host.approvals.lock().unwrap().is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        git(&folder, &["init", "-q", "parts"]);
        drop(answer);
    });
    held.1.recv().unwrap();
    let said = s.command(RUN, "touch two", false).await;
    maker.join().unwrap();
    assert!(!s.folder.join("two").exists(), "{said}");
    assert!(
        grants::list(s.host.dir.path()).is_empty(),
        "nothing is kept"
    );
}

/// The Shell set to "Ask" asks for each command, isolated or left running too.
#[tokio::test]
async fn the_shell_set_to_ask_asks_for_each_command() {
    use crate::tools::connector_state::ToolPolicy;
    for (surface, tool) in [
        (Chat, RUN),
        (Folder, RUN),
        (Folder, terminal::START),
        (Routine, RUN),
    ] {
        let s = setup(surface);
        let registry = &s.host.registry;
        registry.set_tool_policy("bash", "run", ToolPolicy::Ask);
        for _ in 0..2 {
            s.command(tool, "touch made", false).await;
        }
        assert!(!s.folder.join("made").exists(), "{surface:?} {tool}");
        // Nobody is there for the routine, so it is refused without a card.
        let cards = if surface == Routine { 0 } else { 2 };
        assert_eq!(s.cards(), cards, "{surface:?} {tool}");
    }
}
