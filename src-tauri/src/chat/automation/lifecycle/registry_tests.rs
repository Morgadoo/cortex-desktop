//! Registry reads across the save, review and restore paths and a fresh database connection.

use crate::chat::{artifacts::ArtifactStore, history, learning, script_tools, skills, traces};
use cortex_artifacts::{ArtifactType, Envelope};
use serde_json::json;
use std::path::Path;

fn check(d: &Path, kind: &str, name: &str, envelope: Envelope) -> traces::Artifact {
    let row = traces::artifact(d, kind, name).unwrap();
    let head = envelope.head_version().unwrap();
    assert_eq!(row.version, envelope.versions.len() as i64);
    assert_eq!(row.version_id, Some(head.id.to_string()));
    assert_eq!(row.hash.as_deref(), Some(head.content_hash.as_str()));
    assert!(traces::artifacts(d, None).contains(&row));
    row
}

fn tool(d: &Path) -> traces::Artifact {
    let envelope = ArtifactStore::local(d)
        .item("tools/script-counter")
        .unwrap()
        .unwrap();
    check(d, "script_tool", "counter", envelope)
}

fn skill(d: &Path) -> traces::Artifact {
    let envelope = ArtifactStore::local(d)
        .list()
        .into_iter()
        .find(|e| e.artifact_type == ArtifactType::Skill && e.title == "daily-review")
        .unwrap();
    check(d, "skill", "daily-review", envelope)
}

#[tokio::test]
async fn a_failed_trial_still_has_the_first_saved_version() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    script_tools::create(d, "chat", &json!({
        "name": "counter", "description": "Count once", "script": "function main() { throw new Error('trial'); }"
    })).await.unwrap();
    let row = tool(d);
    assert_eq!(row.version, 1);
    assert_eq!(row.status, "candidate");
}

#[tokio::test]
async fn registry_follows_the_manifest_through_review_restore_and_index_rebuild() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let draft = |description: &str| {
        json!({
            "name": "counter", "description": description, "script": "function main() { return 1; }"
        })
    };
    script_tools::create(d, "chat", &draft("Count once"))
        .await
        .unwrap();
    let first = tool(d);
    // Creation saves the candidate and then its successful regression check.
    assert_eq!(first.version, 2);
    script_tools::create(d, "chat", &draft("Count one item"))
        .await
        .unwrap();
    let edited = tool(d);
    assert_ne!(edited.hash, first.hash);
    script_tools::promote(d, "counter", None).await.unwrap();
    let active = tool(d);
    assert_eq!(active.status, "active");
    assert_ne!(active.version_id, edited.version_id);
    history::restore(d, "tools", "script-counter", &first.version_id.unwrap()).unwrap();
    let restored_tool = tool(d);
    assert_ne!(restored_tool.version_id, active.version_id);
    assert_eq!(
        script_tools::load(d, "counter").unwrap().description,
        "Count once"
    );

    let name = "daily-review";
    learning::keep(
        d,
        "agent",
        &learning::LearnedSkill {
            name: name.into(),
            description: "Review the day".into(),
            body: "List decisions.".into(),
        },
    )
    .unwrap();
    let original = skill(d);
    let body = skills::find(d, name).unwrap().body;
    skills::save(d, name, "Review decisions", &body).unwrap();
    let revised = skill(d);
    assert_ne!(revised.hash, original.hash);
    // Enabling a learned candidate changes its availability without changing SKILL.md.
    skills::set_enabled(d, name, true).unwrap();
    assert!(skills::find(d, name).unwrap().enabled);
    let enabled = skill(d);
    assert_eq!(enabled.status, "active");
    assert_eq!(enabled.version_id, revised.version_id);
    let previous = skills::history(d, name).unwrap().remove(0);
    skills::restore(d, name, &previous.id).unwrap();
    let restored_skill = skill(d);
    assert_eq!(restored_skill.hash, original.hash);
    assert_ne!(restored_skill.version_id, original.version_id);

    traces::forget(d);
    std::fs::remove_file(ArtifactStore::local(d).root().join("items.json")).unwrap();
    assert_eq!(
        traces::artifact(d, "script_tool", "counter").unwrap(),
        restored_tool
    );
    assert_eq!(tool(d), restored_tool);
    assert_eq!(skill(d), restored_skill);
    skills::delete(d, name).unwrap();
    let missing = traces::artifact(d, "skill", name).unwrap();
    assert_eq!(
        (missing.version, missing.version_id, missing.hash),
        (0, None, None)
    );
}
