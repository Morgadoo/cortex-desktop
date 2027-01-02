//! A connected folder does not go around the class of a project's sections and decisions (R5.10): by
//! every tool that reads it, whatever the person did to the files, and what they wrote themselves
//! stays readable.

use std::fs;
use std::path::PathBuf;

use serde_json::{json, Value};

use super::*;
use crate::chat::artifact_gate::Reader;
use crate::chat::decision_log::{Log, Source};
use crate::chat::grounding::{notes, project_rules, project_search};
use crate::chat::project_notebook::{merge, Proposal, Record};
use crate::chat::store::{self, Project, ShareMode};
use crate::chat::tool_names::*;
use crate::chat::ChatState;

const SECRET: &str = "The ZIRCON salary goes up in March";
const DECIDED: &str = "We pay ZIRCON in gold from now on";
const OPEN: &str = "Tomatoes grow by the south wall";

struct World {
    data: tempfile::TempDir,
    root: tempfile::TempDir,
    state: ChatState,
    source: String,
    decision: String,
}

fn project() -> Project {
    Project {
        id: "p".into(),
        name: "House".into(),
        instructions: String::new(),
        tone: String::new(),
        icon: String::new(),
        library_id: None,
        repo_ids: vec![],
        agent_ids: vec![],
        share_mode: ShareMode::Cards,
        sources: Vec::new(),
    }
}

