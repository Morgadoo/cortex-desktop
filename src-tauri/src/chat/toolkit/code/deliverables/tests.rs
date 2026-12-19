//! A task's deliverables and "Copy to repository", against real, temporary git repositories.

use super::super::tasks::tests::World;
use super::*;
use crate::chat::code::{archive_task, changes, CodeTask, Repo};

const DIAGRAM: &str = "graph TD\n  A[Login] --> B[Session]\n";

/// A diagram made by the assistant in `chat`.
fn diagram(config: &Path, chat: &str, title: &str) -> String {
    crate::chat::canvas::write_kind(
        config,
        chat,
        None,
        Some(title),
        DIAGRAM,
        "assistant",
        Some("diagram"),
    )
    .unwrap()
    .id
}

fn origin(config: &Path, id: &str) -> cortex_artifacts::Origin {
    let store = crate::chat::artifacts::ArtifactStore::local(config);
    let envelope = store.load(&id.parse().unwrap()).unwrap();
    envelope.validate().unwrap();
    envelope.provenance.origin.unwrap()
}

fn setup() -> Option<(World, Repo, CodeTask)> {
    let w = World::new()?;
    let repo = w.add();
    let task = w.task(&repo, "Login refactor");
    Some((w, repo, task))
}

#[test]
fn an_artifact_made_in_a_task_chat_records_the_task_and_its_repository() {
    let Some((w, repo, task)) = setup() else {
        return;
    };
    let id = diagram(&w.config, &task.conversations[0], "Architecture");
    let o = origin(&w.config, &id);
    assert_eq!(
        o.chat_id.as_ref().map(ToString::to_string).as_deref(),
        Some(task.conversations[0].as_str())
    );
    assert_eq!(
        o.code_task_id.as_ref().map(ToString::to_string),
        Some(task.id.clone())
    );
    assert_eq!(o.repo_id.as_ref().map(ToString::to_string), Some(repo.id));
    // An image made there too.
    let image = crate::chat::canvas::create_image(
        &w.config,
        &task.conversations[0],
        "Fox",
        "png",
        b"png".to_vec(),
    )
    .unwrap();
    assert!(origin(&w.config, &image.id).code_task_id.is_some());

    // A chat outside any task: its chat alone.
    let plain =
        crate::chat::canvas::write(&w.config, "c1", None, Some("Notes"), "# Notes", "assistant")
            .unwrap();
    let o = origin(&w.config, &plain.id);
    assert!(o.chat_id.is_some());
    assert!(o.code_task_id.is_none() && o.repo_id.is_none());
}

#[test]
fn the_gallery_and_the_task_list_its_deliverables() {
    let Some((w, repo, task)) = setup() else {
        return;
    };
    let other = w.task(&repo, "Fix the footer");
    let mine = diagram(&w.config, &task.conversations[0], "Architecture");
    let theirs = diagram(&w.config, &other.conversations[0], "Footer");
    crate::chat::canvas::write(&w.config, "c1", None, Some("Notes"), "# Notes", "assistant")
        .unwrap();

    let items = crate::chat::gallery::list(&w.config);
    let item = items.iter().find(|i| i.id == mine).unwrap();
    let t = item.task.as_ref().unwrap();
    assert_eq!(t.id, task.id);
    assert_eq!(t.title.as_deref(), Some("Login refactor"));
    assert_eq!(t.repo_name.as_deref(), Some("app"));
    assert_eq!(t.repo_id.as_deref(), Some(repo.id.as_str()));
    assert_eq!(t.chat_id.as_deref(), Some(task.conversations[0].as_str()));
    assert_eq!(t.worktree.as_deref(), Some(task.worktree.as_str()));
    assert!(t.copyable);
    let notes = items.iter().find(|i| i.title == "Notes").unwrap();
    assert!(notes.task.is_none());

    let ids = |conv: &str| -> Vec<String> {
        deliverables(&w.config, conv)
            .into_iter()
            .map(|i| i.id)
            .collect()
    };
    assert_eq!(ids(&task.conversations[0]), std::slice::from_ref(&mine));
    assert_eq!(ids(&other.conversations[0]), [theirs]);
    assert!(ids("c1").is_empty(), "a chat outside a task has none");

    // The task gone: the card still says which repository, and nothing can be copied.
    let file = w
        .config
        .join("chat/repos")
        .join(&repo.id)
        .join("tasks")
        .join(format!("{}.json", task.id));
    std::fs::remove_file(file).unwrap();
    let items = crate::chat::gallery::list(&w.config);
    let t = items
        .iter()
        .find(|i| i.id == mine)
        .unwrap()
        .task
        .clone()
        .unwrap();
    assert_eq!(t.title, None);
    assert_eq!(t.repo_name.as_deref(), Some("app"));
    assert!(!t.copyable && t.chat_id.is_none());
}

