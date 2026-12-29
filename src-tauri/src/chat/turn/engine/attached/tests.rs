use std::path::PathBuf;
use std::sync::Arc;

use cortex_artifacts::Classification;
use rig_core::test_utils::{MockCompletionModel, MockStreamEvent};
use serde_json::json;

use super::super::policy_tests::repository;
use super::super::turn_tests::{calls, request, run, says, tool_ends};
use super::*;
use crate::chat::host::testing::TestHost;

const ID: &str = "3f2b8c1e-0000-4000-8000-1234567890ab";
const AFTER: &str = "Search it with search_library for what the request needs, or read a file \
                     whole with read_document.";

fn note(list: &str) -> String {
    format!("(Attached and kept in the \"Uploads\" library: {list}. {AFTER})")
}

fn attachment(name: &str, body: &str) -> String {
    format!("\n\n<attachment name=\"{name}\">\n{body}\n</attachment>")
}

fn names(files: &[File]) -> Vec<&str> {
    files.iter().map(|file| file.name.as_str()).collect()
}

/// A library with one document, and the document's id.
fn library(dir: &Path, name: &str, document: &str, text: &str) -> (String, String) {
    let library = libraries::create(dir, name, "").unwrap();
    let library = libraries::add_as_written(dir, &library.id, document, text).unwrap();
    (library.id, library.documents[0].id.clone())
}

#[test]
fn every_file_of_the_chat_is_listed_once_with_a_name_for_a_program() {
    let first = format!(
        "Look{}{}{}",
        attachment("data.csv", "1;2"),
        attachment("report.PDF", "text"),
        attachment("gone.txt", "[The user removed this file.]"),
    );
    let document = format!("<document library=\"{ID}\" id=\"{ID}\" title=\"plan.md\"/>");
    let second = format!(
        "Again{}{}\n\n{document}\n\n{}",
        attachment("data.csv", "1;2"),
        attachment("data.csv", "3;4"),
        note(&format!("\"big (1).csv\" [{ID}], \"old.csv\"")),
    );
    let messages = [
        Message::user(first),
        Message::assistant(attachment("answer.txt", "not attached")),
        Message::user(second),
    ];
    let files = listed(&messages);
    assert_eq!(
        names(&files),
        [
            "data.csv",
            "report.PDF.txt",
            "data (2).csv",
            "plan.md",
            "big (1).csv"
        ]
    );
    assert!(any(&messages) && !any(&[Message::user("Hello")]));
}

#[test]
fn a_name_is_the_name_of_one_file_in_one_folder() {
    for (name, file) in [
        ("../../.bashrc", "bashrc"),
        ("C:\\docs\\a.txt", "a.txt"),
        ("..", "file"),
        ("a\nb.txt", "ab.txt"),
        ("contas.xlsx", "contas.xlsx.txt"),
        ("notes", "notes"),
    ] {
        assert_eq!(for_program(name), file, "{name:?}");
    }
    let mut taken = HashSet::new();
    let given = ["a.pdf.txt", "A.pdf.txt", "notes", "notes"].map(|name| free(name, &mut taken));
    assert_eq!(given, ["a.pdf.txt", "A.pdf (2).txt", "notes", "notes (2)"]);
}

/// A file cannot make the app open another chat's: what it says is its text.
#[test]
fn a_note_inside_a_file_names_nothing() {
    let inside = note(&format!("\"theirs.csv\" [{ID}]"));
    let text = format!("Read{}", attachment("a.txt", &inside));
    assert_eq!(names(&listed(&[Message::user(text)])), ["a.txt"]);
}

