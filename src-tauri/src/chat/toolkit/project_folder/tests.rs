//! Tests of the plain-text copy of a project's artifacts: what it writes and where, when it
//! writes, what it refuses, and that it never deletes.

use super::*;
use crate::chat::store::{save_conversation, save_projects, Conversation, Project, ShareMode};
use std::path::PathBuf;

/// The gallery's items of project `project`: what the Files tab shows, as the window filters them.
fn list_in(d: &std::path::Path, project: &str) -> Vec<crate::chat::gallery::GalleryItem> {
    crate::chat::gallery::list(d)
        .into_iter()
        .filter(|i| i.project_id.as_deref() == Some(project))
        .collect()
}

/// A data folder with projects `p1` and `p2`, chat `c1` in `p1`, `c2` in `p2` and `c3` in none.
fn data() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let project = |id: &str| Project {
        id: id.into(),
        name: format!("Project {id}"),
        instructions: String::new(),
        tone: String::new(),
        icon: String::new(),
        library_id: None,
        repo_ids: vec![],
        agent_ids: vec![],
        share_mode: ShareMode::Cards,
        sources: Vec::new(),
    };
    save_projects(d, &[project("p1"), project("p2")]).unwrap();
    for (chat, project) in [("c1", Some("p1")), ("c2", Some("p2")), ("c3", None)] {
        save_conversation(
            d,
            &Conversation::new(chat.into(), project.map(Into::into), None),
        )
        .unwrap();
    }
    dir
}

fn write(d: &Path, chat: &str, id: Option<&str>, title: &str, content: &str) -> String {
    crate::chat::canvas::write(d, chat, id, Some(title), content, "assistant")
        .unwrap()
        .id
}

fn envelope(d: &Path, id: &str) -> Envelope {
    ArtifactStore::local(d).load(&id.parse().unwrap()).unwrap()
}

fn read(path: PathBuf) -> String {
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn turn_on(d: &Path, project: &str, folder: &Path) -> (usize, usize) {
    match choose(d, project, folder).unwrap() {
        FolderChoice::Chosen { copied, failed, .. } => (copied, failed),
        other => panic!("not chosen: {other:?}"),
    }
}

#[test]
fn new_artifacts_name_their_chats_project() {
    let dir = data();
    let d = dir.path();
    let id = write(d, "c1", None, "Plan", "# Plan");
    let origin = envelope(d, &id).provenance.origin.unwrap();
    assert_eq!(origin.project_id.as_ref().map(|p| p.as_str()), Some("p1"));
    let outside = write(d, "c3", None, "Loose", "x");
    assert!(envelope(d, &outside)
        .provenance
        .origin
        .unwrap()
        .project_id
        .is_none());
}

#[test]
fn an_artifact_belongs_to_its_envelopes_project_then_its_origins_then_its_chats() {
    let dir = data();
    let d = dir.path();
    let id = write(d, "c3", None, "Loose", "x");
    let mut e = envelope(d, &id);
    let mut chats = HashMap::new();
    assert_eq!(project_of(&e, &chats), None);
    // An artifact made before R4.6 follows its chat.
    chats.insert("c3".to_string(), "p2".to_string());
    assert_eq!(project_of(&e, &chats).as_deref(), Some("p2"));
    e.provenance.origin.as_mut().unwrap().project_id = Some("p1".try_into().unwrap());
    assert_eq!(project_of(&e, &chats).as_deref(), Some("p1"));
    e.project_id = Some("p9".try_into().unwrap());
    assert_eq!(project_of(&e, &chats).as_deref(), Some("p9"));
}

#[test]
fn the_files_tab_lists_only_the_projects_artifacts() {
    let dir = data();
    let d = dir.path();
    let mine = write(d, "c1", None, "Mine", "a");
    write(d, "c2", None, "Theirs", "b");
    write(d, "c3", None, "Loose", "c");
    let ids: Vec<String> = list_in(d, "p1").into_iter().map(|i| i.id).collect();
    assert_eq!(ids, [mine]);
    assert!(list_in(d, "p3").is_empty());
}

#[test]
fn turning_it_on_writes_readable_files_of_the_project_only() {
    let dir = data();
    let d = dir.path();
    let out = tempfile::tempdir().unwrap();
    let doc = write(
        d,
        "c1",
        None,
        "Plano de marketing",
        "# Plano\n\nVender mais.",
    );
    let diagram = crate::chat::canvas::write_kind(
        d,
        "c1",
        None,
        Some("Flow"),
        "flowchart LR\n  A --> B",
        "assistant",
        Some("diagram"),
    )
    .unwrap()
    .id;
    let other = write(d, "c2", None, "Other", "not this one");
    assert_eq!(turn_on(d, "p1", out.path()), (2, 0));
    let root = out.path().canonicalize().unwrap();
    let doc_dir = copied_folder(&root, &envelope(d, &doc)).unwrap();
    let name = doc_dir.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(
        name,
        format!("plano-de-marketing-{}", envelope(d, &doc).id.last8())
    );
    assert_eq!(
        read(doc_dir.join("source/document.md")),
        "# Plano\n\nVender mais."
    );
    let manifest = Envelope::from_json(&read(doc_dir.join(MANIFEST))).unwrap();
    assert_eq!(manifest.id.to_string(), doc);
    let diagram_dir = copied_folder(&root, &envelope(d, &diagram)).unwrap();
    let mermaid: Vec<_> = walkdir::WalkDir::new(diagram_dir.join("source"))
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| read(e.into_path()))
        .collect();
    assert_eq!(mermaid, ["flowchart LR\n  A --> B"]);
    assert!(copied_folder(&root, &envelope(d, &other)).is_none());
    assert_eq!(folder(d, "p1").unwrap().path, root.to_string_lossy());
    assert!(list_in(d, "p1").iter().all(|i| i.copied));
    assert!(!list_in(d, "p2")[0].copied);
}