#[test]
fn the_proposed_path_is_in_docs_with_the_files_extension() {
    let Some((w, _, task)) = setup() else {
        return;
    };
    let id = diagram(&w.config, &task.conversations[0], "Arquitetura do Login!");
    assert_eq!(
        proposed_path(&w.config, &id).unwrap(),
        "docs/arquitetura-do-login.mmd"
    );
    let doc = crate::chat::canvas::write(
        &w.config,
        &task.conversations[0],
        None,
        Some("???"),
        "# Plan",
        "assistant",
    )
    .unwrap();
    assert_eq!(
        proposed_path(&w.config, &doc.id).unwrap(),
        "docs/artifact.md"
    );
}

#[test]
fn paths_are_checked_as_text() {
    for ok in ["docs/a.md", "a.md", "docs\\deep/a.mmd", " docs/a.md "] {
        assert!(safe_relative(ok).is_ok(), "{ok}");
    }
    for (path, why) in [
        ("", Refusal::Invalid),
        ("   ", Refusal::Invalid),
        ("../outside.md", Refusal::Outside),
        ("docs/../../outside.md", Refusal::Outside),
        ("/tmp/outside.md", Refusal::Outside),
        ("\\\\server\\share\\a.md", Refusal::Outside),
        ("C:\\Users\\a.md", Refusal::Outside),
        ("c:a.md", Refusal::Outside),
        (".git/hooks/pre-commit", Refusal::Git),
        ("src/.GIT/config", Refusal::Git),
        ("docs/./a.md", Refusal::Invalid),
        ("docs//a.md", Refusal::Invalid),
        ("docs/", Refusal::Invalid),
        ("docs/a?.md", Refusal::Invalid),
        ("docs/a.md.", Refusal::Invalid),
        ("docs/NUL.md", Refusal::Invalid),
        ("docs/com1", Refusal::Invalid),
        ("docs/a\u{7}.md", Refusal::Invalid),
    ] {
        assert_eq!(safe_relative(path), Err(why), "{path:?}");
    }
    assert!(safe_relative("docs/com0.md").is_ok());
    assert!(safe_relative("docs/console.md").is_ok());
}

