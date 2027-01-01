//! What the app establishes about a call, over real worktrees, folders and files.

use std::path::Path;

use cortex_kernel::approval::decide::{decide, still_covered, Keep, Reason, Refusal, Verdict};
use serde_json::json;

use super::super::isolation_tests::{setup, tool, Setup, Task};
use super::super::ASK_USER;
use super::*;
use crate::chat::scope::current::current;
use crate::chat::store;
use crate::tools::connector_state::ToolPolicy;
use crate::tools::error::ToolError;

/// Two code tasks in folders the person approved, with the Shell on.
fn tasks() -> Option<Setup> {
    let s = setup()?;
    let mut account: Value =
        serde_json::from_str(&std::fs::read_to_string(&s.settings).unwrap()).unwrap();
    account["bash_enabled"] = json!(true);
    std::fs::write(&s.settings, account.to_string()).unwrap();
    Some(s)
}

fn run_tool() -> ChatTool {
    tool("bash", "run", false)
}

fn npm_test() -> Value {
    json!({ "command": "npm test" })
}

/// The facts of a call in `mode`, read now.
fn read(
    s: &Setup,
    task: &Task,
    chat: &str,
    mode: ApprovalMode,
    tool: &ChatTool,
    input: &Value,
) -> Facts {
    let call = Call {
        host: &s.host,
        dir: s.host.dir.path(),
        chat,
        tool,
        input,
        mode,
        target: &Target::Host,
        restore_point: true,
        unsaved: None,
        repository: false,
        isolated: false,
        quiet: false,
        confidential: false,
        pin: None,
    };
    gather(&call, &current(&s.host, call.dir, chat, &task.scope), None)
}

fn auto(s: &Setup, tool: &ChatTool, input: &Value) -> Facts {
    read(s, &s.alpha, &s.alpha.chat, ApprovalMode::Auto, tool, input)
}

fn take_the_sandbox_away(s: &Setup) {
    let mut without = sandbox::unsandboxed_for_test().lock().unwrap();
    without.push(s.host.dir.path().to_path_buf());
}

fn has_sandbox(s: &Setup) -> bool {
    let found = bash::Backends::detect_for(s.host.dir.path()).any();
    if !found {
        eprintln!("not checked here: no sandbox runs on this computer");
    }
    found
}

/// Each approval mode in a code task with its sandbox, for the tools of every kind: `R` runs, `A`
/// asks, `N` is refused, in the order of `modes`.
#[test]
fn each_mode_asks_about_what_it_says() {
    use ApprovalMode::*;
    let Some(s) = tasks().filter(has_sandbox) else {
        return;
    };
    let modes = [Ask, AcceptEdits, Plan, Auto, Unattended, Autonomous];
    let command = |text: &str| (run_tool(), json!({ "command": text }));
    let own = |name: &str, input: Value| {
        let mut tool = tool("app", name, false);
        (tool.name, tool.connector_id) = (name.into(), None);
        (tool, input)
    };
    let fetch = |input: Value| (tool("browser", "fetch", false), input);
    let site = "https://example.invalid";
    let path = s.alpha.tree.join("new.txt");
    let file = json!({ "path": path, "content": "x" });
    for ((tool, input), expected) in [
        ((tool("filesystem", "fs_write", false), file), "ARNRNR"),
        (command("npm test"), "AANRNR"),
        (command("cd build && rm -rf ./out"), "AANRNR"),
        (command("git push --force"), "AANANN"),
        (command("git diff"), "RRRRRR"),
        (fetch(json!({ "url": site })), "RRRRRR"),
        (fetch(json!({ "url": site, "method": "get" })), "RRRRRR"),
        (fetch(json!({ "url": site, "method": "POST" })), "AANANN"),
        (own(SCHEDULE_TASK, json!({ "title": "News" })), "AANRNR"),
        (own(DELETE_TODO, json!({ "id": "x" })), "AANANN"),
        (own(REMEMBER, json!({ "fact": "x" })), "RRNRNR"),
        (own(UPDATE_PLAN, json!({ "steps": [] })), "RRRRRR"),
        (
            own(agents::MESSAGE_AGENT, json!({ "agent": "Ana" })),
            "AANANN",
        ),
        (own(ASK_USER, json!({ "question": "Which?" })), "RRRRRR"),
    ] {
        let said: String = modes
            .iter()
            .map(
                |mode| match decide(&read(&s, &s.alpha, &s.alpha.chat, *mode, &tool, &input)) {
                    Verdict::Run => 'R',
                    Verdict::Ask { .. } => 'A',
                    Verdict::Refuse(_) => 'N',
                },
            )
            .collect();
        assert_eq!(said, expected, "{} {input}", tool.name);
    }
}