#[test]
fn an_edit_a_new_artifact_and_an_export_reach_the_folder() {
    let dir = data();
    let d = dir.path();
    let out = tempfile::tempdir().unwrap();
    let doc = write(d, "c1", None, "Plan", "v1");
    turn_on(d, "p1", out.path());
    let root = out.path().canonicalize().unwrap();
    write(d, "c1", Some(&doc), "Plan", "v2");
    let doc_dir = copied_folder(&root, &envelope(d, &doc)).unwrap();
    assert_eq!(read(doc_dir.join("source/document.md")), "v2");
    // A new title keeps the folder.
    write(d, "c1", Some(&doc), "Final plan", "v3");
    assert_eq!(copied_folder(&root, &envelope(d, &doc)).unwrap(), doc_dir);
    assert_eq!(read(doc_dir.join("source/document.md")), "v3");
    let later = write(d, "c1", None, "Later", "new");
    assert!(copied_folder(&root, &envelope(d, &later)).is_some());
    let target = out.path().join("outside.docx");
    crate::chat::document_export::export_to(
        d,
        &doc,
        crate::chat::document_export::DocumentFormat::Docx,
        &target,
    )
    .unwrap();
    let docx = std::fs::read(doc_dir.join("exports/document.docx")).unwrap();
    assert!(docx.starts_with(b"PK"), "a DOCX is a zip");
}

#[test]
fn turning_it_off_stops_the_writing_and_leaves_the_files() {
    let dir = data();
    let d = dir.path();
    let out = tempfile::tempdir().unwrap();
    let doc = write(d, "c1", None, "Plan", "v1");
    turn_on(d, "p1", out.path());
    let root = out.path().canonicalize().unwrap();
    let doc_dir = copied_folder(&root, &envelope(d, &doc)).unwrap();
    stop(d, "p1").unwrap();
    assert_eq!(folder(d, "p1"), None);
    write(d, "c1", Some(&doc), "Plan", "v2");
    let later = write(d, "c1", None, "Later", "new");
    assert_eq!(read(doc_dir.join("source/document.md")), "v1");
    assert!(copied_folder(&root, &envelope(d, &later)).is_none());
    // Deleting the artifact leaves its copy too.
    crate::chat::gallery::delete(d, &doc).unwrap();
    assert_eq!(read(doc_dir.join("source/document.md")), "v1");
}

#[test]
fn deleting_an_artifact_leaves_its_copy() {
    let dir = data();
    let d = dir.path();
    let out = tempfile::tempdir().unwrap();
    let doc = write(d, "c1", None, "Plan", "kept");
    turn_on(d, "p1", out.path());
    let root = out.path().canonicalize().unwrap();
    let doc_dir = copied_folder(&root, &envelope(d, &doc)).unwrap();
    crate::chat::gallery::delete(d, &doc).unwrap();
    assert_eq!(read(doc_dir.join("source/document.md")), "kept");
}