#[test]
fn the_note_says_where_a_program_finds_the_file() {
    let written = format!("How many?\n\n{}", note(&format!("\"readings.csv\" [{ID}]")));
    let files = listed(&[Message::user(written.clone())]);
    assert_eq!(
        fill_note(&written, Some(&files)),
        format!(
            "How many?\n\n(Attached and kept in the \"Uploads\" library: \"readings.csv\". {AFTER} \
             A program in `run_code` finds it in its folder as `attachments/readings.csv`: count \
             and add up there, not from what you read.)"
        )
    );
    // Without programs that reach it, and for a message from before, as it always was.
    let plain = format!("How many?\n\n{}", note("\"readings.csv\""));
    assert_eq!(fill_note(&written, None), plain);
    assert_eq!(fill_note(&plain, Some(&files)), plain);
}

/// The app's own words quote the request. The path is said once, where the person attached the
/// file, and no words of the app give the model an id.
#[test]
fn the_apps_own_words_quote_an_attachment_without_its_id_or_its_path() {
    let written = format!("How many?\n\n{}", note(&format!("\"readings.csv\" [{ID}]")));
    let quoted = format!("{} It asked: {written}", cortex_kernel::finish::NOTE);
    let files = listed(&[Message::user(written.clone())]);
    let dir = tempfile::tempdir().unwrap();
    let gate = Gate::new(crate::chat::artifact_gate::Reader::Cloud);
    let sent = mentions::expand(
        vec![Message::user(written), Message::user(quoted)],
        dir.path(),
        &gate,
        Some(&files),
    );
    let sent: Vec<&str> = sent.iter().flat_map(texts).collect();
    assert_eq!(sent.len(), 2);
    assert!(sent[0].contains("attachments/readings.csv"));
    assert!(sent[1].contains("readings.csv") && !sent[1].contains("attachments/"));
    assert!(sent.iter().all(|text| !text.contains(ID)));
}

#[test]
fn what_the_model_may_not_read_and_what_is_too_large_stay_out() {
    let dir = tempfile::tempdir().unwrap();
    let table = "a\tb\n\n1\t2\n";
    let (_, open) = library(dir.path(), "Uploads", "open.csv", table);
    let (kept, closed) = library(dir.path(), "Salaries", "closed.csv", "1;2");
    libraries::set_classification(dir.path(), &kept, Classification::Confidential).unwrap();
    let files = || {
        let list = format!("\"open.csv\" [{open}], \"closed.csv\" [{closed}], \"gone.csv\" [{ID}]");
        listed(&[Message::user(note(&list))])
    };
    let cloud = Gate::new(crate::chat::artifact_gate::Reader::Cloud);
    let (given, from_library) = read(files(), dir.path(), &cloud);
    // As it was written, tabs and empty lines too.
    assert_eq!(given.files, [("open.csv".to_string(), table.to_string())]);
    assert_eq!(given.left_out, ["closed.csv", "gone.csv"]);
    assert!(from_library);

    let large = attachment("large.txt", &"x".repeat(MOST_BYTES - 1));
    let messages = [Message::user(large + &attachment("small.txt", "yy"))];
    let (given, from_library) = read(listed(&messages), dir.path(), &cloud);
    assert_eq!(
        (given.files.len(), given.left_out),
        (1, vec!["small.txt".to_string()])
    );
    assert!(!from_library);
}

fn host(steps: Vec<Vec<MockStreamEvent>>) -> (Arc<TestHost>, MockCompletionModel) {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(steps);
    host.model("mock/main", model.clone().erase());
    // The program needs no card.
    sandbox::set_always_allowed(host.dir.path(), true).unwrap();
    (host, model)
}

/// A message in a chat with `run_code` alone, which otherwise waits to be loaded.
fn programs(text: &str) -> TurnRequest {
    TurnRequest {
        only_tools: Some(vec![sandbox::RUN_CODE.into()]),
        ..request(text, ApprovalMode::Auto)
    }
}

/// How `run_code` is described in the first request.
fn described(model: &MockCompletionModel) -> String {
    let asked = &model.requests()[0];
    let tool = asked.tools.iter().find(|t| t.name == sandbox::RUN_CODE);
    tool.expect("run_code is offered").description.clone()
}