impl World {
    /// A project whose folder has the page and the two notes of the chat "secret", the page of "open",
    /// and a note of the person.
    fn new() -> Self {
        let (data, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let dir = data.path();
        store::save_projects(dir, &[project()]).unwrap();
        for id in ["secret", "open", "asks"] {
            let chat = store::Conversation::new(id.into(), Some("p".into()), None);
            store::save_conversation(dir, &chat).unwrap();
        }
        let artifacts = ArtifactStore::local(dir);
        let of = |heading: &str, body: &str, chat: &str| Proposal {
            heading: heading.into(),
            body: body.into(),
            sources: vec![chat.into()],
            ..Proposal::default()
        };
        let all = [of("Pay", SECRET, "secret"), of("Garden", OPEN, "open")];
        let now = chrono::Utc::now();
        let (text, record) = merge("", &Record::default(), &all, now).unwrap();
        let by = notebook::Author::Cortex { model: None };
        notebook::save(&artifacts, &project(), &text, &record, by, "Updated").unwrap();
        let mut decisions = Log::default();
        let from = Source {
            chat: "secret".into(),
            title: String::new(),
            message: None,
        };
        let decision = decisions.add(DECIDED, Some(from), now).unwrap();
        log::save(&artifacts, &project(), &decisions, log::Author::Person, "x").unwrap();
        let folder = root.path().canonicalize().unwrap();
        fs::write(
            folder.join("Mine.md"),
            "My own notes of ZIRCON\n\nNothing yet",
        )
        .unwrap();
        let source = notes::attach(dir, "p", Some(folder)).unwrap().unwrap();
        notebook::load(&artifacts, "p").unwrap();
        project_rules::convert(dir, "p", &decision, None).unwrap();
        let rule = "---\nkind: required\non: Vision\nproperty: owner\n---\nAn owner is named";
        fs::remove_file(root.path().join(format!("Visão/{decision}.md"))).unwrap();
        project_rules::convert(dir, "p", &decision, Some(rule)).unwrap();
        project_rules::convert(dir, "p", &decision, None).unwrap();
        World {
            data,
            root,
            state: ChatState::default(),
            source,
            decision,
        }
    }

    fn dir(&self) -> &Path {
        self.data.path()
    }

    fn file(&self, path: &str) -> PathBuf {
        self.root.path().join(path)
    }

    fn set(&self, chat: &str, confidential: bool) {
        let mut chat = store::load_conversation(self.dir(), chat).unwrap();
        chat.confidential = confidential;
        store::save_conversation(self.dir(), &chat).unwrap();
    }

    async fn call(&self, gate: &Gate, name: &str, args: Value) -> Option<Value> {
        let (dir, by) = (self.dir(), (gate, "asks"));
        notes::run(&self.state, dir, Some("p"), &self.source, name, &args, by).await
    }

    /// What each way to the folder gives of it.
    async fn all(&self, reader: Reader) -> Vec<(String, String)> {
        let gate = || Gate::new(reader);
        let mut got = Vec::new();
        for query in ["ZIRCON", "salary gold owner"] {
            let args = json!({ "query": query });
            let found = self.call(&gate(), NOTES_SEARCH, args).await.unwrap();
            got.push((format!("search {query}"), found.to_string()));
            let (found, _) =
                project_search::search(self.dir(), &project(), "asks", query, &gate()).await;
            let notes = found.iter().filter(|f| f.origin.note().is_some());
            let notes: Vec<Value> = notes.map(|f| f.to_json()).collect();
            got.push((format!("project {query}"), json!(notes).to_string()));
        }
        let mut files = Vec::new();
        for folder in ["", "Caderno", "Caderno/History", "Regras", "Visão", "Other"] {
            let all = fs::read_dir(self.file(folder)).into_iter().flatten();
            let names = all.map(|f| f.unwrap().file_name().into_string().unwrap());
            let names = names.filter(|n| n.ends_with(".md"));
            files
                .extend(names.map(|n| format!("{folder}/{n}").trim_start_matches('/').to_string()));
        }
        for path in files {
            let read = self
                .call(&gate(), NOTES_READ, json!({ "path": path }))
                .await;
            got.push((path, read.map(|r| r.to_string()).unwrap_or_default()));
        }
        let (dir, id) = (self.dir().to_path_buf(), "p".to_string());
        let rules = project_rules::check_for(dir, id, vec![], &gate()).await;
        got.push(("rules".into(), json!(rules.unwrap()).to_string()));
        got
    }

    /// Nothing of the secret chat goes elsewhere, and the rest still does.
    async fn is_closed(&self, when: &str) {
        for (way, got) in self.all(Reader::Cloud).await {
            let mut got = got.replace("My own notes of ZIRCON", "");
            got.make_ascii_lowercase();
            for word in ["zircon", "salary", "owner", "gold", self.decision.as_str()] {
                assert!(!got.contains(word), "{when}, {way}: {got}");
            }
        }
        let gate = Gate::new(Reader::Cloud);
        for path in ["Mine.md", "Caderno/Garden.md"] {
            let read = self.call(&gate, NOTES_READ, json!({ "path": path })).await;
            assert!(read.is_some(), "{when}, {path}");
        }
    }
}

#[tokio::test]
async fn a_folder_does_not_go_around_the_class() {
    let world = World::new();
    let open = world.all(Reader::Cloud).await;
    let of = |way: &str| &open.iter().find(|(w, _)| w == way).unwrap().1;
    assert!(of("search ZIRCON").contains("salary") && of("search ZIRCON").contains("gold"));
    assert!(of("project ZIRCON").contains("gold") && of("Caderno/Pay.md").contains("salary"));
    assert!(of("rules").contains("Missing property: owner"));
    let history = |(w, got): &&(String, String)| w.contains("History") && got.contains("salary");
    assert!(open.iter().any(|one| history(&one)));
    world.set("secret", true);
    world.is_closed("confidential").await;
    // In the trash, and gone for good.
    crate::chat::kept_here::delete_chat(world.dir(), "secret").unwrap();
    world.is_closed("deleted").await;
    crate::chat::kept_here::delete_chats_forever(world.dir(), None).unwrap();
    world.is_closed("gone").await;
}

/// What the person does to the files: another name or place, other words, a copy, a detached folder.
#[tokio::test]
async fn a_file_is_known_after_what_the_person_did_to_it() {
    type Change = fn(&World);
    let changes: [(&str, Change); 6] = [
        ("page renamed", |w| {
            fs::copy(w.file("Caderno/Pay.md"), w.file("Ideas.md")).unwrap();
        }),
        ("page moved with more in it", |w| {
            fs::create_dir(w.file("Other")).unwrap();
            let text = format!("# Today\n\nSun.\n\n- *{SECRET}*\n");
            fs::write(w.file("Other/Day.md"), text).unwrap();
        }),
        ("page in other words", |w| {
            fs::write(w.file("Caderno/Pay.md"), "ZIRCON earns more").unwrap();
        }),
        ("note of a decision in other words", |w| {
            let text = "---\ntype: Vision\n---\nZIRCON is golden";
            fs::write(w.file(&format!("Visão/{}.md", w.decision)), text).unwrap();
        }),
        ("note of a decision moved", |w| {
            fs::create_dir(w.file("Other")).unwrap();
            let name = format!("{}.md", w.decision);
            fs::rename(
                w.file(&format!("Visão/{name}")),
                w.file(&format!("Other/{name}")),
            )
            .unwrap();
        }),
        ("note of a decision renamed", |w| {
            let name = format!("Visão/{}.md", w.decision);
            fs::rename(w.file(&name), w.file("Visão/Ideas.md")).unwrap();
        }),
    ];
    for (name, change) in changes {
        let world = World::new();
        change(&world);
        world.set("secret", true);
        world.is_closed(name).await;
    }
    // Detached and chosen again, also when the page was changed in between.
    let mut world = World::new();
    notes::attach(world.dir(), "p", None).unwrap();
    fs::write(world.file("Caderno/Pay.md"), "ZIRCON earns more").unwrap();
    store::save_projects(
        world.dir(),
        &[
            project(),
            Project {
                id: "q".into(),
                ..project()
            },
        ],
    )
    .unwrap();
    let folder = world.root.path().canonicalize().unwrap();
    world.set("secret", true);
    world.source = notes::attach(world.dir(), "q", Some(folder))
        .unwrap()
        .unwrap();
    let gate = Gate::new(Reader::Cloud);
    for (path, open) in [("Caderno/Pay.md", false), ("Mine.md", true)] {
        let (dir, by, args) = (world.dir(), (&gate, "asks"), json!({ "path": path }));
        let source = &world.source;
        let read = notes::run(&world.state, dir, Some("q"), source, NOTES_READ, &args, by).await;
        assert_eq!(read.is_some(), open, "{path}");
    }
}

/// An edit is refused in the words of a note that is not there, and changes nothing.
#[tokio::test]
async fn a_confidential_note_is_not_changed_for_a_model_elsewhere() {
    let world = World::new();
    let artifacts = ArtifactStore::local(world.dir());
    world.set("secret", true);
    let vision = format!("Visão/{}.md", world.decision);
    for path in ["Caderno/Pay.md", vision.as_str()] {
        let before = fs::read_to_string(world.file(path)).unwrap();
        let hash = {
            let here = Gate::new(Reader::Here);
            let read = world.call(&here, NOTES_READ, json!({ "path": path })).await;
            assert!(here.read_confidential(), "{path}");
            read.unwrap()["hash"].clone()
        };
        let gate = Gate::new(Reader::Cloud);
        for (name, args) in [
            (
                NOTES_APPEND,
                json!({ "path": path, "text": "x", "hash": hash }),
            ),
            (
                NOTES_PATCH,
                json!({ "path": path, "old": "ZIRCON", "text": "x", "hash": hash }),
            ),
            (NOTES_CREATE, json!({ "path": path, "text": "x" })),
        ] {
            assert!(
                world.call(&gate, name, args).await.is_none(),
                "{name} {path}"
            );
        }
        assert_eq!(fs::read_to_string(world.file(path)).unwrap(), before);
    }
    let head = notebook::load(&artifacts, "p").unwrap().unwrap();
    assert!(
        !head.record.chats("Pay").contains("asks"),
        "it changed nothing"
    );
}

/// A model here gets them and its chat is marked; a note of the person marks nothing.
#[tokio::test]
async fn a_model_here_gets_them_and_its_chat_is_marked() {
    let world = World::new();
    world.set("secret", true);
    for (name, args, marks) in [
        (NOTES_READ, json!({ "path": "Caderno/Pay.md" }), true),
        (NOTES_READ, json!({ "path": "Mine.md" }), false),
        (NOTES_READ, json!({ "path": "Caderno/Garden.md" }), false),
        (NOTES_SEARCH, json!({ "query": "gold" }), true),
        (NOTES_SEARCH, json!({ "query": "tomatoes" }), false),
    ] {
        let gate = Gate::new(Reader::Here);
        let got = world.call(&gate, name, args.clone()).await.unwrap();
        assert!(!got.to_string().contains("\"results\":[]"), "{args}");
        assert_eq!(gate.read_confidential(), marks, "{name} {args}");
    }
    let gate = Gate::new(Reader::Here);
    let (dir, id) = (world.dir().to_path_buf(), "p".to_string());
    let rules = project_rules::check_for(dir, id, vec![], &gate)
        .await
        .unwrap();
    assert!(!rules.is_empty() && gate.read_confidential());
    let gate = Gate::new(Reader::Here);
    project_search::search(world.dir(), &project(), "asks", "gold", &gate).await;
    assert!(gate.read_confidential());
}

/// A note given while it was open is asked about again before the next request.
#[tokio::test]
async fn what_was_given_is_asked_about_again() {
    let world = World::new();
    for (name, args) in [
        (NOTES_READ, json!({ "path": "Caderno/Pay.md" })),
        (NOTES_SEARCH, json!({ "query": "gold" })),
    ] {
        let gate = Gate::new(Reader::Cloud);
        world.set("secret", false);
        world.call(&gate, name, args).await.unwrap();
        assert!(gate.given().may_leave(world.dir()), "{name}");
        world.set("secret", true);
        assert!(!gate.given().may_leave(world.dir()), "{name}");
    }
}

/// The person marked the whole notebook: its pages stay here, also those that came from no chat.
#[tokio::test]
async fn the_class_of_the_whole_notebook_counts_for_its_files() {
    let world = World::new();
    let artifacts = ArtifactStore::local(world.dir());
    let saved = notebook::find(&artifacts, "p").unwrap();
    artifacts
        .set_classification(&saved.id, Confidential)
        .unwrap();
    let gate = Gate::new(Reader::Cloud);
    for (path, open) in [("Caderno/Garden.md", false), ("Mine.md", true)] {
        let read = world.call(&gate, NOTES_READ, json!({ "path": path })).await;
        assert_eq!(read.is_some(), open, "{path}");
    }
}

/// A page that a chat changes follows that chat, while it is in the folder and once that is detached.
#[tokio::test]
async fn a_page_follows_the_chat_that_changed_it() {
    let world = World::new();
    let artifacts = ArtifactStore::local(world.dir());
    let gate = Gate::new(Reader::Cloud);
    let path = json!({ "path": "Caderno/Garden.md" });
    let hash = world.call(&gate, NOTES_READ, path.clone()).await.unwrap()["hash"].clone();
    let append = json!({ "path": "Caderno/Garden.md", "text": "\nAnd a pond", "hash": hash });
    world.call(&gate, NOTES_APPEND, append).await.unwrap();
    let chats = || {
        let head = notebook::load(&artifacts, "p").unwrap().unwrap();
        assert!(head.markdown.contains("And a pond"));
        head.record.chats("Garden").into_iter().collect::<Vec<_>>()
    };
    assert_eq!(chats(), ["asks", "open"]);
    world.set("asks", true);
    assert!(world.call(&gate, NOTES_READ, path).await.is_none());
    notes::attach(world.dir(), "p", None).unwrap();
    assert_eq!(chats(), ["asks", "open"]);
}

/// While a notebook or a log cannot be read, nothing says which notes are from it. Another artifact that
/// is damaged closes nothing, as long as it still says what it is.
#[tokio::test]
async fn nothing_is_given_elsewhere_while_an_entry_cannot_be_read() {
    let world = World::new();
    let artifacts = ArtifactStore::local(world.dir());
    let canvas = crate::chat::canvas::write(world.dir(), "x", None, Some("Plan"), "x", "user");
    let canvas = canvas.unwrap().id;
    let args = || json!({ "path": "Mine.md" });
    for manifest in artifacts.manifests() {
        let whole = fs::read_to_string(&manifest).unwrap();
        let key = whole.find("\"type\"").unwrap() + "\"type\"".len();
        let named = key + whole[key..].match_indices('"').nth(1).unwrap().0 + 1;
        let is_canvas = manifest.to_string_lossy().contains(&canvas);
        // Nothing, cut in the key, cut in the name of its kind, and cut after it.
        for (at, says) in [
            (1, false),
            (key - 3, false),
            (named - 2, false),
            (named, true),
        ] {
            fs::write(&manifest, &whole[..at]).unwrap();
            for (reader, open) in [(Reader::Cloud, is_canvas && says), (Reader::Here, true)] {
                let read = world.call(&Gate::new(reader), NOTES_READ, args()).await;
                assert_eq!(read.is_some(), open, "{}", &whole[..at]);
            }
        }
        fs::write(&manifest, whole).unwrap();
        let read = world
            .call(&Gate::new(Reader::Cloud), NOTES_READ, args())
            .await;
        assert!(read.is_some());
    }
}

/// Only the folder of the project whose notebook is damaged closes, and another one that has its pages;
/// all do for a log that does not say of which project it is. Who asks is told why, and a model here reads on.
#[tokio::test]
async fn a_damaged_notebook_closes_its_own_folder_and_says_why() {
    let world = World::new();
    let (dir, artifacts) = (world.dir(), ArtifactStore::local(world.dir()));
    let other = tempfile::tempdir().unwrap();
    fs::write(other.path().join("Mine.md"), "Of another project").unwrap();
    let q = Project {
        id: "q".into(),
        ..project()
    };
    store::save_projects(dir, &[project(), q.clone()]).unwrap();
    let source = notes::attach(dir, "q", Some(other.path().canonicalize().unwrap()));
    let source = source.unwrap().unwrap();
    let args = || json!({ "path": "Mine.md" });
    let manifest = |kind: &str| {
        let is = |m: &PathBuf| {
            fs::read_to_string(m)
                .unwrap()
                .contains(&format!("\"{kind}\""))
        };
        artifacts.manifests().into_iter().find(is).unwrap()
    };
    for (kind, lose, all) in [
        ("project-notebook", "", false),
        ("decision", "", false),
        ("project-notebook", "projectId", false),
        ("decision", "projectId", true),
        ("decision", "type", false),
    ] {
        let manifest = manifest(kind);
        let whole = fs::read_to_string(&manifest).unwrap();
        // Not a manifest any more, with one of its fields lost too.
        let damaged = whole.replace(&format!("\"{lose}\""), "\"x\"");
        fs::write(&manifest, format!("{damaged},")).unwrap();
        let gate = Gate::new(Reader::Cloud);
        assert!(
            world.call(&gate, NOTES_READ, args()).await.is_none(),
            "{kind} {lose}"
        );
        let why = gate.unread().unwrap();
        assert!(
            why.contains("artifact.json") && why.contains("Put a good copy back"),
            "{why}"
        );
        assert!(
            why.contains("a project’s decisions") == all && why.contains("of this folder") != all
        );
        // The window knows the sentence, and where the copy goes is what it leaves as it is.
        let (said, rest) = why.split_once("at chat/").unwrap();
        let pattern = format!("{said}at {{0}}{}", &rest[rest.find(", or sync").unwrap()..]);
        let window = include_str!("../../../../../webview/pages/app/chat/route-reason.ts");
        assert!(window.contains(&pattern), "{pattern}");
        assert_eq!(gate.news(), [why]);
        assert!(gate.news().is_empty() && gate.sentence().unwrap().contains(why));
        let found = world
            .call(&gate, NOTES_SEARCH, json!({ "query": "own" }))
            .await
            .unwrap();
        assert_eq!(
            (&found["results"], &found["note"]),
            (&json!([]), &json!(why))
        );
        let rules = project_rules::check_for(dir.into(), "p".into(), vec![], &gate).await;
        assert!(rules.unwrap_err().to_string().contains(why));
        let far = Gate::new(Reader::Cloud);
        let by = (&far, "asks");
        let read = notes::run(
            &world.state,
            dir,
            Some("q"),
            &source,
            NOTES_READ,
            &args(),
            by,
        )
        .await;
        assert_eq!(
            (read.is_some(), far.unread().is_some()),
            (!all, all),
            "{kind} {lose}"
        );
        let here = Gate::new(Reader::Here);
        assert!(world.call(&here, NOTES_READ, args()).await.is_some() && here.unread().is_none());
        fs::write(&manifest, whole).unwrap();
        assert!(world
            .call(&Gate::new(Reader::Cloud), NOTES_READ, args())
            .await
            .is_some());
    }
    // A blob that is gone: the manifest is whole, and a folder that had its pages closes with it.
    let folder = world.root.path().canonicalize().unwrap();
    let source = notes::attach(dir, "q", Some(folder)).unwrap().unwrap();
    notes::attach(dir, "p", None).unwrap();
    let blobs = dir.join("chat/artifact-store/blobs");
    fs::rename(&blobs, dir.join("away")).unwrap();
    let gate = Gate::new(Reader::Cloud);
    let by = (&gate, "asks");
    let read = notes::run(
        &world.state,
        dir,
        Some("q"),
        &source,
        NOTES_READ,
        &args(),
        by,
    )
    .await;
    assert!(read.is_none());
    let why = gate.unread().unwrap();
    assert!(why.contains("at chat/artifact-store,"), "{why}");
}

/// An old log can have a decision without an id: it names no file.
#[tokio::test]
async fn an_entry_without_a_name_closes_no_other_note() {
    let world = World::new();
    let artifacts = ArtifactStore::local(world.dir());
    let mut decisions = log::load(&artifacts, "p").unwrap();
    decisions.decisions[0].id.clear();
    log::save(&artifacts, &project(), &decisions, log::Author::Person, "x").unwrap();
    world.set("secret", true);
    let gate = Gate::new(Reader::Cloud);
    for (path, open) in [
        ("Mine.md", true),
        ("Caderno/Garden.md", true),
        ("Caderno/Pay.md", false),
    ] {
        let read = world.call(&gate, NOTES_READ, json!({ "path": path })).await;
        assert_eq!(read.is_some(), open, "{path}");
    }
}

/// A line that says what a confidential section says does not come with the prompt either.
#[tokio::test]
async fn the_glossary_follows_what_its_lines_came_from() {
    let world = World::new();
    let kept = format!("- {DECIDED}: see above");
    let terms = |gate: &Gate| {
        let mut terms = vec![kept.clone(), "- Pond: The water".to_string()];
        project_rules::open_terms(world.dir(), "p", gate, &mut terms);
        terms.len()
    };
    fs::write(world.file("Ideas.md"), &kept).unwrap();
    let artifacts = ArtifactStore::local(world.dir());
    let mut decisions = log::load(&artifacts, "p").unwrap();
    decisions.decisions[0].text = format!("{DECIDED}: see above");
    log::save(&artifacts, &project(), &decisions, log::Author::Person, "x").unwrap();
    let gate = Gate::new(Reader::Cloud);
    assert_eq!(terms(&gate), 2);
    assert!(gate.given().may_leave(world.dir()));
    world.set("secret", true);
    assert!(!gate.given().may_leave(world.dir()), "asked about again");
    assert_eq!(terms(&Gate::new(Reader::Cloud)), 1);
    // It would mark an open chat here with the first message.
    let here = Gate::new(Reader::Here);
    assert_eq!(terms(&here), 1);
    here.pass("", Confidential, ());
    assert_eq!(terms(&here), 2);
}

/// A write whose page could not be noted as from the chat is refused.
#[tokio::test]
async fn a_page_is_not_changed_while_its_chats_cannot_be_kept() {
    let world = World::new();
    let gate = Gate::new(Reader::Here);
    let read = world
        .call(&gate, NOTES_READ, json!({ "path": "Caderno/Garden.md" }))
        .await;
    let hash = read.unwrap()["hash"].clone();
    let append = || json!({ "path": "Caderno/Garden.md", "text": "\nA pond", "hash": hash });
    let folder = store::chat_dir(world.dir()).join("project-notes");
    let marker = fs::read_dir(folder).unwrap().map(|f| f.unwrap().path());
    let marker = marker
        .into_iter()
        .find(|f| f.to_string_lossy().ends_with(".migrated.json"));
    let marker = marker.unwrap();
    let whole = fs::read(&marker).unwrap();
    fs::write(&marker, "{").unwrap();
    assert!(world.call(&gate, NOTES_APPEND, append()).await.is_none());
    fs::write(&marker, &whole).unwrap();
    // A publication that was stopped halfway: what it has is not settled yet.
    let pending = marker.with_extension("pending");
    fs::write(&pending, whole).unwrap();
    assert!(world.call(&gate, NOTES_APPEND, append()).await.is_none());
    fs::remove_file(pending).unwrap();
    assert!(!fs::read_to_string(world.file("Caderno/Garden.md"))
        .unwrap()
        .contains("pond"));
    assert!(world.call(&gate, NOTES_APPEND, append()).await.is_some());
}

/// The notes tools on a folder that the person has open, its project's notebook being saved and the
/// window reading, all at once: none waits for the other for good.
#[test]
fn notes_and_the_notebook_do_not_wait_for_each_other() {
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let world = World::new();
        let (dir, state) = (world.dir(), &world.state);
        let session = notes::grant(dir, "p").unwrap().open(dir).unwrap();
        *state.part::<notes::Active>().lock().unwrap() = Some(session.clone());
        let session = &session;
        let path = "Caderno/Garden.md";
        let changed = std::thread::scope(|scope| {
            let writes = scope.spawn(move || {
                let run = tokio::runtime::Builder::new_current_thread()
                    .build()
                    .unwrap();
                let gate = Gate::new(Reader::Here);
                let call = |name: &str, args: Value| {
                    let by = (&gate, "asks");
                    run.block_on(notes::run(state, dir, None, &session.id, name, &args, by))
                };
                let change = |n: &usize| {
                    let hash = call(NOTES_READ, json!({ "path": path }))?["hash"].clone();
                    let text = format!("\nLine {n}");
                    call(
                        NOTES_APPEND,
                        json!({ "path": path, "text": text, "hash": hash }),
                    )
                };
                (0..40).filter(|n| change(n).is_some()).count()
            });
            scope.spawn(move || {
                let artifacts = ArtifactStore::local(dir);
                for n in 0..40 {
                    let text = format!("## Pay\n\n{SECRET}\n\n## Garden\n\n{OPEN} {n}\n");
                    let _ = notebook::save_by_person(&artifacts, &project(), &text);
                }
            });
            scope.spawn(move || {
                for _ in 0..200 {
                    let _ = session.vault.lock().unwrap().read(path);
                }
            });
            writes.join().unwrap()
        });
        done.send(changed).unwrap();
    });
    let wait = std::time::Duration::from_secs(60);
    let changed = finished.recv_timeout(wait);
    assert!(changed.expect("they wait for each other") > 0);
}