/// The place is where the call will run: what the Shell or the launch at hand uses, with the
/// network as Code's settings have it, or this computer where nothing isolates it.
#[test]
fn the_place_is_where_the_call_will_run() {
    let Some(s) = tasks() else { return };
    let start = ChatTool {
        connector_id: None,
        ..tool("terminal", terminal::START, false)
    };
    assert_eq!(auto(&s, &start, &npm_test()).effect, Effect::Code);
    let place = |tool: &ChatTool, input: Value| auto(&s, tool, &input).place;
    let launched = |isolated: bool, input: Value| {
        let call = Call {
            host: &s.host,
            dir: s.host.dir.path(),
            chat: &s.alpha.chat,
            tool: &start,
            input: &input,
            mode: ApprovalMode::Auto,
            target: &Target::Host,
            restore_point: false,
            unsaved: None,
            repository: false,
            isolated,
            quiet: false,
            confidential: false,
            pin: None,
        };
        let now = current(&s.host, call.dir, call.chat, &s.alpha.scope);
        gather(&call, &now, None).place
    };
    assert_eq!(launched(false, npm_test()), Place::Host);
    assert_eq!(launched(true, npm_test()), Place::Isolated);
    let network = json!({ "command": "npm test", "network": true });
    assert_eq!(launched(true, network), Place::IsolatedOnline);
    if has_sandbox(&s) {
        assert_eq!(place(&run_tool(), npm_test()), Place::Isolated);
        let online = code::TaskSettings {
            shell_network: code::ShellNetwork::Always,
            ..Default::default()
        };
        code::save_settings(s.host.dir.path(), online).unwrap();
        assert_eq!(place(&run_tool(), npm_test()), Place::IsolatedOnline);
        assert_eq!(launched(true, npm_test()), Place::IsolatedOnline);
    }
    take_the_sandbox_away(&s);
    assert_eq!(place(&run_tool(), npm_test()), Place::Host);
}

/// A sandbox that is gone by the time the call is sent: the call stays pinned to it, so nothing
/// runs on this computer (`permissions/isolation-is-certain`).
#[tokio::test(flavor = "multi_thread")]
async fn a_sandbox_that_disappears_runs_nothing_on_this_computer() {
    let Some(s) = tasks() else { return };
    if !has_sandbox(&s) {
        return;
    }
    let input = json!({ "command": "echo ran > ran.txt" });
    let facts = auto(&s, &run_tool(), &input);
    assert_eq!(facts.place, Place::Isolated);
    assert_eq!(decide(&facts), Verdict::Run);
    let isolated = facts.place != Place::Host;
    let registry = s.host.registry();
    let pinned =
        task_commands::isolated_only(isolated, registry, &run_tool(), &s.alpha.scope, input);
    take_the_sandbox_away(&s);
    let context = crate::tools::registry::CallContext {
        conversation: Some(&s.alpha.chat),
        whole: true,
        scope: Some(&s.alpha.scope),
        ..Default::default()
    };
    let result = registry
        .dispatch_with_transport("bash", "run", pinned, true, false, false, context)
        .await;
    assert!(
        matches!(result, Err(ToolError::AccessDenied(_))),
        "{result:?}"
    );
    assert!(!s.alpha.tree.join("ran.txt").exists());
}