#[test]
fn a_git_folder_the_data_folder_and_a_missing_folder_are_refused() {
    let dir = data();
    let d = dir.path();
    let refused = |folder: &Path, project: &str| match choose(d, project, folder).unwrap() {
        FolderChoice::Refused { reason } => Some(reason),
        _ => None,
    };
    let repo = tempfile::tempdir().unwrap();
    let git = repo.path().join(".git");
    std::fs::create_dir_all(git.join("objects")).unwrap();
    assert_eq!(refused(&git, "p1"), Some(FolderRefusal::Git));
    assert_eq!(
        refused(&git.join("objects"), "p1"),
        Some(FolderRefusal::Git)
    );
    let inside = d.join("chat");
    std::fs::create_dir_all(&inside).unwrap();
    assert_eq!(refused(&inside, "p1"), Some(FolderRefusal::InsideData));
    assert_eq!(
        refused(&repo.path().join("missing"), "p1"),
        Some(FolderRefusal::NotFolder)
    );
    assert_eq!(refused(repo.path(), "nope"), Some(FolderRefusal::NoProject));
    assert_eq!(folder(d, "p1"), None, "nothing refused was kept");
    // The repository's own root is fine: the copy goes beside `.git`, never into it.
    write(d, "c1", None, "Plan", "x");
    assert_eq!(turn_on(d, "p1", repo.path()), (1, 0));
}

#[test]
fn paths_that_climb_out_or_into_git_are_refused() {
    let out = tempfile::tempdir().unwrap();
    let root = out.path().canonicalize().unwrap();
    for path in [
        "../escape.md",
        "a/../../escape.md",
        ".git/config",
        "a/.GIT/x",
        "/etc/x",
    ] {
        let outcome = write_confined(&root, path, b"x", true).unwrap();
        assert!(
            matches!(outcome, CopyOutcome::Refused { .. }),
            "{path}: {outcome:?}"
        );
    }
    assert!(!out.path().parent().unwrap().join("escape.md").exists());
    assert!(!root.join(".git").exists());
}

/// The folder the file goes in becomes a link to another place once it was looked at.
#[cfg(target_os = "linux")]
#[test]
fn a_copy_stays_in_the_folder_when_it_changes_under_it() {
    use crate::support::folder::testing::before_opening;
    for (path, looks) in [("doc/new.md", 1), ("doc/old.md", 1), ("doc/old.md", 2)] {
        let base = tempfile::tempdir().unwrap();
        let real = base.path().canonicalize().unwrap();
        let (root, elsewhere) = (real.join("folder"), real.join("elsewhere"));
        for dir in [&root.join("doc"), &elsewhere] {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join("old.md"), "theirs").unwrap();
        }
        let (doc, away, mut seen) = (root.join("doc"), elsewhere.clone(), 0);
        let changing = before_opening(move |opened| {
            seen += usize::from(opened.starts_with(&doc));
            if seen == looks && !doc.is_symlink() {
                std::fs::rename(&doc, doc.with_extension("moved")).unwrap();
                std::os::unix::fs::symlink(&away, &doc).unwrap();
            }
        });
        let outcome = write_confined(&root, path, b"ours", true).unwrap();
        drop(changing);
        assert!(root.join("doc").is_symlink(), "{path}: nothing changed");
        let refused = CopyOutcome::Refused {
            reason: crate::chat::code::Refusal::Link,
        };
        assert_eq!(outcome, refused, "{path}, look {looks}");
        assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 1);
        let kept = std::fs::read_to_string(elsewhere.join("old.md")).unwrap();
        assert_eq!(kept, "theirs");
    }
}

#[cfg(unix)]
#[test]
fn a_link_in_the_folder_is_not_followed() {
    let dir = data();
    let d = dir.path();
    let out = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let doc = write(d, "c1", None, "Plan", "v1");
    turn_on(d, "p1", out.path());
    let root = out.path().canonicalize().unwrap();
    let doc_dir = copied_folder(&root, &envelope(d, &doc)).unwrap();
    // The artifact's folder is replaced by a link to another place.
    std::fs::rename(&doc_dir, root.join("moved")).unwrap();
    std::os::unix::fs::symlink(elsewhere.path(), &doc_dir).unwrap();
    write(d, "c1", Some(&doc), "Plan", "v2");
    assert_eq!(
        std::fs::read_dir(elsewhere.path()).unwrap().count(),
        0,
        "written through a link"
    );
    // A link at the file itself is refused too.
    std::fs::remove_file(&doc_dir).unwrap();
    std::fs::rename(root.join("moved"), &doc_dir).unwrap();
    let target = elsewhere.path().join("target.md");
    std::fs::write(&target, "theirs").unwrap();
    std::fs::remove_file(doc_dir.join("source/document.md")).unwrap();
    std::os::unix::fs::symlink(&target, doc_dir.join("source/document.md")).unwrap();
    write(d, "c1", Some(&doc), "Plan", "v3");
    assert_eq!(read(target), "theirs");
}
