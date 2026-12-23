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
    cortex_machines::task_shell::limit_programs(&mut theirs, &dir);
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
    assert!(s.last_reason().contains("read content from shell"));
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
            .flat_map(move |mode| [false, true].map(|agent| cards_say_computer(way, agent, mode)))
    });
    futures::future::join_all(cards).await;
    if !sandbox_here() {
        return;
    }
    for tool in [RUN, terminal::START] {
        let mut s = setup(Folder);
        s.asked.approval = ApprovalMode::Ask;
        s.command(tool, "touch one", false).await;
        let shown = s.host.shown.lock().unwrap()[0].clone();
        assert_eq!(shown["computer"], false, "{shown}");
        assert_ne!(shown["reason"]["detail"], OUTSIDE_SANDBOX, "{shown}");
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