/// The tools of the connectors the app comes with and what each does: a new one fails here until
/// its effect is written down.
#[test]
fn every_tool_of_a_built_in_connector_has_an_effect() {
    use crate::tools::connectors::{browser::BrowserConnector, email};
    let Some(s) = tasks() else { return };
    let registry = s.host.registry();
    registry.register(BrowserConnector::new());
    registry.register(email::without_account());
    let change = Effect::Change { undo: false };
    let mut expected = vec![
        ("bash", "run", Effect::Code),
        ("browser", "fetch", Effect::Read),
        ("browser", "navigate", Effect::Read),
        ("email", "list_messages", Effect::Read),
        ("email", "read_message", Effect::Read),
        ("email", "search_messages", Effect::Read),
        ("email", "send_email", Effect::Outside(Outward::Send)),
        (
            "filesystem",
            "fs_delete",
            Effect::Delete { restorable: true },
        ),
        ("filesystem", "fs_edit", change),
        ("filesystem", "fs_move", change),
        ("filesystem", "fs_read", Effect::Read),
        ("filesystem", "fs_search", Effect::Read),
        ("filesystem", "fs_write", change),
    ];
    let input = json!({
        "command": "npm test", "path": "a.txt", "url": "https://example.invalid",
    });
    let mut found = Vec::new();
    for connector in registry.connectors() {
        let connector: &dyn crate::tools::registry::Connector = connector.as_ref();
        for t in connector.tools_in(&s.alpha.scope) {
            let call = tool(connector.id(), &t.name, t.read_only == Some(true));
            found.push((
                connector.id().to_string(),
                t.name,
                auto(&s, &call, &input).effect,
            ));
        }
    }
    found.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    expected.sort_by_key(|e| (e.0, e.1));
    let found: Vec<_> = found.iter().map(|(c, t, e)| (&**c, &**t, *e)).collect();
    assert_eq!(found, expected);
}

struct Server {
    id: &'static str,
    vetted: bool,
}

#[async_trait::async_trait]
impl crate::tools::registry::Connector for Server {
    fn id(&self) -> &str {
        self.id
    }

    fn descriptor(&self) -> crate::tools::registry::ConnectorDescriptor {
        crate::tools::registry::ConnectorDescriptor {
            id: self.id.into(),
            display_name: self.id.into(),
            description: None,
            version: "1.0.0".into(),
            icon: None,
            auth: crate::tools::auth::AuthMechanism::None,
        }
    }

    fn tools(&self) -> Vec<crate::tools::registry::ToolDefinition> {
        vec![crate::tools::registry::ToolDefinition {
            name: "list_notes".into(),
            read_only: Some(true),
            policy: ToolPolicy::Ask,
            ..Default::default()
        }]
    }

    fn readiness(&self) -> crate::tools::auth::Readiness {
        crate::tools::auth::Readiness::Ready
    }

    fn vetted(&self) -> bool {
        self.vetted
    }

    async fn invoke(&self, _tool: &str, _input: Value) -> Result<Value, ToolError> {
        Ok(Value::Null)
    }
}

/// A hand-added server's word that a tool only reads is not taken; its name can still make the
/// answer stricter.
#[test]
fn a_hand_added_servers_hints_open_nothing() {
    let Some(s) = tasks() else { return };
    s.host.registry.register(Server {
        id: "mcp-mine",
        vetted: false,
    });
    s.host.registry.register(Server {
        id: "mcp-known",
        vetted: true,
    });
    let effect =
        |connector: &str, name: &str| auto(&s, &tool(connector, name, true), &json!({})).effect;
    assert_eq!(effect("mcp-known", "list_notes"), Effect::Read);
    assert_eq!(effect("mcp-mine", "list_notes"), Effect::Unknown);
    for connector in ["mcp-mine", "mcp-known"] {
        assert_eq!(
            effect(connector, "publish_page"),
            Effect::Outside(Outward::Publish)
        );
        assert_eq!(
            effect(connector, "delete_page"),
            Effect::Delete { restorable: false }
        );
        assert_eq!(
            effect(connector, "send_message"),
            Effect::Outside(Outward::Send)
        );
    }
    // Kept for the chat, the tool runs; only that one.
    let list = tool("mcp-mine", "list_notes", true);
    let verdict = || decide(&auto(&s, &list, &json!({})));
    assert_eq!(
        verdict(),
        Verdict::Ask {
            reason: Reason::Unknown,
            keep: Keep::Tool
        }
    );
    // For the server and the tool as they were, and not for whatever has its name.
    let pin = s.host.registry.pin("mcp-mine", "list_notes");
    let keep = |pin: Option<&str>| {
        grants::grant_pinned(s.host.dir.path(), &s.alpha.chat, &list.name, None, pin);
    };
    for other in [None, Some("another address")] {
        keep(other);
        assert_ne!(verdict(), Verdict::Run, "{other:?}");
    }
    keep(pin.as_deref());
    assert_eq!(verdict(), Verdict::Run);
}

