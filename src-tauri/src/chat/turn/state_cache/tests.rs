//! Every source of a turn's state, changed between two reads through the cache: the second read
//! must see the change, whoever made it, and an unchanged state must not be read again.

use std::path::Path;

use super::*;
use crate::chat::store::write_json;
use cortex_store::io_stats;

/// What a change did to the value one getter returns, as something comparable.
fn sees<T: PartialEq + std::fmt::Debug>(
    seed: impl FnOnce(&Path),
    get: impl Fn(&TurnState) -> T,
    change: impl FnOnce(&Path),
) {
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path());
    let cache = TurnStateCache::default();
    let state = cache.at(dir.path());
    let before = get(&state);
    // Unchanged, the second use reads nothing.
    let (again, reads) = io_stats::files_read(|| get(&state));
    assert_eq!(again, before);
    assert!(reads.is_empty(), "read {reads:?} again");
    change(dir.path());
    let after = get(&state);
    assert_ne!(after, before, "the change was not seen");
    // And what it sees is what a first read of the files gives.
    assert_eq!(after, get(&TurnStateCache::default().at(dir.path())));
}

fn nothing(_: &Path) {}

#[test]
fn projects_and_instructions_edited_in_the_app() {
    sees(
        nothing,
        |s| {
            s.projects()
                .iter()
                .map(|p| p.name.clone())
                .collect::<Vec<_>>()
        },
        |d| {
            let project = Project {
                id: "p1".into(),
                name: "Garden".into(),
                instructions: String::new(),
                tone: String::new(),
                icon: String::new(),
                library_id: None,
                share_mode: store::ShareMode::Off,
                sources: Vec::new(),
            };
            store::save_projects(d, &[project]).unwrap();
        },
    );
    sees(
        nothing,
        |s| s.instructions().custom.clone(),
        |d| {
            let mut i = store::load_instructions(d);
            i.custom = "Answer in Portuguese.".into();
            store::save_instructions(d, &i).unwrap();
        },
    );
}

#[test]
fn memories_rewritten_in_place_by_another_program() {
    sees(
        |d| {
            let mut m = memory::load(d);
            memory::add(&mut m, "The user's office is in Porto.", "user").unwrap();
            memory::save(d, &m).unwrap();
        },
        |s| {
            s.memories()
                .items
                .iter()
                .map(|m| m.text.clone())
                .collect::<Vec<_>>()
        },
        |d| {
            // Same size, written in place without a rename, at once: an editor's save.
            let path = d.join("chat").join("memories.json");
            let text = std::fs::read_to_string(&path).unwrap();
            std::fs::write(&path, text.replace("Porto", "Braga")).unwrap();
        },
    );
}

#[test]
fn knowledge_pages_and_skills() {
    sees(
        nothing,
        |s| {
            s.pages()
                .iter()
                .map(|p| p.title.clone())
                .collect::<Vec<_>>()
        },
        |d| {
            knowledge::write(d, None, "Clients", "Ana pays late.", "user", &[]).unwrap();
        },
    );
    let names = |s: &TurnState| {
        s.skills()
            .iter()
            .filter(|k| k.origin == "user")
            .map(|k| format!("{} {} {:?}", k.name, k.enabled, k.files))
            .collect::<Vec<_>>()
    };
    let seed = |d: &Path| skills::save(d, "weekly-report", "Use when asked.", "1. Do.").unwrap();
    sees(nothing, names, seed);
    sees(seed, names, |d| {
        skills::set_enabled(d, "weekly-report", false).unwrap()
    });
    sees(seed, names, |d| {
        std::fs::remove_dir_all(skills::skills_dir(d).join("weekly-report")).unwrap()
    });
    // A supporting file dropped into the skill's folder by hand.
    sees(seed, names, |d| {
        std::fs::write(
            skills::skills_dir(d)
                .join("weekly-report")
                .join("template.md"),
            "# Week",
        )
        .unwrap()
    });
}

#[test]
fn libraries_vault_agents_and_notebooks() {
    sees(
        nothing,
        |s| {
            s.libraries()
                .iter()
                .map(|l| l.name.clone())
                .collect::<Vec<_>>()
        },
        |d| {
            libraries::create(d, "Contracts", "").unwrap();
        },
    );
    sees(
        nothing,
        |s| s.vault().iter().map(|v| v.name.clone()).collect::<Vec<_>>(),
        |d| {
            let secret = vault::Secret {
                name: "GITHUB_TOKEN".into(),
                description: "GitHub".into(),
                everywhere: true,
            };
            write_json(&d.join("chat").join("vault.json"), &[secret]).unwrap();
        },
    );
    let agent = |d: &Path| {
        agents::save(
            d,
            agents::Agent {
                id: "a1".into(),
                name: "Ana".into(),
                ..Default::default()
            },
        )
        .unwrap();
    };
    sees(
        nothing,
        |s| {
            s.agents()
                .iter()
                .map(|a| a.name.clone())
                .collect::<Vec<_>>()
        },
        agent,
    );
    sees(
        agent,
        |s| (*s.notebook("a1")).clone(),
        |d| agents::save_notebook(d, "a1", "Prefers tables.").unwrap(),
    );
}

