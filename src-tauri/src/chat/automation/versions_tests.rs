//! Version history with the stores that keep versions: memories, instructions, notebooks and
//! knowledge pages, reverted and compared through `history`. The history core is
//! `cortex_store::versions`; these need the app's modules.

use crate::chat::versions::{keep, list};
use serde_json::json;

#[test]
fn a_memory_change_can_be_reverted() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let mut memories = crate::chat::memory::load(d);
    crate::chat::memory::add(&mut memories, "The user prefers metric units.", "chat").unwrap();
    crate::chat::memory::save(d, &memories).unwrap();
    let before = crate::chat::memory::load(d);
    crate::chat::memory::add(&mut memories, "The user lives in Lisbon.", "chat").unwrap();
    crate::chat::memory::save(d, &memories).unwrap();
    assert_ne!(crate::chat::memory::load(d), before);

    let newest = list(d, "memories", "all").unwrap().remove(0);
    crate::chat::history::restore(d, "memories", "all", &newest.id).unwrap();
    assert_eq!(crate::chat::memory::load(d), before);
    // The version the revert replaced is kept, so the revert can be undone too.
    let undo = list(d, "memories", "all").unwrap().remove(0);
    crate::chat::history::restore(d, "memories", "all", &undo.id).unwrap();
    assert_eq!(crate::chat::memory::load(d), memories);
    assert!(crate::chat::history::restore(d, "memories", "all", "nope").is_err());
}

#[test]
fn pages_instructions_and_notebooks_can_be_reverted() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let mut first = crate::chat::store::load_instructions(d);
    first.name = "Ana".into();
    crate::chat::store::save_instructions(d, &first).unwrap();
    let mut second = first.clone();
    second.name = "Rui".into();
    crate::chat::store::save_instructions(d, &second).unwrap();
    let v = list(d, "instructions", "user").unwrap().remove(0);
    crate::chat::history::restore(d, "instructions", "user", &v.id).unwrap();
    assert_eq!(crate::chat::store::load_instructions(d).name, "Ana");

    crate::chat::agents::save_notebook(d, "a1", "first notes").unwrap();
    crate::chat::agents::save_notebook(d, "a1", "second notes").unwrap();
    let v = list(d, "notebooks", "a1").unwrap().remove(0);
    crate::chat::history::restore(d, "notebooks", "a1", &v.id).unwrap();
    assert_eq!(crate::chat::agents::notebook(d, "a1"), "first notes");

    crate::chat::knowledge::save_all(d, &[]).unwrap();
    let page: crate::chat::knowledge::Page = serde_json::from_value(json!({
        "id": "p1", "title": "T", "body": "B", "author": "user",
        "updatedAt": "2026-11-01T00:00:00Z"
    }))
    .unwrap();
    crate::chat::knowledge::save_all(d, std::slice::from_ref(&page)).unwrap();
    let v = list(d, "knowledge", "pages").unwrap().remove(0);
    crate::chat::history::restore(d, "knowledge", "pages", &v.id).unwrap();
    assert!(crate::chat::knowledge::load(d).is_empty());
}

#[test]
fn a_version_diffs_against_the_one_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let one = serde_json::json!({ "text": "first", "n": 1 });
    let two = serde_json::json!({ "text": "second", "n": 1 });
    let three = serde_json::json!({ "text": "third", "n": 1 });
    keep(d, "memories", "all", &one, &two).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    keep(d, "memories", "all", &two, &three).unwrap();
    let versions = list(d, "memories", "all").unwrap();
    let oldest = &versions[1].id;
    let text = crate::chat::history::diff(d, "memories", "all", oldest, None).unwrap();
    assert!(
        text.contains("-   \"text\": \"first\"") && text.contains("+   \"text\": \"second\""),
        "{text}"
    );
    let newest = &versions[0].id;
    assert!(
        crate::chat::history::diff(d, "memories", "all", newest, Some(&three))
            .unwrap()
            .contains("third")
    );
    // Without `current`, the newest version is compared with the item as it is now.
    let to_now = crate::chat::history::diff(d, "memories", "all", newest, None).unwrap();
    assert!(to_now.contains("-   \"text\": \"second\""), "{to_now}");
    assert!(crate::chat::history::diff(d, "secrets", "all", newest, None).is_err());
}