/// Each site of a browser call counts, and an address that is not on the web is never put to the
/// person.
#[test]
fn a_browser_call_names_every_site_it_opens() {
    let of = |input: Value| {
        (
            webpage::sites(&input),
            handled(webpage::BROWSER_ACT, &input, Path::new("")),
        )
    };
    let steps = json!([{ "click": "text=Next" }, { "goto": "https://Other.invalid/x" }]);
    let (named, effect) = of(json!({ "url": "https://example.invalid", "steps": steps }));
    assert_eq!(named.unwrap(), ["example.invalid", "other.invalid"]);
    assert_eq!(effect, Some(Effect::Act));
    for input in [
        json!({}),
        json!({ "url": "file:///page.html" }),
        json!({ "url": "https://example.invalid", "steps": [{ "goto": "file:///page.html" }] }),
        json!({ "url": "https://example.invalid", "steps": [{ "goto": 1 }] }),
    ] {
        assert_eq!(of(input), (None, Some(Effect::Protected(NOT_WEB))));
    }
}

/// `site:` grants open the sites named in them and no other; `machine:` one agent's machine.
#[test]
fn a_kept_yes_for_a_site_opens_that_site_only() {
    let Some(s) = tasks() else { return };
    let act = ChatTool {
        name: webpage::BROWSER_ACT.into(),
        connector_id: None,
        ..tool("", webpage::BROWSER_ACT, false)
    };
    let dir = s.host.dir.path();
    grants::grant(dir, &s.alpha.chat, &grants::site("example.invalid"), None);
    let one = json!({ "url": "https://example.invalid/a" });
    let two =
        json!({ "url": "https://example.invalid", "steps": [{ "goto": "https://other.invalid" }] });
    assert_eq!(decide(&auto(&s, &act, &one)), Verdict::Run);
    let site = Verdict::Ask {
        reason: Reason::Website,
        keep: Keep::Website,
    };
    assert_eq!(decide(&auto(&s, &act, &two)), site);

    let click = tool(computer::CONNECTOR, "act", false);
    let input = json!({ "action": "left_click", "intent": "local" });
    let target = Target::Machine { agent: "a1".into() };
    let verdict = || {
        let call = Call {
            host: &s.host,
            dir,
            chat: &s.alpha.chat,
            tool: &click,
            input: &input,
            mode: ApprovalMode::Auto,
            target: &target,
            restore_point: false,
            unsaved: None,
            repository: false,
            isolated: false,
            quiet: false,
            confidential: false,
            pin: None,
        };
        let facts = gather(
            &call,
            &current(&s.host, dir, call.chat, &s.alpha.scope),
            None,
        );
        assert_eq!(facts.place, Place::Machine { online: true });
        assert_eq!(facts.effect, Effect::Act);
        facts.held.act
    };
    assert!(!verdict());
    grants::grant(dir, &s.alpha.chat, &grants::machine("a2"), None);
    assert!(!verdict());
    grants::grant(dir, &s.alpha.chat, &grants::machine("a1"), None);
    assert!(verdict());
}

/// A worker uses its parent's grant and folders, and has none of its own.
#[test]
fn a_worker_has_its_parents_grants() {
    let Some(s) = tasks() else { return };
    take_the_sandbox_away(&s);
    let dir = s.host.dir.path();
    let worker = store::worker_id(&s.alpha.chat);
    let verdict = |chat: &str| {
        let facts = read(
            &s,
            &s.alpha,
            chat,
            ApprovalMode::Auto,
            &run_tool(),
            &npm_test(),
        );
        decide(&facts)
    };
    let asks = Verdict::Ask {
        reason: Reason::OnComputer,
        keep: Keep::WithoutIsolation,
    };
    assert_eq!(verdict(&worker), asks);
    // One kept under the worker's own name counts for nobody.
    grants::grant(dir, &worker, grants::WITHOUT_ISOLATION, None);
    assert_eq!(verdict(&worker), asks);
    grants::grant(dir, &s.alpha.chat, grants::WITHOUT_ISOLATION, None);
    assert_eq!(verdict(&worker), Verdict::Run);
    assert_eq!(verdict(&s.alpha.chat), Verdict::Run);
    // The other task's chat was not asked.
    let other = read(
        &s,
        &s.beta,
        &s.beta.chat,
        ApprovalMode::Auto,
        &run_tool(),
        &npm_test(),
    );
    assert_eq!(decide(&other), asks);
}

