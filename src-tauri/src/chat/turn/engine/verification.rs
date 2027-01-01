//! Evidence from one turn, before tool output is clipped or history compacted.

use super::*;
use crate::chat::code::{self, Unverified};
use crate::chat::context::UsageTotals;
use cortex_kernel::verify::source_file;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// Cancellation flag for callers that manage their own presentation.
pub(crate) async fn turn(
    host: &Arc<dyn Host>,
    request: &TurnRequest,
    cancel: watch::Receiver<bool>,
) -> Result<bool, ChatError> {
    assessed_turn(host, request, cancel)
        .await
        .map(|end| end == Finish::Cancelled)
}

pub(crate) async fn assessed_turn(
    host: &Arc<dyn Host>,
    request: &TurnRequest,
    cancel: watch::Receiver<bool>,
) -> Result<Finish, ChatError> {
    let run = uuid::Uuid::new_v4().to_string();
    let began = tokio::time::Instant::now();
    let outcome = traced_turn(host, request, cancel, &run).await;
    saving::ended(host, &request.conversation_id).await;
    if let Ok(dir) = host.config_dir() {
        let ending = match &outcome {
            Ok(Finish::Verified) => "done",
            Ok(Finish::Cancelled) => "cancelled",
            Ok(Finish::Unverified(_)) => "unverified",
            Ok(Finish::Stopped | Finish::Limited(_)) => "stopped",
            Err(_) => "error",
        };
        let took = began.elapsed().as_millis() as u64;
        crate::chat::traces::end_run(&dir, &run, ending, Some(took));
    }
    outcome
}

/// Opens the turn's run, under the one whose tool started it: a worker's.
pub(super) fn start_trace(
    config_dir: &Path,
    run: &str,
    request: &TurnRequest,
    agent: Option<&agents::Agent>,
) {
    use crate::chat::traces;
    let agent = agent.map(|a| a.id.as_str());
    let chat = &request.conversation_id;
    traces::start_run(config_dir, run, chat, agent, &request.model);
    if let Some(parent) = crate::chat::audit::run().filter(|parent| !parent.is_empty()) {
        traces::started_by(config_dir, run, &parent);
    }
}

pub(super) fn finish(
    mut steps: TurnSteps<'_>,
    max_steps: usize,
    usage_at_start: &UsageTotals,
) -> Result<(Conversation, Finish), ChatError> {
    let mut evidence = std::mem::take(&mut steps.evidence);
    evidence.tools = steps.offered.iter().map(|t| t.name.clone()).collect();
    // A limit or the stuck guard ended the turn: its own stop (R13.4a) says so, never a missing
    // check.
    let stopped = steps.limit;
    let conversation = limits::finish(steps, max_steps, usage_at_start)?;
    let finish = if let Some(reason) = stopped {
        Finish::Limited(reason)
    } else {
        evidence.finish(&conversation)
    };
    Ok((conversation, finish))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Finish {
    Verified,
    Unverified(Unverified),
    Limited(store::TurnLimit),
    Stopped,
    Cancelled,
}

/// What a turn changed in its code task's worktree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::chat::turn) enum Edit {
    /// Nothing, or this is not a code task.
    None,
    /// Only documents, settings or other files no test covers.
    Other,
    /// Source code, or files git could not name.
    Code,
}

#[derive(Default)]
pub(super) struct Evidence {
    /// Delegation and background process management can succeed without a patch.
    pub(super) direct_work: bool,
    tree: Option<(PathBuf, Option<String>)>,
    last_tree: Option<String>,
    configured_test: Option<String>,
    last_test: Option<i64>,
    /// The turn ran the tests, whatever came of it.
    pub(super) ran_tests: bool,
    /// The active code task as the turn found it: its check cannot change meanwhile.
    pub(super) task: Option<Box<code::CodeTask>>,
    /// What the app's own check found ([`super::attempt_check`]).
    pub(super) check: Option<code::AttemptCheck>,
    /// The turn was given its one correction after a failed check.
    pub(super) corrected: bool,
    /// The model was asked again since its last call, because its reply was a written call.
    pub(super) asked_again: bool,
    /// It gave no answer that can be read.
    pub(super) no_answer: bool,
    /// The tools offered to the model: only a call to one of them, written as text, is a
    /// pseudo-call.
    tools: Vec<String>,
}