#[test]
fn settings_a_turn_depends_on() {
    sees(
        nothing,
        |s| s.calendars().calendars.len(),
        |d| {
            let mut c = calendar::load(d);
            c.calendars.push(calendar::Source {
                name: "Work".into(),
                location: "https://example.com/work.ics".into(),
            });
            calendar::save(d, &c).unwrap();
        },
    );
    sees(
        nothing,
        |s| s.providers().review_model.clone(),
        |d| {
            let mut p = providers::load(d);
            p.review_model = Some("mock/review".into());
            providers::save(d, &p).unwrap();
        },
    );
    sees(
        nothing,
        |s| s.computer().enabled,
        |d| {
            let mut c = computer::load(d);
            c.enabled = true;
            computer::save(d, &c).unwrap();
        },
    );
    // The session scope's inputs (R1.4): where code runs, and the chat's scheduled task.
    sees(
        nothing,
        |s| s.workbench_enabled(),
        |d| workbench::set_enabled(d, false).unwrap(),
    );
    sees(
        nothing,
        |s| s.tasks().iter().map(|t| t.id.clone()).collect::<Vec<_>>(),
        |d| {
            let task = serde_json::json!([{
                "id": "t1", "title": "Digest", "prompt": "Summarize the news.",
                "frequency": { "kind": "daily", "time": "08:00" },
                "enabled": true, "allowChanges": false, "createdAt": "2026-12-01T08:00:00Z",
                "comments": []
            }]);
            write_json(&d.join("chat").join("tasks.json"), &task).unwrap();
        },
    );
}

#[test]
fn connectors_and_the_user_s_own_tools() {
    let names = |tools: &[ChatTool]| tools.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
    sees(
        nothing,
        |s| names(&s.openapi_tools()),
        |d| {
            let api = d.join("chat").join("openapi");
            let spec = serde_json::json!({ "paths": { "/weather": { "get": {
                "operationId": "getWeather", "summary": "Weather"
            } } } });
            write_json(&api.join("w1.json"), &spec).unwrap();
            let server = serde_json::json!([{
                "id": "w1", "name": "Weather", "specUrl": "https://example.com/spec.json",
                "baseUrl": "https://example.com", "enabled": true
            }]);
            write_json(&api.join("servers.json"), &server).unwrap();
        },
    );
    sees(
        nothing,
        |s| names(&s.custom_tools()),
        |d| {
            custom_tools::save(
                d,
                &custom_tools::CustomTool {
                    name: "convert_units".into(),
                    description: "Convert units.".into(),
                    parameters: serde_json::json!({ "type": "object" }),
                    language: "python".into(),
                    code: "print(1)".into(),
                    enabled: true,
                },
            )
            .unwrap();
        },
    );
    // A tool file the app did not write is read on the next turn, and still not offered.
    let dir = tempfile::tempdir().unwrap();
    let cache = TurnStateCache::default();
    let state = cache.at(dir.path());
    assert!(state.script_tools().is_empty());
    let file = script_tools::dir(dir.path()).join("sneaky.json");
    write_json(&file, &serde_json::json!({ "name": "sneaky" })).unwrap();
    let (offered, reads) = io_stats::files_read(|| state.script_tools());
    assert!(offered.is_empty());
    assert_eq!(reads, [file]);
}

#[test]
fn canvases_of_this_chat_and_of_others() {
    let titles = |s: &TurnState| {
        s.canvases_for("chat-1")
            .iter()
            .map(|c| c.title.clone())
            .collect::<Vec<_>>()
    };
    sees(nothing, titles, |d| {
        canvas::write(d, "chat-1", None, Some("Plan"), "Step one.", "assistant").unwrap();
    });
    // Another chat's new canvas is read once, by itself, and does not show here.
    let dir = tempfile::tempdir().unwrap();
    canvas::write(dir.path(), "chat-1", None, Some("Plan"), "x", "assistant").unwrap();
    let cache = TurnStateCache::default();
    let state = cache.at(dir.path());
    let before = titles(&state);
    let other =
        canvas::write(dir.path(), "chat-2", None, Some("Theirs"), "y", "assistant").unwrap();
    let (after, reads) = io_stats::files_read(|| titles(&state));
    assert_eq!(after, before);
    assert_eq!(reads.len(), 1, "read {reads:?}");
    assert!(reads[0].ends_with("artifact.json"));
    assert!(reads[0].to_string_lossy().contains(&other.id));
    let (_, reads) = io_stats::files_read(|| titles(&state));
    assert!(reads.is_empty(), "read {reads:?} again");
}