/// What the person takes back during a turn, or while a card waits, counts at the next decision,
/// in a worker too: a grant, a folder and an agent's rule.
#[test]
fn what_is_taken_back_counts_at_the_next_call() {
    let Some(s) = tasks() else { return };
    take_the_sandbox_away(&s);
    let dir = s.host.dir.path();
    let chat = s.alpha.chat.clone();
    let worker = store::worker_id(&chat);
    let decided = |chat: &str| {
        decide(&read(
            &s,
            &s.alpha,
            chat,
            ApprovalMode::Auto,
            &run_tool(),
            &npm_test(),
        ))
    };
    let both = |expected: Verdict| {
        assert_eq!(decided(&chat), expected);
        assert_eq!(decided(&worker), expected);
    };

    grants::grant(dir, &chat, grants::WITHOUT_ISOLATION, None);
    both(Verdict::Run);
    let allowed = decided(&chat);
    grants::revoke(dir, &grants::list(dir)[0].id).unwrap();
    let asks = Verdict::Ask {
        reason: Reason::OnComputer,
        keep: Keep::WithoutIsolation,
    };
    both(asks);
    assert!(!still_covered(allowed, asks));

    // A card for the missing isolation is up; the folder goes meanwhile. Its yes was for work in
    // an allowed folder, and what is asked now is another question.
    s.host.code_folders.lock().unwrap().clear();
    let without_folder = decided(&chat);
    both(without_folder);
    assert_ne!(without_folder, Verdict::Run);
    assert!(!still_covered(asks, without_folder));
}

/// "Continue" on Automatic's card is for Automatic. A mode that asks about each command goes on
/// asking, until the person says "Always allow" there or in Automatic.
#[test]
fn a_yes_given_in_automatic_does_not_silence_the_other_modes() {
    let Some(s) = tasks() else { return };
    take_the_sandbox_away(&s);
    let (dir, chat) = (s.host.dir.path(), &s.alpha.chat);
    let runs = |mode| {
        let facts = read(&s, &s.alpha, chat, mode, &run_tool(), &npm_test());
        decide(&facts) == Verdict::Run
    };
    let modes = [
        ApprovalMode::Auto,
        ApprovalMode::Ask,
        ApprovalMode::AcceptEdits,
    ];
    grants::grant_in_automatic(dir, chat, grants::WITHOUT_ISOLATION, None);
    assert_eq!(modes.map(runs), [true, false, false]);
    grants::grant(dir, chat, grants::WITHOUT_ISOLATION, None);
    assert_eq!(modes.map(runs), [true, true, true]);
    // The other way round nothing is taken back.
    grants::grant_in_automatic(dir, chat, grants::WITHOUT_ISOLATION, None);
    assert_eq!(modes.map(runs), [true, true, true]);
    assert_eq!(grants::list(dir).len(), 1);
}

/// An agent's "ask first" list is read at each call; so is what the person kept for that tool.
#[test]
fn an_agents_rule_counts_as_soon_as_it_changes() {
    let Some(s) = tasks() else { return };
    let dir = s.host.dir.path();
    let mut agent = agents::templates().remove(0);
    agent.id = "careful".into();
    agent.ask_tools = Vec::new();
    agents::save(dir, agent.clone()).unwrap();
    let mut chat = store::load_conversation(dir, &s.alpha.chat).unwrap();
    chat.agent_id = Some(agent.id.clone());
    store::save_conversation(dir, &chat).unwrap();
    let recall = ChatTool {
        name: RECALL.into(),
        connector_id: None,
        ..tool("", RECALL, true)
    };
    let verdict = || decide(&auto(&s, &recall, &json!({})));
    assert_eq!(verdict(), Verdict::Run);
    agent.ask_tools = vec![RECALL.into()];
    agents::save(dir, agent).unwrap();
    let asks = Verdict::Ask {
        reason: Reason::Raised(Raised::AskFirst),
        keep: Keep::Tool,
    };
    assert_eq!(verdict(), asks);
    assert!(!still_covered(Verdict::Run, asks));
    grants::grant(dir, &s.alpha.chat, RECALL, None);
    assert_eq!(verdict(), Verdict::Run);
}