impl Evidence {
    pub(super) fn start(dir: &Path, chat: &Conversation) -> Self {
        let Some(task) = code::task_of(dir, chat) else {
            return Self::default();
        };
        let config = task.environment.config.as_ref();
        let configured_test = config.and_then(|config| config.test.clone());
        let tree = {
            let path = PathBuf::from(&task.worktree);
            let before = code::capture(&path).ok();
            Some((path, before))
        };
        Self {
            tree,
            configured_test,
            task: (task.state == code::TaskState::Active).then(|| Box::new(task)),
            ..Self::default()
        }
    }

    /// An agent program runs its own tools, which the app does not see: only its answer is
    /// checked.
    pub(super) fn answer_only(self) -> Self {
        Self::default()
    }

    /// Compare a potentially mutating batch with the previous one, keeping the
    /// original snapshot for final verification.
    pub(super) fn tree_changed(&mut self) -> Option<bool> {
        let (path, before) = self.tree.as_ref()?;
        let now = code::capture(path).ok()?;
        let changed = self
            .last_tree
            .as_ref()
            .or(before.as_ref())
            .map(|previous| previous != &now);
        self.last_tree = Some(now);
        changed
    }

    pub(super) fn observe(&mut self, call: &ToolCall, output: &str) {
        let name = call.function.name.as_str();
        self.direct_work |= !matches!(
            name,
            builtins::DELEGATE | terminal::START | terminal::READ | terminal::STOP
        );
        if name != "bash__run" {
            return;
        }
        let Some(command) = call
            .function
            .arguments
            .get("command")
            .and_then(Value::as_str)
        else {
            return;
        };
        if !test_command(command)
            && self.configured_test.as_deref().map(str::trim) != Some(command.trim())
        {
            return;
        }
        self.ran_tests = true;
        // A run with no exit code (timed out, refused, failed to start) cannot confirm an
        // earlier pass, nor is it a failure of the tests.
        self.last_test = serde_json::from_str::<Value>(output)
            .ok()
            .and_then(|result| result["exit_code"].as_i64());
    }

    pub(super) fn finish(self, chat: &Conversation) -> Finish {
        let answer = chat
            .messages
            .last()
            .filter(|m| matches!(m, Message::Assistant(_)))
            .map(context::message_text)
            .unwrap_or_default();
        let edit = self.edit();
        let end = classify(&answer, &self.tools, edit, self.last_test);
        use Unverified::*;
        if self.no_answer {
            return Finish::Unverified(PseudoCall);
        }
        let end = match end {
            // The person asked how such calls are written.
            Finish::Unverified(PseudoCall) if asks_about_calls(chat) => {
                classify("An example.", &[], edit, self.last_test)
            }
            end => end,
        };
        if matches!(end, Finish::Unverified(Empty | PseudoCall | Announcement)) {
            return end;
        }
        match &self.check {
            Some(check) => checked(check),
            // The assistant's own passing run is held to the same rule.
            None if end == Finish::Verified && edit == Edit::Code && self.judges_changed() => {
                Finish::Unverified(TestsChanged)
            }
            None => end,
        }
    }

    /// Whether tests or their settings changed since the task began.
    fn judges_changed(&self) -> bool {
        self.task.as_ref().is_some_and(|task| {
            let dir = Path::new(&task.worktree);
            code::capture(dir).is_ok_and(|now| {
                let command = self.configured_test.as_deref().unwrap_or_default();
                !code::changed_judges(dir, &task.base_commit, &now, command).is_empty()
            })
        })
    }

    /// What the turn has changed so far.
    pub(super) fn edit(&self) -> Edit {
        match &self.tree {
            None => Edit::None,
            Some((path, before)) => edit_of(path, before.clone()),
        }
    }
}