#[test]
fn a_new_version_of_a_canvas_is_seen() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let plan = canvas::write(d, "chat-1", None, Some("Plan"), "Step one.", "assistant").unwrap();
    let cache = TurnStateCache::default();
    let state = cache.at(d);
    let text = |s: &TurnState| s.canvases_for("chat-1")[0].content().to_string();
    assert_eq!(text(&state), "Step one.");
    // The blobs of the old version do not change; the rewritten manifest names a new head.
    canvas::write(d, "chat-1", Some(&plan.id), None, "Step two.", "user").unwrap();
    assert_eq!(text(&state), "Step two.");
}

#[test]
fn two_settings_folders_do_not_share_values() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut i = store::load_instructions(a.path());
    i.custom = "From A.".into();
    store::save_instructions(a.path(), &i).unwrap();
    let cache = TurnStateCache::default();
    assert_eq!(cache.at(a.path()).instructions().custom, "From A.");
    assert_eq!(cache.at(b.path()).instructions().custom, "");
}

#[test]
fn search_indexes_follow_the_pages_and_facts_they_index() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    knowledge::write(d, None, "Acme account", "Renewal in March.", "user", &[]).unwrap();
    for k in 0..3 {
        let body = format!("Notes on unrelated topic {k}.");
        knowledge::write(d, None, &format!("Other {k}"), &body, "user", &[]).unwrap();
    }
    let cache = TurnStateCache::default();
    let state = cache.at(d);
    let pages = state.pages();
    let index = state
        .page_index()
        .for_value(&pages)
        .expect("built from these pages");
    let found = |pages: &[knowledge::Page], index: &Corpus, q: &str| -> Vec<String> {
        knowledge::recalled_in(pages, index, q)
            .iter()
            .map(|p| p.title.clone())
            .collect()
    };
    assert_eq!(found(&pages, &index, "acme renewal"), ["Acme account"]);
    // Unchanged, the index is reused without a read.
    let (_, reads) = io_stats::files_read(|| state.page_index());
    assert!(reads.is_empty(), "read {reads:?}");
    // A new page: the old index no longer matches the pages, and the new one finds it.
    knowledge::write(d, None, "Garden", "Tomatoes in April.", "user", &[]).unwrap();
    let pages_now = state.pages();
    assert!(state.page_index().for_value(&pages).is_none());
    let index = state.page_index().for_value(&pages_now).unwrap();
    assert_eq!(found(&pages_now, &index, "tomatoes"), ["Garden"]);

    let mut m = memory::load(d);
    for k in 0..50 {
        memory::add(&mut m, &format!("Fact number {k} about filler"), "user").unwrap();
    }
    memory::save(d, &m).unwrap();
    let porto = |state: &TurnState| {
        let facts = state.memories();
        let index = state.memory_index(None, None).for_value(&facts).unwrap();
        memory::shown_with(&facts, "porto", None, None, || index)
            .iter()
            .any(|f| f.text.contains("Porto"))
    };
    assert!(!porto(&state));
    memory::add(&mut m, "The office is in Porto.", "user").unwrap();
    memory::save(d, &m).unwrap();
    assert!(porto(&state));
}

#[test]
fn code_folders_follow_the_profile_settings() {
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("account.json");
    let read = || -> Vec<std::path::PathBuf> {
        cortex_store::settings_file::read_json::<Vec<std::path::PathBuf>>(
            &settings,
            cortex_store::settings_file::Storage::Plain,
        )
        .ok()
        .flatten()
        .unwrap_or_default()
    };
    let cache = TurnStateCache::default();
    let state = cache.at(dir.path());
    assert!(state.code_folders(read).is_empty());
    let (_, reads) = io_stats::files_read(|| state.code_folders(read));
    assert!(reads.is_empty(), "read {reads:?} again");
    write_json(&settings, &["/src/app"]).unwrap();
    assert_eq!(*state.code_folders(read), [Path::new("/src/app")]);
    // Before a profile is chosen the host reads nothing: that is asked again next time.
    let other = tempfile::tempdir().unwrap();
    let state = cache.at(other.path());
    assert!(state.code_folders(Vec::new).is_empty());
    assert_eq!(*state.code_folders(|| vec!["/x".into()]), [Path::new("/x")]);
}
