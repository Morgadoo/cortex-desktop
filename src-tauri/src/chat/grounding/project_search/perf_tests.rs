//! What a search of a project costs with a folder of notes (docs/performance.md).

use super::*;
use crate::chat::artifact_gate::Reader;
use crate::chat::artifacts::ArtifactStore;
use crate::chat::decision_log::{self, Source};
use crate::chat::grounding::{notes as folder, project_rules};
use crate::chat::project_notebook::{fingerprint, stored as notebook, Record, Written};
use crate::chat::store::{save_conversation, save_projects, Conversation};

const WORDS: [&str; 12] = [
    "garden", "harbour", "window", "timber", "kettle", "ladder", "meadow", "copper", "lantern",
    "orchard", "pebble", "saddle",
];

/// About `chars` characters of words, others for each `seed`.
fn text(seed: usize, chars: usize) -> String {
    let mut out = format!("Line {seed}:");
    let mut n = seed;
    while out.len() < chars {
        n = (n * 31 + 17) % 9973;
        out.push_str(&format!(" {} {n}", WORDS[n % WORDS.len()]));
    }
    out
}

/// 2,000 notes, and 170 decisions and 30 sections from 50 chats, when there are some, with a notebook of
/// `versions` versions.
fn seed(dir: &Path, root: &Path, entries: bool, confidential: bool, versions: usize) -> Project {
    let project: Project = serde_json::from_value(json!({ "id": "p", "name": "House" })).unwrap();
    save_projects(dir, std::slice::from_ref(&project)).unwrap();
    for n in 0..2_000 {
        let folder = root.join(format!("Folder {}", n % 20));
        std::fs::create_dir_all(&folder).unwrap();
        let lines: Vec<String> = (0..8).map(|k| text(10_000 + n * 8 + k, 90)).collect();
        std::fs::write(folder.join(format!("Note {n}.md")), lines.join("\n\n")).unwrap();
    }
    // One rule and the note that breaks it, for `rules_check`.
    let rule = "---\nkind: required\non: Vision\nproperty: owner\n---\nAn owner is named";
    for (file, text) in [
        ("Regras/Owner.md", rule),
        ("Visão/Mine.md", "---\ntype: Vision\n---\nMine"),
    ] {
        std::fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
        std::fs::write(root.join(file), text).unwrap();
    }
    if entries {
        let chat = |n: usize| format!("entry-chat-{}", n % 50);
        for n in 0..50 {
            let mut c = Conversation::new(chat(n), Some("p".into()), None);
            c.confidential = confidential;
            save_conversation(dir, &c).unwrap();
        }
        let (store, mut log, mut record) =
            (ArtifactStore::local(dir), Log::default(), Record::default());
        for n in 0..170 {
            let source = Source {
                chat: chat(n),
                title: String::new(),
                message: None,
            };
            log.add(&text(n, 90), Some(source), Utc::now()).unwrap();
        }
        let person = decision_log::stored::Author::Person;
        decision_log::stored::save(&store, &project, &log, person, "Test").unwrap();
        for version in 0..versions {
            let mut markdown = String::new();
            record.cortex.clear();
            for n in 0..30 {
                let body = text(1_000 + n + if n == 0 { version * 40 } else { 0 }, 400);
                markdown.push_str(&format!("## Section {n}\n\n{body}\n\n"));
                record.cortex.push(Written {
                    heading: format!("Section {n}"),
                    fingerprint: fingerprint(&body),
                    sources: vec![chat(n)],
                });
            }
            let by = notebook::Author::Cortex { model: None };
            notebook::save(&store, &project, &markdown, &record, by, "Test").unwrap();
        }
    }
    folder::attach(dir, "p", Some(root.canonicalize().unwrap())).unwrap();
    // As after a start: what is on disk is settled, and nothing of it is in memory yet.
    notebook::load(&ArtifactStore::local(dir), "p").unwrap();
    folder::grant(dir, "p").unwrap().open(dir).unwrap();
    project
}

/// One JSON line for each call and case: the first after a start and the median of ten later ones.
/// `rules_check` reads on other threads, whose files are not counted.
#[test]
#[ignore = "a measurement: run it with --release (docs/performance.md)"]
fn perf_baseline_notes() {
    let run = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    for (case, entries, confidential, versions) in [
        ("no entries", false, false, 0),
        ("200 open", true, false, 1),
        ("200 confidential", true, true, 1),
        ("200 open, 200 versions", true, false, 200),
        ("200 confidential, 200 versions", true, true, 200),
    ] {
        let readers = [Reader::Cloud, Reader::Here];
        for (call, reader) in ["search", "rules_check"]
            .iter()
            .flat_map(|c| readers.map(|r| (*c, r)))
        {
            let (data, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
            let project = seed(data.path(), root.path(), entries, confidential, versions);
            let (mut ms, mut reads) = (Vec::new(), Vec::new());
            for _ in 0..11 {
                let (dir, gate) = (data.path(), Gate::new(reader));
                let asked = async {
                    if call == "search" {
                        let found = search(dir, &project, "asks", "copper lantern 42", &gate).await;
                        return found.0.len();
                    }
                    let found = project_rules::check_for(dir.into(), "p".into(), vec![], &gate);
                    found.await.unwrap().len()
                };
                let start = std::time::Instant::now();
                let (found, read) = cortex_store::io_stats::count(|| run.block_on(asked));
                ms.push(start.elapsed().as_secs_f64() * 1_000.0);
                reads.push(read);
                assert!(found > 0, "{call} {case}");
            }
            let first = ms.remove(0);
            ms.sort_by(f64::total_cmp);
            let report = json!({
                "call": call, "case": case, "reader": format!("{reader:?}"), "first_ms": first,
                "later_p50_ms": ms[5], "first_reads": reads[0], "later_reads": reads[10],
            });
            println!("{report}");
        }
    }
}

/// With nothing confidential anywhere no note is compared, and a later search reads no notebook or log.
#[test]
fn nothing_is_compared_while_nothing_is_confidential() {
    for confidential in [false, true] {
        let (data, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let dir = data.path();
        seed(dir, root.path(), true, confidential, 3);
        let root = root.path().canonicalize().unwrap();
        let now = || cortex_store::io_stats::count(|| KeptNotes::now(dir, &root).any());
        let (any, reads) = now();
        assert!(any == confidential && reads > 0);
        assert_eq!(now(), (confidential, 0));
    }
}