/// What the app's own check says of the turn's work.
pub(super) fn checked(check: &code::AttemptCheck) -> Finish {
    use code::CheckOutcome::*;
    match check.outcome {
        Passed if check.judging_total == 0 => Finish::Verified,
        Passed => Finish::Unverified(Unverified::TestsChanged),
        Failed => Finish::Unverified(Unverified::TestsFailed),
        TimedOut | FilesMoved | NoSandbox | NotAllowed | NotFound | Error => {
            Finish::Unverified(Unverified::CheckIncomplete)
        }
    }
}

/// What changed in the worktree at `path` since the tree `before`.
pub(super) fn edit_of(path: &Path, before: Option<String>) -> Edit {
    let after = code::capture(path).ok();
    let (Some(before), Some(after)) = (before, after) else {
        return Edit::Code;
    };
    if before == after {
        return Edit::None;
    }
    match code::changed_paths(path, &before, &after) {
        Some(paths) if !paths.iter().any(|p| source_file(p)) => Edit::Other,
        _ => Edit::Code,
    }
}

/// How a turn ended that no limit stopped: its final `answer`, the tools it was offered, what it
/// changed and the exit of the last test it ran. Only edits to source code need a passing test;
/// a read-only answer, or an edit to documents, needs none.
pub(in crate::chat::turn) fn classify(
    answer: &str,
    tools: &[String],
    edit: Edit,
    last_test: Option<i64>,
) -> Finish {
    use Unverified::*;
    let reason = if answer.trim().is_empty() {
        Empty
    } else if pseudo_call(answer, tools) {
        PseudoCall
    } else if announcement(answer) {
        Announcement
    } else if edit != Edit::Code {
        return Finish::Verified;
    } else {
        match last_test {
            Some(0) => return Finish::Verified,
            Some(_) => TestsFailed,
            None => NoTest,
        }
    };
    Finish::Unverified(reason)
}

/// Words that open an announcement, with the actions that follow them. Short and specific on
/// purpose: a closing such as "Let me know if…" or "I'll be here" is an answer, and a false
/// "Needs you" costs the user more than a missed one.
const ANNOUNCERS: &[&str] = &[
    "let me ",
    "let's ",
    "i'll ",
    "i will ",
    "i am going to ",
    "i'm going to ",
    "now i'll ",
    "first, i'll ",
    "vou ",
    "deixa-me ",
    "deixe-me ",
    "voy a ",
    "déjame ",
    "je vais ",
    "laisse-moi ",
    "ich werde ",
    "lass mich ",
];
const ACTIONS: &[&str] = &[
    "check",
    "look",
    "inspect",
    "read",
    "open",
    "run",
    "search",
    "find",
    "start",
    "examine",
    "investigate",
    "explore",
    "review",
    "fix",
    "update",
    "create",
    "write",
    "implement",
    "try",
    "verify",
    "test",
    "analy",
    "add",
    "edit",
    "modify",
    "begin",
    "take a look",
    "get",
    "fetch",
    "see ",
    "list",
    "scan",
    "dig",
    "proceed",
    "continue",
    "go ahead", // en
    "verific",
    "ver ",
    "olhar",
    "analis",
    "procur",
    "correr",
    "execut",
    "abrir",
    "ler ",
    "começar",
    "corrigir",
    "criar",
    "tentar",
    "examin",
    "explorar",
    "revis",
    "busc",
    "leer",
    "empezar",
    "comenzar",
    "arreglar",
    "crear",
    "intentar",
    "vérifi",
    "regarder",
    "lancer",
    "ouvrir",
    "lire",
    "cherch",
    "commencer",
    "corriger",
    "créer",
    "essayer",
    "prüf",
    "überprüf",
    "anseh",
    "nachseh",
    "such",
    "ausführ",
    "öffn",
    "les",
    "schau",
];
// Arabic announcements open with the verb itself.
const ARABIC: &[&str] = &["سأفحص", "سأتحقق", "سأبحث", "سأقرأ", "سأبدأ"];

