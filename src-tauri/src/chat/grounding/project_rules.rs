//! Glossary, checks and drafts share the project Notes attachment.
use super::notes;
use crate::chat::{artifacts::ArtifactStore, code, decision_log, error::ChatError, store};
use cortex_vault::{rules, Vault};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

fn project(dir: &Path, id: &str) -> Result<store::Project, ChatError> {
    store::load_projects(dir)
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| ChatError::Invalid("There is no such project.".into()))
}

// Serialize with Notes detach and replacement for the duration of each operation.
fn root(dir: &Path, id: &str) -> Result<(cortex_store::file_lock::FileLock, PathBuf), ChatError> {
    let guard = cortex_store::file_lock::hold(&notes::metadata(dir, id));
    let data = dir.canonicalize().map_err(ChatError::internal)?;
    let root = notes::grant(dir, id)
        .map(|grant| grant.root)
        .filter(|p| {
            !p.starts_with(&data)
                && !data.starts_with(p)
                && p.canonicalize().as_ref().ok() == Some(p)
                && p.is_dir()
        })
        .ok_or_else(|| ChatError::Invalid("Choose a project vault first.".into()))?;
    Ok((guard, root))
}

pub(crate) fn terms(dir: &Path, id: &str, query: &str) -> Vec<String> {
    let read = || {
        let (_guard, root) = root(dir, id).ok()?;
        let path = root.join("Glossário.md");
        let meta = path.symlink_metadata().ok()?;
        if !meta.is_file() || meta.len() > 262144 {
            return None;
        }
        let mut source = String::new();
        fs::File::open(path)
            .ok()?
            .take(262145)
            .read_to_string(&mut source)
            .ok()?;
        Some(rules::glossary(&source, query))
    };
    read().unwrap_or_default()
}
pub(crate) async fn check(
    dir: PathBuf,
    id: String,
    approved: Vec<crate::tools::allowed_folder::AllowedFolder>,
) -> Result<Vec<rules::Finding>, ChatError> {
    tokio::task::spawn_blocking(move || {
        let project = project(&dir, &id)?;
        let (_guard, root) = root(&dir, &id)?;
        let vault = Vault::open(&root, &dir).map_err(ChatError::internal)?;
        let repos = code::list_repos(&dir)
            .into_iter()
            .filter(|r| {
                project.repo_ids.contains(&r.id)
                    && code::check_worktree_source(&approved, &r.path).is_ok()
            })
            .map(|r| (r.id, PathBuf::from(r.path)))
            .collect::<Vec<_>>();
        vault.check_rules(&repos).map_err(ChatError::internal)
    })
    .await
    .map_err(ChatError::internal)?
}

pub(crate) fn convert(
    dir: &Path,
    id: &str,
    decision: &str,
    rule: Option<&str>,
) -> Result<String, ChatError> {
    project(dir, id)?;
    let log = decision_log::stored::load(&ArtifactStore::local(dir), id)?;
    let active = log
        .active()
        .into_iter()
        .find(|d| d.id == decision)
        .ok_or_else(|| ChatError::Invalid("Decision is no longer active.".into()))?;
    let (folder, text) = match rule {
        Some(text) if rules::valid_rule(text) => ("Regras", text.to_owned()),
        Some(_) => {
            return Err(ChatError::Invalid(
                "Invalid rule or missing sentence".into(),
            ))
        }
        None => (
            "Visão",
            format!("---\ntype: Vision\n---\n{}\n", active.text),
        ),
    };
    if !decision.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(ChatError::Invalid("Invalid decision".into()));
    }
    let path = format!("{folder}/{decision}.md");
    let (_guard, root) = root(dir, id)?;
    let mut vault = Vault::open(&root, dir).map_err(ChatError::internal)?;
    vault
        .create_draft_in_folder(&path, &text)
        .map_err(ChatError::internal)?;
    Ok(path)
}
