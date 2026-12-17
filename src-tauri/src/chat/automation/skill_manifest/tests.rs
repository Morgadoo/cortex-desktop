use super::*;
use crate::chat::artifact_gate::{Gate, Reader};
use crate::chat::skills;
use crate::chat::tool_names::USE_SKILL;
use serde_json::json;

fn skill_artifacts(config_dir: &Path) -> Vec<Envelope> {
    ArtifactStore::local(config_dir)
        .list()
        .into_iter()
        .filter(|e| e.artifact_type == ArtifactType::Skill)
        .collect()
}

/// The plan's check for R8.25: "uma competência aparece no armazém com origem".
#[test]
fn a_skill_appears_in_the_store_with_its_origin() {
    let dir = tempfile::tempdir().unwrap();
    let chat = "0b1c2d3e-0000-4000-8000-000000000001";
    skills::save_from(
        dir.path(),
        "weekly-report",
        "Use when writing the weekly report.",
        "1. Gather.\n2. Write.",
        &SkillSource::Assistant {
            chat: Some(chat.into()),
        },
    )
    .unwrap();
    let found = skill_artifacts(dir.path());
    assert_eq!(found.len(), 1);
    let skill = &found[0];
    assert_eq!(skill.title, "weekly-report");
    assert_eq!(skill.provenance.created_by.id.as_str(), CORTEX);
    assert_eq!(skill.provenance.ai_generated, AiGenerated::Generated);
    let origin = skill.provenance.origin.as_ref().unwrap();
    assert_eq!(origin.chat_id.as_ref().unwrap().to_string(), chat);
    assert_eq!(skill.classification, Classification::Internal);
    // Its source is the SKILL.md the folder holds, byte for byte.
    let store = ArtifactStore::local(dir.path());
    let text = store
        .file(skill.head_version().unwrap(), SOURCE)
        .unwrap()
        .unwrap();
    let on_disk = std::fs::read(dir.path().join("skills/weekly-report/SKILL.md")).unwrap();
    assert_eq!(text, on_disk);
    let seen = origin_of(dir.path(), "weekly-report");
    assert_eq!(seen.by, SkillMaker::Assistant);
    assert_eq!(seen.chat_id.as_deref(), Some(chat));
}

fn origin_of(config_dir: &Path, name: &str) -> SkillOrigin {
    origin(config_dir, name).expect("the skill has an artifact")
}

#[test]
fn imported_and_written_skills_say_where_they_came_from() {
    let dir = tempfile::tempdir().unwrap();
    let link = "https://example.com/skills/report/SKILL.md";
    skills::save_from(
        dir.path(),
        "from-link",
        "d",
        "b",
        &SkillSource::Link(link.into()),
    )
    .unwrap();
    skills::save_from(
        dir.path(),
        "from-file",
        "d",
        "b",
        &SkillSource::File("report".into()),
    )
    .unwrap();
    skills::save(dir.path(), "mine", "d", "b").unwrap();
    let linked = origin_of(dir.path(), "from-link");
    assert_eq!(linked.by, SkillMaker::Imported);
    assert_eq!(linked.imported.as_deref(), Some(link));
    let filed = origin_of(dir.path(), "from-file");
    assert_eq!(filed.imported.as_deref(), Some("report"));
    let mine = origin_of(dir.path(), "mine");
    assert_eq!(mine.by, SkillMaker::You);
    assert_eq!(mine.chat_id, None);
    assert_eq!(mine.imported, None);
}

#[test]
fn a_new_save_adds_a_version_and_keeps_the_origin_and_delete_removes_it() {
    let dir = tempfile::tempdir().unwrap();
    let from = SkillSource::Link("https://example.com/s/SKILL.md".into());
    skills::save_from(dir.path(), "tidy", "d", "one", &from).unwrap();
    // The person edits it later: a version by them, the origin as it was.
    skills::save(dir.path(), "tidy", "d", "two").unwrap();
    let found = skill_artifacts(dir.path());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].versions.len(), 2);
    assert_eq!(origin_of(dir.path(), "tidy").by, SkillMaker::Imported);
    skills::delete(dir.path(), "tidy").unwrap();
    assert!(skill_artifacts(dir.path()).is_empty());
    assert!(origin(dir.path(), "tidy").is_none());
}

#[test]
fn a_new_skill_takes_the_default_classification() {
    let dir = tempfile::tempdir().unwrap();
    let mut privacy = crate::chat::privacy::load(dir.path());
    privacy.default_classification = Classification::Confidential;
    crate::chat::privacy::save(dir.path(), &privacy).unwrap();
    skills::save(dir.path(), "payroll", "d", "b").unwrap();
    assert_eq!(
        classifications(dir.path())
            .get("payroll")
            .copied()
            .unwrap_or_default(),
        Classification::Confidential
    );
    // A skill with no artifact (built in, or saved before R8.25) counts as internal.
    assert_eq!(
        classifications(dir.path())
            .get("write-email")
            .copied()
            .unwrap_or_default(),
        Classification::Internal
    );
}

fn make_confidential(config_dir: &Path, name: &str) {
    skills::save(config_dir, name, "Use for salary questions.", "Pay grid: …").unwrap();
    let store = ArtifactStore::local(config_dir);
    let id = pick(store.list(), name).unwrap().id;
    store
        .set_classification(&id, Classification::Confidential)
        .unwrap();
}

#[tokio::test]
async fn the_gate_keeps_a_confidential_skill_from_a_cloud_model() {
    let dir = tempfile::tempdir().unwrap();
    make_confidential(dir.path(), "salaries");
    skills::save(dir.path(), "open-notes", "Use for notes.", "Write notes.").unwrap();
    let cloud = Gate::new(Reader::Cloud);
    let refused = crate::chat::builtins::run_gated(
        dir.path(),
        USE_SKILL,
        &json!({"name": "salaries"}),
        &cloud,
    )
    .await;
    assert!(refused.is_error, "{}", refused.text);
    assert!(refused.text.contains("salaries"), "{}", refused.text);
    assert!(!refused.text.contains("Pay grid"));
    // Nor is it named to that model, while the others are.
    let lets = readable_by(classifications(dir.path()), &cloud);
    assert!(!lets("salaries"));
    assert!(lets("open-notes"));
    assert!(lets("write-email"));
    // A search by words does not offer it either.
    let searched = crate::chat::builtins::run_gated(
        dir.path(),
        USE_SKILL,
        &json!({"name": "salary questions"}),
        &cloud,
    )
    .await;
    assert!(!searched.text.contains("salaries"), "{}", searched.text);

    // A model on this computer loads it, and the turn knows it read something confidential.
    let here = Gate::new(Reader::Here);
    let loaded = crate::chat::builtins::run_gated(
        dir.path(),
        USE_SKILL,
        &json!({"name": "salaries"}),
        &here,
    )
    .await;
    assert!(!loaded.is_error, "{}", loaded.text);
    assert!(loaded.text.contains("Pay grid"));
    assert!(here.read_confidential());
    assert!(readable_by(classifications(dir.path()), &here)("salaries"));
}