/// Every file under `dir`, relative, without following links.
fn files_under(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = walkdir::WalkDir::new(dir)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| !e.path().components().any(|c| c.as_os_str() == ".git"))
        .filter(|e| e.file_type().is_file())
        .map(|e| {
            e.path()
                .strip_prefix(dir)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    out.sort();
    out
}

#[test]
fn a_copy_writes_inside_the_worktree_only() {
    let Some((w, _, task)) = setup() else {
        return;
    };
    let id = diagram(&w.config, &task.conversations[0], "Architecture");
    let tree = Path::new(&task.worktree);
    let before = files_under(tree);
    let refused = |path: &str| copy_to_worktree(&w.config, &id, path, true).unwrap();
    let outside = w.base.path().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    let escape = format!("../{}", "outside/a.mmd");
    assert_eq!(
        refused(&escape),
        CopyOutcome::Refused {
            reason: Refusal::Outside
        }
    );
    let absolute = outside.join("b.mmd");
    assert_eq!(
        refused(absolute.to_str().unwrap()),
        CopyOutcome::Refused {
            reason: Refusal::Outside
        }
    );
    for git in [".git/hooks/pre-commit", ".GIT/config", "src/.git/x"] {
        assert_eq!(
            refused(git),
            CopyOutcome::Refused {
                reason: Refusal::Git
            },
            "{git}"
        );
    }
    #[cfg(unix)]
    {
        // A folder that is a link to one outside, and a file that is a link to one outside.
        std::os::unix::fs::symlink(&outside, tree.join("docs")).unwrap();
        assert_eq!(
            refused("docs/plan.mmd"),
            CopyOutcome::Refused {
                reason: Refusal::Link
            }
        );
        std::fs::write(outside.join("target.mmd"), "keep").unwrap();
        std::os::unix::fs::symlink(outside.join("target.mmd"), tree.join("link.mmd")).unwrap();
        assert_eq!(
            refused("link.mmd"),
            CopyOutcome::Refused {
                reason: Refusal::Link
            }
        );
        assert_eq!(
            std::fs::read_to_string(outside.join("target.mmd")).unwrap(),
            "keep"
        );
        std::fs::remove_file(tree.join("docs")).unwrap();
        std::fs::remove_file(tree.join("link.mmd")).unwrap();
    }
    // A file where a folder must be, and a folder where the file goes.
    assert_eq!(
        refused("a.txt/b.mmd"),
        CopyOutcome::Refused {
            reason: Refusal::Folder
        }
    );
    std::fs::create_dir_all(tree.join("dir")).unwrap();
    assert_eq!(
        refused("dir"),
        CopyOutcome::Refused {
            reason: Refusal::Folder
        }
    );
    std::fs::remove_dir(tree.join("dir")).unwrap();
    assert_eq!(
        files_under(tree),
        before,
        "nothing was written in the worktree"
    );
    let left: &[&str] = if cfg!(unix) { &["target.mmd"] } else { &[] };
    assert_eq!(files_under(&outside), left, "nothing was written outside");
}

#[test]
fn a_copied_file_is_an_uncommitted_change_of_the_task() {
    let Some((w, _, task)) = setup() else {
        return;
    };
    let id = diagram(&w.config, &task.conversations[0], "Architecture");
    let path = proposed_path(&w.config, &id).unwrap();
    assert_eq!(
        copy_to_worktree(&w.config, &id, &path, false).unwrap(),
        CopyOutcome::Copied {
            path: "docs/architecture.mmd".into()
        }
    );
    let written = Path::new(&task.worktree).join("docs/architecture.mmd");
    assert_eq!(std::fs::read_to_string(&written).unwrap(), DIAGRAM);
    let listed = changes(&task.worktree).unwrap();
    let file = listed
        .files
        .iter()
        .find(|f| f.path.contains("architecture.mmd"))
        .unwrap_or_else(|| panic!("not in the changes: {:?}", listed.files));
    assert_eq!(file.status, "untracked");
    assert!(
        !w.repo.join("docs").exists(),
        "the main checkout is unchanged"
    );

    // Again: nothing written until replacing is asked.
    std::fs::write(&written, "mine").unwrap();
    assert_eq!(
        copy_to_worktree(&w.config, &id, &path, false).unwrap(),
        CopyOutcome::Exists {
            path: "docs/architecture.mmd".into()
        }
    );
    assert_eq!(std::fs::read_to_string(&written).unwrap(), "mine");
    assert!(matches!(
        copy_to_worktree(&w.config, &id, &path, true).unwrap(),
        CopyOutcome::Copied { .. }
    ));
    assert_eq!(std::fs::read_to_string(&written).unwrap(), DIAGRAM);
}

#[test]
fn an_archived_task_or_a_plain_chat_artifact_is_not_copied() {
    let Some((w, _, task)) = setup() else {
        return;
    };
    let id = diagram(&w.config, &task.conversations[0], "Architecture");
    let plain =
        crate::chat::canvas::write(&w.config, "c1", None, Some("Notes"), "# N", "assistant")
            .unwrap();
    let gone = CopyOutcome::Refused {
        reason: Refusal::TaskGone,
    };
    assert_eq!(
        copy_to_worktree(&w.config, &plain.id, "notes.md", false).unwrap(),
        gone
    );
    archive_task(&w.config, &task.id, true).unwrap();
    assert_eq!(
        copy_to_worktree(&w.config, &id, "docs/a.mmd", false).unwrap(),
        gone
    );
    assert!(!Path::new(&task.worktree).exists());
}