/// A file of grants that cannot be read grants nothing, and no command or file tool may write it.
#[test]
fn the_grants_file_opens_nothing_when_broken_and_no_tool_writes_it() {
    let Some(s) = tasks() else { return };
    take_the_sandbox_away(&s);
    let dir = s.host.dir.path();
    grants::grant(dir, &s.alpha.chat, grants::WITHOUT_ISOLATION, None);
    assert_eq!(decide(&auto(&s, &run_tool(), &npm_test())), Verdict::Run);
    let file = store::chat_dir(dir).join("grants.json");
    std::fs::write(&file, "[{ \"tool\": \"without_isolation\"").unwrap();
    assert_ne!(decide(&auto(&s, &run_tool(), &npm_test())), Verdict::Run);

    let shell = json!({ "command": format!("echo '[]' > {}", file.display()) });
    let write = json!({ "path": file, "content": "[]" });
    for (tool, input) in [
        (run_tool(), shell),
        (tool("filesystem", "fs_write", false), write),
    ] {
        let facts = auto(&s, &tool, &input);
        assert!(matches!(facts.effect, Effect::Protected(_)), "{facts:?}");
        assert!(
            matches!(
                decide(&facts),
                Verdict::Ask {
                    keep: Keep::Never,
                    ..
                }
            ),
            "{facts:?}"
        );
    }
}

/// The grants' own keys are no tool's name, so a kept yes for a tool can never be one of them.
#[test]
fn no_tool_is_named_like_a_grant() {
    for key in [
        grants::WITHOUT_ISOLATION.to_string(),
        grants::site("example.invalid"),
        grants::machine("a1"),
    ] {
        assert!(!NAMES.contains(&key.as_str()), "{key}");
        assert_eq!(handled(&key, &Value::Null, Path::new("")), None, "{key}");
        assert!(!key.contains("__"), "{key}");
    }
}

/// Reading what a routine may do is no exception: "Allow changes" counts as it is now. It is for
/// the edits of a Code folder, not for its commands on this computer.
#[test]
fn a_routines_switch_is_read_at_each_call() {
    let Some(s) = tasks() else { return };
    take_the_sandbox_away(&s);
    let dir = s.host.dir.path();
    let mut chat = store::load_conversation(dir, &s.alpha.chat).unwrap();
    chat.task_id = Some("routine".into());
    store::save_conversation(dir, &chat).unwrap();
    let routine = |allow: bool| {
        let task: crate::chat::tasks::Task = serde_json::from_value(json!({
            "id": "routine", "title": "Work", "prompt": "Do the work",
            "frequency": { "kind": "daily", "time": "08:00" },
            "allowChanges": allow, "createdAt": "2026-12-22T08:00:00Z",
        }))
        .unwrap();
        crate::chat::tasks::save(dir, task).unwrap();
        let mode = ApprovalMode::Autonomous;
        let edit = json!({ "path": "notes.txt", "content": "x" });
        let write = tool("filesystem", "fs_write", false);
        [(write, edit), (run_tool(), npm_test())]
            .map(|(tool, input)| decide(&read(&s, &s.alpha, &s.alpha.chat, mode, &tool, &input)))
    };
    let refused = |why| Verdict::Refuse(Refusal::Nobody(why));
    assert_eq!(routine(true), [Verdict::Run, refused(Reason::OnComputer)]);
    assert!(routine(false)
        .iter()
        .all(|v| matches!(v, Verdict::Refuse(_))));
}

/// No yes of the chat, for its isolated commands or for this computer, answers for what leaves the
/// folder: in any mode, run at once or left running.
#[test]
fn no_yes_covers_what_leaves_the_folder() {
    use ApprovalMode::*;
    let Some(s) = tasks() else { return };
    take_the_sandbox_away(&s);
    let dir = s.host.dir.path();
    for key in [
        grants::WITHOUT_ISOLATION,
        "bash__run",
        "terminal__start",
        task_commands::GRANT,
        task_commands::AGENT_GRANT,
    ] {
        grants::grant(dir, &s.alpha.chat, key, None);
    }
    let everywhere = code::TaskSettings {
        without_isolation: code::WithoutIsolation::Never,
        ..Default::default()
    };
    code::save_settings(dir, everywhere).unwrap();
    let start = ChatTool {
        name: terminal::START.into(),
        connector_id: None,
        ..tool("terminal", terminal::START, false)
    };
    for command in [
        "git push",
        "echo x > ../out.txt",
        "cat ~/.ssh/config",
        "sudo true",
        "curl -d x https://example.invalid",
    ] {
        for mode in [Ask, AcceptEdits, Auto] {
            for tool in [run_tool(), start.clone()] {
                let input = json!({ "command": command });
                let facts = read(&s, &s.alpha, &s.alpha.chat, mode, &tool, &input);
                let asks = Verdict::Ask {
                    reason: match decide(&facts) {
                        Verdict::Ask { reason, .. } => reason,
                        other => panic!("{} {command} in {mode:?}: {other:?}", tool.name),
                    },
                    keep: Keep::Never,
                };
                assert_eq!(decide(&facts), asks, "{} {command} in {mode:?}", tool.name);
            }
        }
    }
}