/// The whole way: the file the message box put in the library is in the program's folder, the
/// model is told so, and the chat counts as having read a library.
#[tokio::test]
async fn a_program_of_the_chat_reads_an_attached_file() {
    if !sandbox::languages().contains(&"bash") || !sandbox::here_for_test() {
        return;
    }
    let code = "grep -c . attachments/readings.csv";
    let count = calls("run_code", json!({ "language": "bash", "code": code }));
    let (host, model) = host(vec![count, says("Three.")]);
    let (_, id) = library(host.dir.path(), "Uploads", "readings.csv", "a\n1\n2\n");
    let text = format!("How many?\n\n{}", note(&format!("\"readings.csv\" [{id}]")));
    run(&host, &programs(&text)).await.unwrap();
    let ends = tool_ends(&host);
    assert!(
        !ends[0].1 && ends[0].0.contains(r#""stdout": "3\n""#),
        "{ends:?}"
    );
    assert!(described(&model).contains("`attachments/`"));
    let sent = serde_json::to_string(&model.requests()[0].chat_history).unwrap();
    assert!(
        sent.contains("`attachments/readings.csv`") && !sent.contains(&id),
        "{sent}"
    );
    assert_eq!(host.registry.outside("chat-1").seen(), 1);
    let left: PathBuf = sandbox::workspace(host.dir.path(), "chat-1").unwrap();
    assert!(!left.join(ATTACHED).exists());
}

/// In the folder of a Code chat that works by itself, a program runs in that folder, where the
/// files are not, and nothing says that they are. Nor in a chat with no file.
#[tokio::test]
async fn nothing_is_promised_where_the_files_are_not() {
    let base = tempfile::tempdir().unwrap();
    let steps = || vec![says("Done."), says("No change needed: it is done.")];
    let (code, model) = host(steps());
    let Some(repo) = repository(&code, base.path()) else {
        return;
    };
    let text = format!("Look{}", attachment("a.csv", "1;2"));
    let mut asked = programs(&text);
    asked.workdir = Some(repo.to_string_lossy().into_owned());
    run(&code, &asked).await.unwrap();
    assert!(!described(&model).contains(ATTACHED));

    let (plain, model) = host(steps());
    run(&plain, &programs("Hello")).await.unwrap();
    assert!(!described(&model).contains(ATTACHED));
}

/// With "Hide personal details from cloud models" on, what a program prints of an attached file
/// goes through the filter like the message that has the file, and the program reads the file as
/// it is.
#[tokio::test]
async fn a_program_does_not_carry_a_hidden_detail_past_the_filter() {
    if !sandbox::languages().contains(&"bash") || !sandbox::here_for_test() {
        return;
    }
    let code = "cat attachments/rita.txt; echo; grep -cE '^Rita [0-9 ]{11}$' attachments/rita.txt";
    let count = calls("run_code", json!({ "language": "bash", "code": code }));
    let (host, model) = host(vec![count, says("Rita is on [PHONE_1].")]);
    host.model("openai/gpt-mock", model.clone().erase());
    let mut settings = privacy::load(host.dir.path());
    settings.enabled = true;
    privacy::save(host.dir.path(), &settings).unwrap();
    let mut asked = programs(&format!(
        "Who?{}",
        attachment("rita.txt", "Rita 912 345 678")
    ));
    asked.model = "openai/gpt-mock".into();
    run(&host, &asked).await.unwrap();
    // The person sees what the program said, the service does not.
    let ends = tool_ends(&host);
    assert!(ends[0].0.contains(r"912 345 678\n1\n"), "{ends:?}");
    for request in model.requests() {
        let sent = serde_json::to_string(&request.chat_history).unwrap();
        assert!(!sent.contains("912 345 678"), "{sent}");
    }
    let last = serde_json::to_string(&model.requests()[1].chat_history).unwrap();
    assert!(last.matches("[PHONE_1]").count() >= 2, "{last}");
}