/// A one-sentence answer that only says what the assistant is about to do.
pub(super) fn announcement(answer: &str) -> bool {
    let text = answer.trim().to_lowercase().replace('’', "'");
    let sentence = text.trim_end_matches(['.', ':', '…', '!']);
    if text.chars().count() > 200
        || sentence.contains(['\n', '?', ':', '`'])
        || sentence.contains(". ")
        || sentence.contains("! ")
    {
        return false;
    }
    if ARABIC.iter().any(|p| sentence.starts_with(p)) {
        return true;
    }
    let Some(rest) = ANNOUNCERS.iter().find_map(|p| sentence.strip_prefix(p)) else {
        return false;
    };
    if rest.starts_with("know") || rest.starts_with("me know") {
        return false;
    }
    // "I'll check…:" or "…" is an announcement whatever the verb; otherwise the verb says so.
    text.ends_with([':', '…']) || text.ends_with("...") || {
        let rest = format!("{rest} ");
        let rest = rest
            .trim_start_matches("now ")
            .trim_start_matches("first ")
            .trim_start_matches("quickly ")
            .trim_start_matches("agora ")
            .trim_start_matches("primeiro ");
        ACTIONS.iter().any(|a| rest.starts_with(a))
            || (sentence.starts_with("ich werde ") && ACTIONS.iter().any(|a| sentence.contains(a)))
    }
}

/// The marks of a tool call written in a model's own wire format, which no answer starts with.
const CALL_MARKS: &[&str] = &[
    "[called tool",
    "<tool_call",
    "<function_call",
    "<function=",
    "<invoke ",
    "<invoke>",
    "<|python_tag|>",
    "<|tool_call",
    "[tool_calls]",
    "to=functions.",
];

/// An answer that is a tool call written as text: a model's call markup, or (in JSON or as
/// `name(args)`) a call to one of the `tools` the turn offered. JSON that names no offered tool
/// is an answer (an extraction, an example).
fn pseudo_call(answer: &str, tools: &[String]) -> bool {
    let text = answer.trim();
    // An announcement then the call, as some models write it.
    let text = text
        .split_once('\n')
        .filter(|(line, _)| announcement(line))
        .map_or(text, |(_, rest)| rest.trim());
    let body = text
        .strip_prefix("```")
        .and_then(|s| s.strip_suffix("```"))
        .map_or(text, |s| {
            s.split_once('\n').map_or(s, |(_, body)| body).trim()
        });
    let lower = body.to_lowercase();
    if CALL_MARKS.iter().any(|mark| lower.starts_with(mark)) || written_call(answer) {
        return true;
    }
    let offered = |name: &str| {
        let name = name.trim().trim_start_matches("functions.");
        !name.is_empty() && tools.iter().any(|t| t == name)
    };
    if let Ok(value) = serde_json::from_str::<Value>(body) {
        let call = value.as_array().and_then(|a| a.first()).unwrap_or(&value);
        let call = call
            .get("tool_calls")
            .and_then(|c| c.get(0))
            .or_else(|| call.get("function_call"))
            .unwrap_or(call);
        let call = call.get("function").unwrap_or(call);
        return ["name", "tool", "tool_name"]
            .iter()
            .filter_map(|key| call.get(key).and_then(Value::as_str))
            .any(offered);
    }
    let Some((name, args)) = body.split_once(['(', '{']) else {
        return false;
    };
    !body.contains('\n') && offered(name) && args.ends_with([')', '}'])
}

