//! The turn-preparation baseline (docs/performance.md): a profile seeded with a fixed amount of
//! everything a turn's system prompt reads, and a scripted chat whose turns are timed and whose
//! file reads are counted from the engine's own `turn prepared in …` log line.
//!
//! `perf_baseline_turn` is ignored so `cargo test` stays fast; run it with `--release`:
//! `cargo test --release --features cortex/test-utils -p cortex perf_baseline -- --ignored --nocapture`.

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::ThreadId;

use rig_core::completion::Usage;
use rig_core::test_utils::{mock_final, MockCompletionModel, MockStreamEvent};

use super::*;
use crate::chat::host::testing::TestHost;

const MODEL: &str = "mock/main";
const CHAT: &str = "chat-1";
const PROJECT: &str = "perf-project";
/// The fixture's size, as docs/performance.md states it.
const OTHER_CHATS: usize = 8;
const MESSAGES_PER_CHAT: usize = 40;
const MEMORIES: usize = 200;
const PAGES: usize = 30;
const SKILLS: usize = 20;
const LIBRARIES: usize = 5;
const CANVASES: usize = 60;
const CANVAS_CHATS: usize = 10;
const INSTRUCTION_CHARS: usize = 40_000;
const MEASURED_TURNS: usize = 10;

/// Deterministic filler text of exactly `chars` characters; `seed` varies the words so that
/// memories and pages are not all the same fact.
fn filler(seed: usize, chars: usize) -> String {
    const WORDS: &[&str] = &[
        "local", "model", "project", "answer", "budget", "report", "garden", "invoice", "travel",
        "meeting", "draft", "review", "summary", "client", "schedule", "library", "canvas",
        "memory", "notes", "plan",
    ];
    let mut out = String::with_capacity(chars + 16);
    let mut i = seed;
    while out.len() < chars {
        out.push_str(WORDS[i % WORDS.len()]);
        out.push(' ');
        i = i.wrapping_mul(31).wrapping_add(7);
    }
    out.truncate(chars);
    out
}

/// What [`seed_profile`] wrote, for tests that check or use it.
pub(super) struct Fixture {
    pub project: String,
    pub chat: String,
}