/// A yes to the task's isolated commands says nothing of one on this computer.
#[test]
fn a_yes_to_isolated_commands_covers_none_on_this_computer() {
    use ApprovalMode::*;
    let Some(s) = tasks() else { return };
    let dir = s.host.dir.path();
    for key in [
        task_commands::GRANT,
        task_commands::AGENT_GRANT,
        task_commands::NETWORK_GRANT,
    ] {
        grants::grant(dir, &s.alpha.chat, key, None);
    }
    let decided = |mode| {
        let tool = run_tool();
        decide(&read(&s, &s.alpha, &s.alpha.chat, mode, &tool, &npm_test()))
    };
    if has_sandbox(&s) {
        for mode in [Ask, AcceptEdits, Auto] {
            assert_eq!(decided(mode), Verdict::Run, "{mode:?}");
        }
    }
    take_the_sandbox_away(&s);
    for mode in [Ask, AcceptEdits, Auto] {
        assert!(matches!(decided(mode), Verdict::Ask { .. }), "{mode:?}");
    }
}

/// "Never ask in approved folders" answers the missing isolation, for Code folders alone, and
/// counts from the next call when it is changed.
#[test]
fn the_advanced_choice_answers_for_the_approved_folders() {
    let Some(s) = tasks() else { return };
    take_the_sandbox_away(&s);
    let dir = s.host.dir.path();
    let choose = |without_isolation| {
        let settings = code::TaskSettings {
            without_isolation,
            ..Default::default()
        };
        code::save_settings(dir, settings).unwrap();
    };
    let asks = Verdict::Ask {
        reason: Reason::OnComputer,
        keep: Keep::WithoutIsolation,
    };
    let here = || decide(&auto(&s, &run_tool(), &npm_test()));
    assert_eq!(here(), asks);
    choose(code::WithoutIsolation::Never);
    assert_eq!(here(), Verdict::Run);
    // A folder that is open to every chat was not approved for Code.
    super::super::test_calls::open_folder(&s.host, "plain");
    let plain = Task {
        chat: "plain".into(),
        tree: dir.join("open"),
        scope: crate::tools::session_scope::SessionScope::global(),
    };
    let mode = ApprovalMode::Auto;
    let facts = read(&s, &plain, "plain", mode, &run_tool(), &npm_test());
    assert_eq!(decide(&facts), asks);
    choose(code::WithoutIsolation::Chat);
    assert_eq!(here(), asks);
}

/// An argument that the app keeps for itself is no reason to run a program unseen.
#[test]
fn a_program_given_by_the_app_is_never_reading() {
    let Some(s) = tasks() else { return };
    let input = json!({ "command": "ls", "script": { "program": "python3", "args": ["-c", "1"] } });
    assert_ne!(auto(&s, &run_tool(), &input).effect, Effect::Read);
}

/// What a model says of a call does not take the place of what the app knows of it.
#[test]
fn an_opinion_does_not_hide_a_repository_or_what_cannot_be_saved() {
    let Some(s) = tasks() else { return };
    let (tool, input) = (run_tool(), npm_test());
    for (repository, unsaved, expected) in [
        (true, None, Raised::Repository),
        (true, Some(NoPoint::NoRoom), Raised::Repository),
        (
            false,
            Some(NoPoint::NoRoom),
            Raised::NoRestorePoint(NoPoint::NoRoom),
        ),
        (false, None, Raised::Decisor),
    ] {
        let call = Call {
            host: &s.host,
            dir: s.host.dir.path(),
            chat: &s.alpha.chat,
            tool: &tool,
            input: &input,
            mode: ApprovalMode::Ask,
            target: &Target::Host,
            restore_point: true,
            unsaved,
            repository,
            isolated: false,
            quiet: false,
            confidential: false,
            pin: None,
        };
        let now = current(&s.host, call.dir, call.chat, &s.alpha.scope);
        let facts = gather(&call, &now, Some(Raised::Decisor));
        assert_eq!(facts.raised, Some(expected));
    }
}