/// Whether `text` holds a tool call in a model's wire format, wherever it stands: a mark and what a
/// call has after it. Not one in a code block, between backticks or in quotation marks, which is an
/// example.
pub(super) fn written_call(text: &str) -> bool {
    static CODE: LazyLock<Regex> = LazyLock::new(|| regex(r"(?s)```.*?(?:```|$)|`[^`\n]+`"));
    static CALL: LazyLock<Regex> = LazyLock::new(|| {
        regex(
            r#"(?i)(?:^|[^"'“‘«„])(?:\[called tool [\w.:-]+ with \{|<(?:tool_call|function_call)>\s*[{<]|<function=[\w.:-]+>|<invoke name=|<\|(?:python_tag|tool_call\w*)\|>|\[tool_calls\]\s*[\[{]|to=functions\.\w)"#,
        )
    });
    CALL.is_match(&CODE.replace_all(text, " "))
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

/// Whether the message this turn answers speaks of tool calls as text, in any of the app's languages.
fn asks_about_calls(chat: &Conversation) -> bool {
    static ABOUT: LazyLock<Regex> = LazyLock::new(|| {
        regex(
            r"(?i)(?:tool|function)s?[ _-]?(?:call|use\b|aufruf)|called tool|<invoke|python_tag|chamadas? (?:de|a|à|da)s? (?:ferramenta|fun[cç])|llamadas? (?:a|de) (?:las? )?(?:herramienta|funci)|appels? (?:d.outil|de fonction)|(?:werkzeug|funktions)aufruf|استدعاء",
        )
    });
    let asked = store::last_prompt(chat).and_then(|at| chat.messages.get(at));
    asked.is_some_and(|asked| ABOUT.is_match(&context::message_text(asked)))
}

/// Whether the chat's last reply is a call written as text, to one of `tools` or in a model's own
/// format, which the person did not ask to see. One in a code block is an example.
pub(super) fn writes_a_call(chat: &Conversation, tools: &[String]) -> bool {
    let text = chat.messages.last().map(context::message_text);
    let text = text.unwrap_or_default();
    let call = written_call(&text) || !text.trim().starts_with("```") && pseudo_call(&text, tools);
    call && !asks_about_calls(chat)
}

// Only a command with an attributable exit status counts. In particular `echo npm test`
// and `npm test || true` cannot supply a passing result; `cargo test | tail` reports `tail`'s.
fn test_command(command: &str) -> bool {
    // Redirections change where output goes, not the exit status.
    let command = command
        .replace("2>&1", " ")
        .replace(">&2", " ")
        .replace("&>", ">");
    let command = command.trim().rsplit("&&").next().unwrap_or_default();
    if command.contains([';', '|', '\n', '&']) {
        return false;
    }
    let mut words: Vec<&str> = command
        .split_whitespace()
        .skip_while(|w| w.contains('='))
        .collect();
    // Wrappers that pass the program's exit status on.
    loop {
        match words.as_slice() {
            ["env" | "nice" | "time" | "command" | "xvfb-run", ..] => {
                words.remove(0);
                while words
                    .first()
                    .is_some_and(|w| w.starts_with('-') || w.contains('='))
                {
                    words.remove(0);
                }
            }
            ["timeout", ..] => {
                words.remove(0);
                while words.first().is_some_and(|w| w.starts_with('-')) {
                    words.remove(0);
                }
                if !words.is_empty() {
                    words.remove(0);
                }
            }
            ["uv" | "poetry" | "pipenv" | "pdm" | "hatch", "run", ..] | ["bundle", "exec", ..] => {
                words.drain(..2);
            }
            _ => break,
        }
    }
    let Some((program, args)) = words.split_first() else {
        return false;
    };
    let program = program.rsplit(['/', '\\']).next().unwrap_or_default();
    let script = |a: Option<&&str>| a.is_some_and(|a| *a == "t" || a.starts_with("test"));
    match program {
        "pytest" | "pytest-3" | "py.test" | "jest" | "vitest" | "ctest" | "phpunit" | "rspec"
        | "tox" | "nox" | "mocha" => true,
        "python" | "python3" | "py" => args
            .windows(2)
            .any(|w| matches!(w, ["-m", "pytest" | "unittest"])),
        "node" => args.first() == Some(&"--test"),
        "npx" | "bunx" | "pnpx" => matches!(args.first(), Some(&"jest" | &"vitest" | &"mocha")),
        "cargo" => script(args.first()) || matches!(args, ["nextest", "run", ..]),
        "npm" | "pnpm" | "yarn" | "bun" => {
            script(args.first()) || (args.first() == Some(&"run") && script(args.get(1)))
        }
        "go" | "dotnet" | "make" | "mvn" | "gradle" | "gradlew" | "deno" | "mix" | "swift"
        | "bazel" | "zig" | "flutter" | "dart" => {
            script(args.first())
                || (args.first() == Some(&"run") && script(args.get(1)))
                || matches!(args, ["build", "test", ..])
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Unverified::*;

    fn tools() -> Vec<String> {
        vec!["bash__run".into(), "read_file".into()]
    }

    fn answer(text: &str) -> Finish {
        classify(text, &tools(), Edit::None, None)
    }

    #[test]
    fn final_answer_only() {
        for (text, reason) in [
            (" \n", Empty),
            ("Let me check the file:", Announcement),
            ("I'll run the tests now.", Announcement),
            ("Vou verificar.", Announcement),
            ("Voy a revisar el archivo…", Announcement),
            ("Je vais vérifier le fichier.", Announcement),
            ("Ich werde die Datei prüfen.", Announcement),
            ("<tool_call>bash</tool_call>", PseudoCall),
            ("read_file(path='src')", PseudoCall),
            (r#"{"name":"bash__run","arguments":{}}"#, PseudoCall),
            (
                "```json\n{\"name\": \"bash__run\", \"arguments\": {\"command\": \"ls\"}}\n```",
                PseudoCall,
            ),
            (
                "Let me list the files:\n<function=bash__run>{\"command\":\"ls\"}</function>",
                PseudoCall,
            ),
        ] {
            assert_eq!(
                classify(text, &tools(), Edit::Code, Some(0)),
                Finish::Unverified(reason),
                "{text}"
            );
        }
    }

    #[test]
    fn ordinary_answers_are_not_flagged() {
        for text in [
            "The entry point is main.",
            "Done.",
            "Done",
            "Yes.",
            "Let me check. It is empty.",
            "Example:\nread_file('src')",
            "Let me know if you need anything else.",
            "Let me know if you'd like me to make any changes",
            "I'll be here if you need more help.",
            "I'll leave the configuration as it is, since it already works.",
            "I will.",
            "Vou deixar assim.",
            "Je vais bien, merci.",
            "Fixed the off-by-one in `parse` and added a test; all 42 tests pass.",
            "Run `cargo test` to check it.",
            "I'll check: the file is empty.",
            // An answer in JSON (an extraction, an example) names no offered tool.
            r#"{"name": "Ada", "arguments": ["x", "y"]}"#,
            "```json\n{\"tool\": \"eslint\", \"parameters\": {\"fix\": true}}\n```",
            r#"[{"name": "get_weather", "arguments": {"city": "Lisbon"}}]"#,
            "print(read(x))",
            "bash(1) is the manual page section for user commands.",
            "Aqui está o resumo: tudo correu bem.",
            "تم إصلاح الخطأ وجميع الاختبارات ناجحة.",
            "修复了解析错误，所有测试都通过了。",
        ] {
            assert_eq!(answer(text), Finish::Verified, "{text}");
        }
    }

    #[test]
    fn a_written_call_is_found_wherever_it_stands_and_an_example_is_not_one() {
        for text in [
            "I repeat the game with more room:[called tool canvas with {\"id\":\"a\"}]",
            "Now:\n\n[called tool canvas with {\"id\":\"a",
            "Here it is.\n<tool_call>\n{\"name\":\"x\"}</tool_call>",
            "One more. <function=bash__run>{\"command\":\"ls\"}",
            "Done. [TOOL_CALLS] [{\"name\":\"x\"}]",
        ] {
            assert!(written_call(text), "{text}");
            assert_eq!(answer(text), Finish::Unverified(PseudoCall), "{text}");
        }
        for text in [
            "Earlier calls show as `[called tool canvas with {}]` there.",
            "It wrote “[called tool canvas with {…}]” and stopped.",
            "For example:\n```\n[called tool canvas with {\"id\":1}]\n```\nThat is all.",
            "It said [called tool] and moved on.",
            "Put the text in <tool_call> tags.",
        ] {
            assert!(!written_call(text), "{text}");
            assert_eq!(answer(text), Finish::Verified, "{text}");
        }
    }

    #[test]
    fn only_code_edits_need_a_passing_test() {
        assert_eq!(
            classify("Done", &[], Edit::Code, None),
            Finish::Unverified(NoTest)
        );
        assert_eq!(
            classify("Done", &[], Edit::Code, Some(1)),
            Finish::Unverified(TestsFailed)
        );
        assert_eq!(classify("Done", &[], Edit::Code, Some(0)), Finish::Verified);
        // Documents and settings: no test to run, and a failing suite is not theirs.
        for last in [None, Some(1)] {
            assert_eq!(classify("Done", &[], Edit::Other, last), Finish::Verified);
        }
        assert!(!NoTest.blocks() && TestsFailed.blocks() && Announcement.blocks());
    }

    fn git(path: &Path, args: &[&str]) {
        assert!(cortex_machines::task_shell::host_git_at(path)
            .args(args)
            .status()
            .unwrap()
            .success());
    }

    #[test]
    fn a_code_task_uses_real_exits_and_only_this_turns_changes() {
        use rig_core::completion::message::{ToolFunction, ToolName};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        git(path, &["init", "-q"]);
        let mut chat = Conversation::new("chat".into(), None, None);
        chat.messages.push(Message::assistant("Done"));
        let start = || Evidence {
            tree: Some((path.into(), Some(code::capture(path).unwrap()))),
            ..Default::default()
        };
        // Documents only: no test needed.
        let mut evidence = start();
        std::fs::write(path.join("NOTES.md"), "notes").unwrap();
        assert_eq!(evidence.finish(&chat), Finish::Verified);
        evidence = start();
        assert_eq!(evidence.tree_changed(), Some(false));
        std::fs::write(path.join("new.rs"), "fn main() {}").unwrap();
        assert_eq!(evidence.tree_changed(), Some(true));
        assert_eq!(evidence.tree_changed(), Some(false));
        let call = |cmd: &str| {
            ToolCall::from_wire(
                "id",
                ToolFunction::new(
                    ToolName::new("bash__run").unwrap(),
                    serde_json::json!({"command":cmd}),
                ),
            )
        };
        evidence.observe(&call("cargo test"), r#"{"exit_code":0}"#);
        evidence.observe(&call("cargo test 2>&1"), r#"{"exit_code":101}"#);
        evidence.observe(&call("git status"), r#"{"exit_code":0}"#);
        assert_eq!(evidence.last_test, Some(101));
        // A run that timed out or was refused confirms nothing.
        evidence.observe(&call("cargo test"), "command timed out after 1000ms");
        assert_eq!(evidence.last_test, None);
        evidence.observe(&call("cargo test"), r#"{"exit_code":101}"#);
        assert_eq!(evidence.finish(&chat), Finish::Unverified(TestsFailed));
        let review = start();
        assert_eq!(review.finish(&chat), Finish::Verified);
    }

    #[test]
    fn test_commands_are_recognised_by_their_exit() {
        for cmd in [
            "cargo test --workspace",
            "cargo test --workspace 2>&1",
            "cargo nextest run",
            "npm test",
            "npm run test:unit",
            "pnpm test",
            "python3 -B -m unittest",
            "cd app && pytest",
            "timeout 600 cargo test",
            "RUST_BACKTRACE=1 cargo test -p x",
            "uv run pytest -q",
            "go test ./...",
            "zig build test",
        ] {
            assert!(test_command(cmd), "{cmd}");
        }
        for cmd in [
            "echo npm test",
            "cat tests.rs",
            "npm test || true",
            "cargo test | tail -20",
            "cargo test; echo done",
            "npm run build",
            "cargo build",
        ] {
            assert!(!test_command(cmd), "{cmd}");
        }
    }
}
