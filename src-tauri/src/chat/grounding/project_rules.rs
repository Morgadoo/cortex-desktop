//! A local picker grant per project, separate from the Library and project exports.
use crate::chat::{artifacts::ArtifactStore, code, decision_log, error::ChatError, store};
use crate::support::settings_file::SettingsFile;
use cortex_vault::{rules, Vault};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub(crate) const ROOTS: SettingsFile<BTreeMap<String, PathBuf>> =
    SettingsFile::sealed("chat/rule-folders.json");
fn project(dir: &Path, id: &str) -> Result<store::Project, ChatError> {
    store::load_projects(dir)
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| ChatError::Invalid("There is no such project.".into()))
}
pub(crate) fn detach(dir: &Path, id: &str) -> Result<(), ChatError> {
    let mut roots = ROOTS.try_load(dir)?;
    if roots.remove(id).is_some() {
        ROOTS.save(dir, &roots)?;
    }
    Ok(())
}

pub(crate) fn attach(dir: &Path, id: &str, path: Option<&Path>) -> Result<(), ChatError> {
    project(dir, id)?;
    let Some(path) = path else {
        return detach(dir, id);
    };
    let invalid = || ChatError::Invalid("Invalid folder".into());
    let root = code::local_folder(path.to_str().ok_or_else(invalid)?)?;
    let data = dir.canonicalize().map_err(ChatError::internal)?;
    if path.is_symlink()
        || root.starts_with(&data)
        || data.starts_with(&root)
        || root
            .components()
            .any(|c| c.as_os_str().eq_ignore_ascii_case(".obsidian"))
    {
        return Err(invalid());
    }
    let mut roots = ROOTS.try_load(dir)?;
    roots.insert(id.into(), root);
    ROOTS.save(dir, &roots)?;
    Ok(())
}

fn root(dir: &Path, id: &str) -> Result<PathBuf, ChatError> {
    ROOTS
        .load(dir)
        .remove(id)
        .filter(|p| p.canonicalize().as_ref().ok() == Some(p) && p.is_dir())
        .ok_or_else(|| ChatError::Invalid("Choose a project vault first.".into()))
}
pub(crate) fn terms(root: &Path, query: &str) -> Vec<String> {
    let read = || {
        if root.canonicalize().ok()? != root {
            return None;
        }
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
    approved: Vec<PathBuf>,
) -> Result<Vec<rules::Finding>, ChatError> {
    tokio::task::spawn_blocking(move || {
        let project = project(&dir, &id)?;
        let vault = Vault::open(&root(&dir, &id)?, &dir).map_err(ChatError::internal)?;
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
    let mut vault = Vault::open(&root(dir, id)?, dir).map_err(ChatError::internal)?;
    vault
        .create_draft_in_folder(&path, &text)
        .map_err(ChatError::internal)?;
    Ok(path)
}