/// Seeds `dir` with the baseline profile: a project that shares its chats, 8 other chats of 40
/// messages in it, 200 memories, 30 knowledge pages, 20 skills, 5 libraries, 60 canvases over 10
/// chats (the measured one among them) and 40 KB of standing instructions.
pub(super) fn seed_profile(dir: &Path) -> Fixture {
    store::save_projects(
        dir,
        &[Project {
            id: PROJECT.into(),
            name: "Perf project".into(),
            instructions: filler(1, 2_000),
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
    store::save_instructions(
        dir,
        &Instructions {
            tone: String::new(),
            custom: filler(2, INSTRUCTION_CHARS),
            name: "Perf".into(),
        },
    )
    .unwrap();
    let mut chats = Vec::new();
    for c in 0..OTHER_CHATS {
        let id = format!("perf-chat-{c}");
        let mut conversation =
            Conversation::new(id.clone(), Some(PROJECT.into()), Some(MODEL.into()));
        conversation.title = format!("Perf chat {c}");
        for m in 0..MESSAGES_PER_CHAT {
            let text = filler(c * 100 + m, 600);
            conversation.messages.push(if m % 2 == 0 {
                Message::user(text)
            } else {
                Message::assistant(text)
            });
        }
        // A card, as a finished turn leaves, so the siblings' section is in the measured prompt.
        conversation.card = crate::chat::chat_cards::extract(&conversation);
        store::save_conversation(dir, &conversation).unwrap();
        chats.push(id);
    }
    let mut memories = memory::load(dir);
    for m in 0..MEMORIES {
        memory::add(
            &mut memories,
            &format!("Fact {m}: {}", filler(m, 120)),
            "user",
        )
        .unwrap();
    }
    memory::save(dir, &memories).unwrap();
    for p in 0..PAGES {
        knowledge::write(
            dir,
            None,
            &format!("Page {p}"),
            &filler(p, 3_000),
            "user",
            &[],
        )
        .unwrap();
    }
    for s in 0..SKILLS {
        skills::save(
            dir,
            &format!("perf-skill-{s:02}"),
            &format!("Use for perf task {s}: {}", filler(s, 80)),
            &filler(s, 1_500),
        )
        .unwrap();
    }
    for l in 0..LIBRARIES {
        libraries::create(dir, &format!("Library {l}"), &filler(l, 100)).unwrap();
    }
    // The measured chat, its project's chats and one outside it hold the canvases.
    let canvas_chats: Vec<String> = std::iter::once(CHAT.to_string())
        .chain(chats.iter().cloned())
        .chain(std::iter::once("perf-loose-chat".to_string()))
        .take(CANVAS_CHATS)
        .collect();
    for k in 0..CANVASES {
        let owner = &canvas_chats[k % canvas_chats.len()];
        canvas::write(
            dir,
            owner,
            None,
            Some(&format!("Canvas {k}")),
            &filler(k, 2_000),
            "assistant",
        )
        .unwrap();
    }
    Fixture {
        project: PROJECT.into(),
        chat: CHAT.into(),
    }
}

/// One `turn prepared in …` line, parsed.
#[derive(Debug, Clone, Copy)]
pub(super) struct Prepared {
    pub ms: f64,
    pub reads: u64,
    pub prompt_chars: u64,
    pub tools: u64,
}

fn parse(line: &str) -> Option<Prepared> {
    // "turn prepared in 12.34 ms (56 reads, 7890 prompt chars, 12 tools)"
    let rest = line.strip_prefix("turn prepared in ")?;
    let (ms, rest) = rest.split_once(" ms (")?;
    let numbers: Vec<u64> = rest
        .split([',', ')'])
        .filter_map(|p| p.split_whitespace().next()?.parse().ok())
        .collect();
    Some(Prepared {
        ms: ms.parse().ok()?,
        reads: *numbers.first()?,
        prompt_chars: *numbers.get(1)?,
        tools: *numbers.get(2)?,
    })
}

/// Keeps the `turn prepared` lines and a turn's warnings with the thread that logged them. A
/// scripted turn under `#[tokio::test]` runs on the test's own thread, so each test reads only
/// its own lines.
pub(super) struct Capture(Mutex<Vec<(ThreadId, String)>>);

impl log::Log for Capture {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Debug
    }

    fn log(&self, record: &log::Record) {
        let text = record.args().to_string();
        let of_a_turn = record.target().starts_with("cortex_lib::chat::turn");
        if text.starts_with("turn prepared in ")
            || (of_a_turn && record.level() <= log::Level::Info)
        {
            self.0
                .lock()
                .unwrap()
                .push((std::thread::current().id(), text));
        }
    }

    fn flush(&self) {}
}

pub(super) fn capture() -> &'static Capture {
    static CAPTURE: OnceLock<Capture> = OnceLock::new();
    let capture = CAPTURE.get_or_init(|| Capture(Mutex::new(Vec::new())));
    if log::set_logger(capture).is_ok() {
        log::set_max_level(log::LevelFilter::Debug);
    }
    capture
}

/// What this thread has logged so far, of what is kept.
pub(super) fn logged_here() -> Vec<String> {
    let me = std::thread::current().id();
    let lines = capture().0.lock().unwrap();
    let mine = lines.iter().filter(|(thread, _)| *thread == me);
    mine.map(|(_, line)| line.clone()).collect()
}

/// This thread's `turn prepared` lines so far, parsed.
pub(super) fn prepared_here() -> Vec<Prepared> {
    logged_here()
        .iter()
        .filter_map(|line| parse(line))
        .collect()
}

fn host_answering(turns: usize) -> Arc<TestHost> {
    let host = Arc::new(TestHost::new());
    let script = (0..turns).map(|_| {
        vec![
            MockStreamEvent::text("ok"),
            MockStreamEvent::FinalResponse(mock_final(Usage::default())),
        ]
    });
    host.model(
        MODEL,
        MockCompletionModel::from_stream_turns(script.collect::<Vec<_>>()).erase(),
    );
    host
}

fn turn_request(text: &str, project: Option<&str>) -> TurnRequest {
    TurnRequest {
        conversation_id: CHAT.into(),
        text: text.into(),
        model: MODEL.into(),
        project_id: project.map(String::from),
        ..TurnRequest::default()
    }
}

async fn run_turn(host: &Arc<TestHost>, request: &TurnRequest) {
    let cancel = host
        .state
        .begin(&request.conversation_id)
        .expect("no turn running");
    let dyn_host: Arc<dyn Host> = host.clone();
    let outcome = turn(&dyn_host, request, cancel).await;
    host.state.finish(&request.conversation_id);
    assert_eq!(outcome.map_err(String::from), Ok(false));
}

/// Nearest-rank percentile of `values` (sorted here).
fn percentile(values: &[f64], p: f64) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let rank = ((p * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len());
    sorted[rank - 1]
}

#[test]
fn perf_fixture_builds_a_full_profile() {
    let dir = tempfile::tempdir().unwrap();
    let fixture = seed_profile(dir.path());
    let config = dir.path();
    let projects = store::load_projects(config);
    assert!(projects
        .iter()
        .any(|p| p.id == fixture.project && p.share_mode == store::ShareMode::Cards));
    let chats: Vec<_> = store::list_conversations(config)
        .into_iter()
        .filter(|c| c.project_id.as_deref() == Some(fixture.project.as_str()))
        .collect();
    assert_eq!(chats.len(), OTHER_CHATS);
    for chat in &chats {
        let c = store::load_conversation(config, &chat.id).unwrap();
        assert_eq!(c.messages.len(), MESSAGES_PER_CHAT);
    }
    assert_eq!(memory::load(config).items.len(), MEMORIES);
    assert_eq!(knowledge::load(config).len(), PAGES);
    let own_skills = skills::list(config)
        .into_iter()
        .filter(|s| s.name.starts_with("perf-skill-"))
        .count();
    assert_eq!(own_skills, SKILLS);
    assert_eq!(libraries::list(config).len(), LIBRARIES);
    assert_eq!(canvas::list_all(config).len(), CANVASES);
    assert_eq!(
        canvas::list_for(config, &fixture.chat).len(),
        CANVASES / CANVAS_CHATS
    );
    assert!(store::load_instructions(config).custom.len() >= INSTRUCTION_CHARS);
}

#[test]
fn the_preparation_line_parses() {
    let p = parse("turn prepared in 12.50 ms (56 reads, 7890 prompt chars, 12 tools)").unwrap();
    assert_eq!(
        (p.ms, p.reads, p.prompt_chars, p.tools),
        (12.5, 56, 7890, 12)
    );
    assert!(parse("left out of the prompt").is_none());
}

#[tokio::test]
async fn a_turn_logs_its_preparation() {
    capture();
    let host = host_answering(2);
    run_turn(&host, &turn_request("Hi", None)).await;
    let lines = prepared_here();
    assert_eq!(lines.len(), 1, "one line per turn");
    let p = lines[0];
    // Even an empty profile reads its settings files; a zero would mean the count lost them.
    assert!(p.reads > 0);
    assert!(p.prompt_chars > 0 && p.tools > 0);
}

/// The baseline: 1 warm-up turn, then 10 measured turns in the same chat over the seeded profile.
/// Prints one JSON line.
#[tokio::test]
#[ignore = "a measurement: run it with --release (docs/performance.md)"]
async fn perf_baseline_turn() {
    capture();
    // Twice the turns: naming the chat after its first answer may ask the model too.
    let host = host_answering(2 * (1 + MEASURED_TURNS));
    let fixture = seed_profile(host.dir.path());
    let request = turn_request(
        "Summarise where the project stands.",
        Some(&fixture.project),
    );
    for _ in 0..=MEASURED_TURNS {
        run_turn(&host, &request).await;
    }
    let lines = prepared_here();
    assert_eq!(lines.len(), 1 + MEASURED_TURNS);
    let (first, measured) = lines.split_first().unwrap();
    // Preparation runs on this thread; a zero on the first turn would mean it moved and the
    // count lost it. Later turns read nothing: the turn state cache keeps what is unchanged.
    assert!(first.reads > 0);
    let ms: Vec<f64> = measured.iter().map(|p| p.ms).collect();
    let reads: Vec<f64> = measured.iter().map(|p| p.reads as f64).collect();
    let report = serde_json::json!({
        "turns": MEASURED_TURNS,
        "prepare_ms": {
            "p50": percentile(&ms, 0.5),
            "p95": percentile(&ms, 0.95),
            "max": percentile(&ms, 1.0),
            "first": first.ms,
        },
        "reads": { "first": first.reads, "later_p50": percentile(&reads, 0.5) },
        "prompt_chars": measured.last().unwrap().prompt_chars,
        "tools": measured.last().unwrap().tools,
    });
    println!("{report}");
}

/// 200 decisions and 30 notebook sections from 100 chats of the project, which hold nothing else.
/// `mixed`: of every ten chats two are in the trash, one is gone, and two refer to an artifact.
fn seed_entries(dir: &Path, mixed: bool) {
    use crate::chat::artifacts::ArtifactStore;
    use crate::chat::decision_log::{self, Log, Source};
    use crate::chat::project_notebook::{fingerprint, stored, Record, Written};
    let chat = |n: usize| format!("entry-chat-{}", n % 100);
    for n in 0..100 {
        let mut c = Conversation::new(chat(n), Some(PROJECT.into()), Some(MODEL.into()));
        c.title = format!("Entry chat {n}");
        let mut said = filler(n, 600);
        if mixed && n % 10 < 2 {
            let plan = canvas::write(dir, "elsewhere", None, Some("Plan"), "x", "user").unwrap();
            said.push_str(&format!(r#" <artifact id="{}" title="Plan"/>"#, plan.id));
        }
        c.messages.push(Message::user(said));
        store::save_conversation(dir, &c).unwrap();
        if mixed && (2..5).contains(&(n % 10)) {
            store::delete_conversation(dir, &chat(n)).unwrap();
        }
        if mixed && n % 10 == 4 {
            crate::chat::backup::delete_forever(dir, Some(&chat(n))).unwrap();
        }
    }
    let project = store::load_projects(dir).remove(0);
    let artifacts = ArtifactStore::local(dir);
    let mut log = Log::default();
    for n in 0..200 {
        let source = Source {
            chat: chat(n),
            title: format!("Entry chat {n}"),
            message: Some(0),
        };
        let text = format!("Decision {n}: {}", filler(n, 80));
        log.add(&text, Some(source), Utc::now()).unwrap();
    }
    let person = decision_log::stored::Author::Person;
    decision_log::stored::save(&artifacts, &project, &log, person, "Test").unwrap();
    let (mut markdown, mut record) = (String::new(), Record::default());
    for n in 0..30 {
        let body = filler(n + 1, 400).trim().to_string();
        markdown.push_str(&format!("## Section {n}\n\n{body}\n\n"));
        record.cortex.push(Written {
            heading: format!("Section {n}"),
            fingerprint: fingerprint(&body),
            sources: (0..4).map(|k| chat(n * 4 + k)).collect(),
        });
    }
    let by = stored::Author::Cortex { model: None };
    stored::save(&artifacts, &project, &markdown, &record, by, "Test").unwrap();
}

/// The chats that the entries came from are asked about in every turn, without reading a file again:
/// those in the trash, that are gone, or that refer to an artifact too.
#[tokio::test]
async fn a_later_turn_reads_no_file_for_the_entries() {
    capture();
    let host = host_answering(6);
    let fixture = seed_profile(host.dir.path());
    seed_entries(host.dir.path(), true);
    let request = turn_request("Where does it stand?", Some(&fixture.project));
    for _ in 0..3 {
        run_turn(&host, &request).await;
    }
    let lines = prepared_here();
    assert!(lines[0].reads > 0 && lines[2].reads == 0, "{lines:?}");
}

/// What the entries of a project cost a turn: one JSON line for each case of [`seed_entries`].
#[tokio::test]
#[ignore = "a measurement: run it with --release (docs/performance.md)"]
async fn perf_baseline_project_entries() {
    capture();
    for case in ["none", "all there", "mixed"] {
        let host = host_answering(2 * (1 + MEASURED_TURNS));
        let fixture = seed_profile(host.dir.path());
        if case != "none" {
            seed_entries(host.dir.path(), case == "mixed");
        }
        let request = turn_request("Where does it stand?", Some(&fixture.project));
        let before = prepared_here().len();
        for _ in 0..=MEASURED_TURNS {
            run_turn(&host, &request).await;
        }
        let lines = prepared_here().split_off(before);
        let (first, measured) = lines.split_first().unwrap();
        let ms: Vec<f64> = measured.iter().map(|p| p.ms).collect();
        let reads: Vec<u64> = measured.iter().map(|p| p.reads).collect();
        let report = serde_json::json!({
            "case": case,
            "p50_ms": percentile(&ms, 0.5),
            "p95_ms": percentile(&ms, 0.95),
            "first_ms": first.ms,
            "first_reads": first.reads,
            "later_reads": reads,
            "prompt_chars": measured.last().unwrap().prompt_chars,
        });
        println!("{report}");
    }
}