/// While a change waits for the lock of the project, the person still reads and undoes in the folder.
#[test]
fn a_change_that_waits_for_the_project_holds_no_lock_of_the_folder() {
    let world = World::new();
    let (dir, state) = (world.dir(), &world.state);
    let session = notes::grant(dir, "p").unwrap().open(dir).unwrap();
    *state.part::<notes::Active>().lock().unwrap() = Some(session.clone());
    let (session, path) = (&session, "Caderno/Garden.md");
    let hash = session.vault.lock().unwrap().read(path).unwrap().hash;
    let args = &json!({ "path": path, "text": "\nA pond", "hash": hash });
    let project = cortex_store::file_lock::hold(&notes::metadata(dir, "p"));
    let (done, finished) = std::sync::mpsc::channel();
    let (free, changed) = std::thread::scope(|scope| {
        let change = scope.spawn(move || {
            let run = tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap();
            let (gate, id) = (Gate::new(Reader::Here), &session.id);
            let by = (&gate, "asks");
            run.block_on(notes::run(state, dir, None, id, NOTES_APPEND, args, by))
        });
        // Time for it to get to where it waits.
        std::thread::sleep(std::time::Duration::from_millis(700));
        assert!(!change.is_finished(), "it waits for the project");
        scope.spawn(move || {
            let _ = notes::undo(state, dir, "none");
            drop(session.vault.lock().unwrap());
            let _ = done.send(());
        });
        let free = finished.recv_timeout(std::time::Duration::from_secs(5));
        drop(project);
        (free, change.join().unwrap())
    });
    assert!(free.is_ok(), "the folder was held");
    assert!(changed.is_some());
}