#[test]
fn agents_and_workflows_are_listed_and_restored_from_the_store() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let agent = crate::chat::agents::Agent {
        id: "a1".into(),
        name: "Researcher".into(),
        instructions: "Cite sources.".into(),
        ..Default::default()
    };
    crate::chat::agents::save(d, agent.clone()).unwrap();
    for text in ["Cite sources. Be brief.", "Cite sources. Be very brief."] {
        let mut changed = agent.clone();
        changed.instructions = text.into();
        crate::chat::agents::save(d, changed).unwrap();
    }
    let earlier = list(d, "agents", "a1").unwrap();
    assert_eq!(earlier.len(), 2, "both versions it replaced");
    assert_eq!(earlier[1].value["instructions"], "Cite sources.");
    crate::chat::history::restore(d, "agents", "a1", &earlier[1].id).unwrap();
    assert_eq!(
        crate::chat::agents::find(d, "a1").unwrap().instructions,
        "Cite sources."
    );
    assert_eq!(
        list(d, "agents", "a1").unwrap().len(),
        3,
        "the restore is a version"
    );

    let workflow: crate::chat::workflows::Workflow = serde_json::from_value(json!({
        "id": "w1", "name": "Weekly", "steps": ["Collect"]
    }))
    .unwrap();
    crate::chat::workflows::save(d, workflow.clone()).unwrap();
    let mut changed = workflow.clone();
    changed.steps = vec!["Collect".into(), "Send".into()];
    crate::chat::workflows::save(d, changed).unwrap();
    let earlier = list(d, "workflows", "w1").unwrap();
    crate::chat::history::restore(d, "workflows", "w1", &earlier[0].id).unwrap();
    let now = crate::chat::workflows::load(d);
    assert_eq!(
        now.iter().find(|w| w.id == "w1").unwrap().steps,
        ["Collect"]
    );
    // Nothing of it is in the gallery: these are internal artifacts.
    let store = crate::chat::artifacts::ArtifactStore::local(d);
    assert!(store
        .list()
        .iter()
        .all(|e| e.artifact_type.group() == cortex_artifacts::TypeGroup::Internal));
    assert!(!d.join("chat").join("versions").exists());
}

/// A version from before a memory was marked brings its text back, and not who could read it.
#[test]
fn an_earlier_version_opens_no_confidential_memory() {
    use crate::chat::memory::{self, Memories};
    use crate::chat::{history, kept_here};
    use cortex_artifacts::Classification::{Confidential, Internal};
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    let add = |fact: &str| {
        let add = |m: &mut Memories| memory::add(m, fact, "user");
        kept_here::change(dir, add).unwrap().1.id
    };
    let id = add("Earns MARKER");
    add("Likes tea");
    let newest = || list(dir, "memories", "all").unwrap().remove(0).id;
    let open = newest();
    kept_here::classify::<Memories>(dir, &id, Confidential).unwrap();
    history::restore(dir, "memories", "all", &open).unwrap();
    let only = || {
        let found = memory::load(dir).items.into_iter().find(|m| m.id == id);
        found.unwrap().class.now()
    };
    assert_eq!(memory::load(dir).items.len(), 1);
    assert_eq!(only(), Confidential);
    // Deleted since, it comes back as it was then.
    let clear = |m: &mut Memories| {
        m.items.clear();
        Ok(())
    };
    kept_here::change(dir, clear).unwrap();
    let mut settings = crate::chat::privacy::load(dir);
    settings.default_classification = Confidential;
    crate::chat::privacy::save(dir, &settings).unwrap();
    history::restore(dir, "memories", "all", &newest()).unwrap();
    assert_eq!(only(), Confidential);
    // It is not new content.
    history::restore(dir, "memories", "all", &open).unwrap();
    kept_here::change(dir, clear).unwrap();
    kept_here::change(dir, |m: &mut Memories| memory::add(m, "Likes tea", "user")).unwrap();
    let id = memory::load(dir).items[0].id.clone();
    kept_here::classify::<Memories>(dir, &id, Internal).unwrap();
    kept_here::change(dir, clear).unwrap();
    history::restore(dir, "memories", "all", &newest()).unwrap();
    assert_eq!(memory::load(dir).items[0].class.now(), Internal);
}

/// With the confidential list damaged, nothing says what is confidential now: a version from before the
/// mark is not put back, and neither file is written.
#[test]
fn no_version_is_put_back_while_the_confidential_list_cannot_be_read() {
    use crate::chat::memory::{self, Memories};
    use crate::chat::{history, kept_here};
    for damage in ["", "[{\"id\""] {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        let add = |fact: &str| {
            let add = |m: &mut Memories| memory::add(m, fact, "user");
            kept_here::change(dir, add).unwrap().1.id
        };
        let id = add("Earns MARKER");
        add("Likes tea");
        let before = list(dir, "memories", "all").unwrap().remove(0).id;
        let class = cortex_artifacts::Classification::Confidential;
        kept_here::classify::<Memories>(dir, &id, class).unwrap();
        let kept = dir.join("chat/canvases/confidential-memories.json");
        std::fs::write(&kept, damage).unwrap();
        let open = std::fs::read(dir.join("chat/memories.json")).unwrap();
        assert!(history::restore(dir, "memories", "all", &before).is_err());
        assert_eq!(std::fs::read(dir.join("chat/memories.json")).unwrap(), open);
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), damage);
    }
}
