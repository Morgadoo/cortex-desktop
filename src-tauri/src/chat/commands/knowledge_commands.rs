//! What the assistant knows and how it works: memories, knowledge pages, instructions, projects, skills, plugins, learning, and the artifact registry.

use super::*;
use crate::chat::artifacts::ArtifactStore;
use crate::chat::error::ChatError;
use crate::chat::memory::Memories;
use crate::chat::project_notebook::stored as notebook;

/// What the assistant made for itself and how it is used: the artifact registry.
#[tauri::command]
pub(crate) fn chat_artifacts(app: AppHandle) -> Result<Vec<ScoredArtifact>, String> {
    let now = chrono::Utc::now();
    Ok(crate::chat::traces::artifacts(&config_dir(&app)?, None)
        .into_iter()
        .map(|artifact| ScoredArtifact {
            score: cortex_kernel::lifecycle::score(&artifact, now),
            artifact,
        })
        .collect())
}

/// Takes back the network and file access of a tool the assistant wrote.
#[tauri::command]
pub(crate) fn chat_revoke_tool(app: AppHandle, name: String) -> Result<(), String> {
    crate::chat::script_tools::revoke(&config_dir(&app)?, &name).map_err(String::from)
}

/// What changed from one saved version of an item to the next (or to `current`).
#[tauri::command]
pub(crate) fn chat_version_diff(
    app: AppHandle,
    kind: String,
    id: String,
    version: String,
    current: Option<serde_json::Value>,
) -> Result<String, String> {
    crate::chat::history::diff(&config_dir(&app)?, &kind, &id, &version, current.as_ref())
        .map_err(String::from)
}

/// Brings back an earlier version of a memory list, knowledge pages, instructions, a notebook,
/// an agent, a workflow or a tool; the version it replaces is kept.
#[tauri::command]
pub(crate) fn chat_restore_version(
    app: AppHandle,
    kind: String,
    id: String,
    version: String,
) -> Result<(), String> {
    crate::chat::history::restore(&config_dir(&app)?, &kind, &id, &version).map_err(String::from)
}

/// The user's eval suites and their cases: the user owns them; no tool writes them.
#[tauri::command]
pub(crate) fn chat_eval_suites(
    app: AppHandle,
) -> Result<Vec<crate::chat::evals::SuiteView>, String> {
    Ok(crate::chat::evals::suite_views(&config_dir(&app)?))
}

#[tauri::command]
pub(crate) fn chat_save_eval_case(
    app: AppHandle,
    suite: String,
    case: crate::chat::evals::Case,
) -> Result<Vec<crate::chat::evals::SuiteView>, String> {
    let dir = config_dir(&app)?;
    crate::chat::evals::save_case(&dir, &suite, case)?;
    Ok(crate::chat::evals::suite_views(&dir))
}

#[tauri::command]
pub(crate) fn chat_delete_eval_case(
    app: AppHandle,
    suite: String,
    id: String,
) -> Result<Vec<crate::chat::evals::SuiteView>, String> {
    let dir = config_dir(&app)?;
    crate::chat::evals::delete_case(&dir, &suite, &id)?;
    Ok(crate::chat::evals::suite_views(&dir))
}

/// Marks an artifact critical, so the lifecycle never retires it, however rarely it is used.
#[tauri::command]
pub(crate) fn chat_set_artifact_critical(
    app: AppHandle,
    kind: String,
    id: String,
    critical: bool,
) -> Result<(), String> {
    let dir = config_dir(&app)?;
    if crate::chat::traces::artifact(&dir, &kind, &id).is_none() {
        return Err("There is no such artifact.".into());
    }
    crate::chat::traces::set_critical(&dir, &kind, &id, critical);
    Ok(())
}

#[tauri::command]
pub(crate) fn chat_knowledge_pages(
    app: AppHandle,
) -> Result<Vec<crate::chat::knowledge::Page>, String> {
    Ok(crate::chat::knowledge::load(&config_dir(&app)?))
}

#[tauri::command]
pub(crate) fn chat_save_knowledge_page(
    app: AppHandle,
    id: Option<String>,
    title: String,
    body: String,
) -> Result<Vec<crate::chat::knowledge::Page>, String> {
    let dir = config_dir(&app)?;
    crate::chat::knowledge::write(&dir, id.as_deref(), &title, &body, "user", &[])?;
    Ok(crate::chat::knowledge::load(&dir))
}

#[tauri::command]
pub(crate) fn chat_delete_knowledge_page(
    app: AppHandle,
    id: String,
) -> Result<Vec<crate::chat::knowledge::Page>, String> {
    crate::chat::knowledge::delete(&config_dir(&app)?, &id).map_err(String::from)
}

/// The person chooses who may read the memory or knowledge page `id` (R5.10).
#[tauri::command]
pub(crate) fn chat_classify_entry(
    app: AppHandle,
    id: String,
    classification: cortex_artifacts::Classification,
) -> Result<(), String> {
    let dir = config_dir(&app)?;
    use crate::chat::{kept_here::classify, knowledge::Page};
    match classify::<Memories>(&dir, &id, classification)?
        || classify::<Vec<Page>>(&dir, &id, classification)?
    {
        true => Ok(()),
        false => Err("It is no longer there.".into()),
    }
}

/// Changes the memories and gives them as they are then.
fn change_memories(
    app: &AppHandle,
    edit: impl FnOnce(&mut Memories) -> Result<(), ChatError>,
) -> Result<Memories, String> {
    Ok(crate::chat::kept_here::change(&config_dir(app)?, edit)?.0)
}

/// Shows another answer to the last prompt.
#[tauri::command]
pub(crate) fn chat_select_version(
    app: AppHandle,
    state: State<'_, ChatState>,
    id: String,
    from: usize,
    index: usize,
) -> Result<(), String> {
    if state.is_running(&id) {
        return Err("Wait for the reply to finish.".into());
    }
    let dir = config_dir(&app)?;
    let mut conversation = store::load_conversation(&dir, &id)?;
    store::select_version(&mut conversation, from, index)?;
    store::save_conversation(&dir, &conversation).map_err(String::from)
}

#[tauri::command]
pub(crate) fn chat_list_projects(app: AppHandle) -> Result<Vec<Project>, String> {
    Ok(store::load_projects(&config_dir(&app)?))
}

#[tauri::command]
pub(crate) fn chat_project_assign(
    app: AppHandle,
    state: State<'_, ChatState>,
    resource: project_ownership::Resource,
    from: Option<String>,
    to: Option<String>,
) -> Result<Vec<Project>, String> {
    project_ownership::assign(&config_dir(&app)?, &state, resource, from, to)
}

#[tauri::command]
pub(crate) fn chat_save_project(app: AppHandle, project: Project) -> Result<Vec<Project>, String> {
    if !store::valid_id(&project.id) || project.name.trim().is_empty() {
        return Err("A project needs a name.".into());
    }
    let dir = config_dir(&app)?;
    crate::chat::project_sources::check(&dir, &project.sources)?;
    let lock = app
        .state::<ChatState>()
        .part::<project_ownership::Ownership>();
    let _guard = lock.lock().map_err(|e| e.to_string())?;
    let mut projects = store::load_projects(&dir);
    let prior = projects.iter().find(|p| p.id == project.id);
    if prior.map_or(&[][..], |p| &p.repo_ids) != project.repo_ids
        || prior.map_or(&[][..], |p| &p.agent_ids) != project.agent_ids
    {
        return Err(project_ownership::CHANGED.into());
    }
    match projects.iter_mut().find(|p| p.id == project.id) {
        Some(existing) => *existing = project,
        None => projects.push(project),
    }
    store::save_projects(&dir, &projects)?;
    Ok(projects)
}

/// Deletes a project; its conversations stay, outside any project, and so do the files of its
/// plain-text copy (R4.6), which is turned off.
#[tauri::command]
pub(crate) fn chat_delete_project(app: AppHandle, id: String) -> Result<Vec<Project>, String> {
    let dir = config_dir(&app)?;
    let state = app.state::<ChatState>();
    let lock = state.part::<project_ownership::Ownership>();
    let _guard = lock.lock().map_err(|e| e.to_string())?;
    let mut projects = store::load_projects(&dir);
    if let Some(p) = projects.iter().find(|p| p.id == id) {
        _guard.ensure_idle(&state, &p.agent_ids)?;
        project_ownership::check_idle(&dir, &state, &p.repo_ids, &p.agent_ids)?;
    }
    crate::chat::grounding::notes::attach(&dir, &id, None)?;
    projects.retain(|p| p.id != id);
    store::save_projects(&dir, &projects)?;
    // Its notebook belongs to it and goes with it.
    notebook::delete(&ArtifactStore::local(&dir), &id).map_err(String::from)?;
    crate::chat::decision_log::stored::delete(&ArtifactStore::local(&dir), &id)
        .map_err(String::from)?;
    crate::chat::project_tasks::stored::delete(&ArtifactStore::local(&dir), &id)
        .map_err(String::from)?;
    crate::chat::project_folder::stop(&dir, &id)?;
    for summary in store::list_conversations(&dir) {
        if summary.project_id.as_deref() == Some(id.as_str())
            && store::load_conversation(&dir, &summary.id).is_ok()
        {
            store::update_conversation(&dir, &summary.id, |c| c.project_id.take().is_some())?;
        }
    }
    Ok(projects)
}

#[tauri::command]
pub(crate) fn chat_get_instructions(app: AppHandle) -> Result<Instructions, String> {
    Ok(store::load_instructions(&config_dir(&app)?))
}

#[tauri::command]
pub(crate) fn chat_save_instructions(
    app: AppHandle,
    instructions: Instructions,
) -> Result<(), String> {
    store::save_instructions(&config_dir(&app)?, &instructions).map_err(String::from)
}

/// Every version's answer at a branch point, to compare them.
#[tauri::command]
pub(crate) fn chat_version_texts(
    app: AppHandle,
    id: String,
    from: usize,
) -> Result<Vec<String>, String> {
    store::version_texts(&store::load_conversation(&config_dir(&app)?, &id)?, from)
        .map_err(String::from)
}

/// A sample reply under unsaved instructions, for the instructions dialog's preview.
#[tauri::command]
pub(crate) async fn chat_preview_instructions<R: tauri::Runtime>(
    app: AppHandle<R>,
    instructions: Instructions,
    model: String,
    prompt: String,
) -> Result<String, String> {
    let dir = config_dir(&app)?;
    // A preview is an errand: with Privado on it runs here or not at all (R5.8).
    let reference = crate::chat::connect::errand(&dir, &model).await?;
    let model = engine::connect_model(&dir, &reference).await?;
    let request = rig_core::completion::CompletionRequest::new(
        rig_core::completion::message::Message::user(prompt),
    )
    .preamble(engine::preamble(
        &engine::Context {
            instructions: Some(&instructions),
            ..Default::default()
        },
        &[],
    ))
    .max_tokens(400u64);
    let mut request = crate::chat::connect::as_errand(&reference, request);
    let redactions = crate::chat::privacy::filter(&dir, &reference, &mut request, false);
    crate::chat::connect::record_egress(&dir, "errand", "", None, &reference, &request, Vec::new());
    let response = tokio::time::timeout(std::time::Duration::from_secs(60), model.call(request))
        .await
        .map_err(|_| "The provider did not answer in time.".to_string())?
        .map_err(|e| crate::chat::egress::rig_reason(&e))?;
    Ok(redactions.restore(&response.text()))
}

#[tauri::command]
pub(crate) fn chat_get_memories(app: AppHandle) -> Result<crate::chat::memory::Memories, String> {
    Ok(crate::chat::memory::load(&config_dir(&app)?))
}

#[tauri::command]
pub(crate) fn chat_add_memory(
    app: AppHandle,
    text: String,
    project_id: Option<String>,
) -> Result<crate::chat::memory::Memories, String> {
    change_memories(&app, |memories| {
        crate::chat::memory::add_in_project(memories, &text, project_id.as_deref()).map(drop)
    })
}

#[tauri::command]
pub(crate) fn chat_set_memory(
    app: AppHandle,
    id: String,
    text: String,
) -> Result<crate::chat::memory::Memories, String> {
    change_memories(&app, |memories| {
        crate::chat::memory::replace(memories, &id, &text, "user", None, false).map(drop)
    })
}

/// Files a memory: its category, importance (1–3) and whether the user confirmed it.
#[tauri::command]
pub(crate) fn chat_file_memory(
    app: AppHandle,
    id: String,
    category: String,
    importance: u8,
    confirmed: bool,
) -> Result<crate::chat::memory::Memories, String> {
    change_memories(&app, |memories| {
        file_memory(memories, &id, &category, importance, confirmed)
    })
}

fn file_memory(
    memories: &mut Memories,
    id: &str,
    category: &str,
    importance: u8,
    confirmed: bool,
) -> Result<(), ChatError> {
    let memory = memories
        .items
        .iter_mut()
        .find(|m| m.id == id)
        .ok_or_else(|| ChatError::Invalid("No such memory.".into()))?;
    let category = category.trim().to_lowercase();
    memory.category = if crate::chat::memory::CATEGORIES.contains(&category.as_str()) {
        category
    } else {
        String::new()
    };
    memory.importance = importance.clamp(1, 3);
    if confirmed {
        memory.confidence = "stated".into();
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn chat_delete_memory(
    app: AppHandle,
    id: Option<String>,
) -> Result<crate::chat::memory::Memories, String> {
    change_memories(&app, |memories| {
        match id {
            Some(id) => drop(crate::chat::memory::remove(memories, &id)),
            None => memories.items.clear(),
        }
        Ok(())
    })
}

/// Whether the assistant may save and change memories and knowledge pages (Onyx's "update").
#[tauri::command]
pub(crate) fn chat_set_memory_update(
    app: AppHandle,
    update: bool,
) -> Result<crate::chat::memory::Memories, String> {
    change_memories(&app, |memories| {
        memories.update = update;
        Ok(())
    })
}

#[tauri::command]
pub(crate) fn chat_set_memory_enabled(
    app: AppHandle,
    enabled: bool,
) -> Result<crate::chat::memory::Memories, String> {
    change_memories(&app, |memories| {
        memories.enabled = enabled;
        Ok(())
    })
}

#[tauri::command]
pub(crate) fn chat_list_skills(app: AppHandle) -> Result<Vec<crate::chat::skills::Skill>, String> {
    Ok(crate::chat::skills::list(&config_dir(&app)?))
}

#[tauri::command]
pub(crate) fn chat_save_skill(
    app: AppHandle,
    name: String,
    description: String,
    body: String,
) -> Result<Vec<crate::chat::skills::Skill>, String> {
    let dir = config_dir(&app)?;
    crate::chat::skills::save(&dir, name.trim(), &description, &body)?;
    Ok(crate::chat::skills::list(&dir))
}

/// Where skill `name` came from, for its editor (R8.25); `None` when it has no artifact yet.
#[tauri::command]
pub(crate) fn chat_skill_origin(
    app: AppHandle,
    name: String,
) -> Result<Option<crate::chat::skill_manifest::SkillOrigin>, String> {
    Ok(crate::chat::skill_manifest::origin(
        &config_dir(&app)?,
        &name,
    ))
}

#[tauri::command]
pub(crate) fn chat_delete_skill(
    app: AppHandle,
    name: String,
) -> Result<Vec<crate::chat::skills::Skill>, String> {
    let dir = config_dir(&app)?;
    crate::chat::skills::delete(&dir, &name)?;
    Ok(crate::chat::skills::list(&dir))
}

#[tauri::command]
pub(crate) fn chat_set_skill_enabled(
    app: AppHandle,
    name: String,
    enabled: bool,
) -> Result<Vec<crate::chat::skills::Skill>, String> {
    let dir = config_dir(&app)?;
    crate::chat::skills::set_enabled(&dir, &name, enabled)?;
    Ok(crate::chat::skills::list(&dir))
}

/// Imports a `SKILL.md` the user picks, or says that its name is taken; `None` when cancelled.
#[tauri::command]
pub(crate) async fn chat_import_skill(
    app: AppHandle,
) -> Result<Option<crate::chat::skills::SkillImport>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(path) = crate::support::dialogs::pick_file(
        app.dialog()
            .file()
            .set_title("Import a skill (SKILL.md)")
            .add_filter("Skill", &["md"]),
    )
    .await?
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let found = crate::chat::skills::from_path(&path)?;
    Ok(Some(waiting_skill(&app).add(&config_dir(&app)?, found)?))
}

/// The imported skills that wait for the person's answer.
fn waiting_skill(app: &AppHandle) -> std::sync::Arc<crate::chat::skills::Waiting> {
    app.state::<ChatState>().part()
}

/// The person's answer to question `id` about an imported skill whose name is taken; returns the
/// name when the skill took it. Their own skill then stays under another one, turned off.
#[tauri::command]
pub(crate) fn chat_replace_skill(
    app: AppHandle,
    id: String,
    yes: bool,
) -> Result<Option<String>, String> {
    waiting_skill(&app)
        .answer(&config_dir(&app)?, &id, yes)
        .map_err(String::from)
}

/// Adds files the user picks to a skill's folder (under `folder`, when given); returns the skills.
#[tauri::command]
pub(crate) async fn chat_skill_add_files(
    app: AppHandle,
    name: String,
    folder: Option<String>,
) -> Result<Vec<crate::chat::skills::Skill>, String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("Add files to the skill")
        .pick_files(move |paths| {
            let _ = tx.send(paths);
        });
    let dir = config_dir(&app)?;
    let folder = folder
        .map(|f| f.trim().trim_matches('/').to_string())
        .filter(|f| !f.is_empty());
    for path in rx.await.map_err(|e| e.to_string())?.unwrap_or_default() {
        let path = path.into_path().map_err(|e| e.to_string())?;
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let rel = folder
            .as_ref()
            .map_or_else(|| file_name.clone(), |f| format!("{f}/{file_name}"));
        let bytes = std::fs::read(&path).map_err(|e| format!("could not read {file_name}: {e}"))?;
        crate::chat::skills::add_file(&dir, &name, &rel, &bytes)?;
    }
    Ok(crate::chat::skills::list(&dir))
}

/// A skill's supporting file, as text.
#[tauri::command]
pub(crate) fn chat_skill_read_file(
    app: AppHandle,
    name: String,
    path: String,
) -> Result<String, String> {
    crate::chat::skills::read_file(&config_dir(&app)?, &name, &path).map_err(String::from)
}

/// Writes a text file into a skill's folder (a new file, or an edit).
#[tauri::command]
pub(crate) fn chat_skill_write_file(
    app: AppHandle,
    name: String,
    path: String,
    text: String,
) -> Result<Vec<crate::chat::skills::Skill>, String> {
    let dir = config_dir(&app)?;
    crate::chat::skills::add_file(&dir, &name, path.trim(), text.as_bytes())?;
    Ok(crate::chat::skills::list(&dir))
}

#[tauri::command]
pub(crate) fn chat_skill_remove_file(
    app: AppHandle,
    name: String,
    path: String,
) -> Result<Vec<crate::chat::skills::Skill>, String> {
    let dir = config_dir(&app)?;
    crate::chat::skills::remove_file(&dir, &name, &path)?;
    Ok(crate::chat::skills::list(&dir))
}

/// Imports a skill from a link (a GitHub folder or a SKILL.md), or says that its name is taken.
#[tauri::command]
pub(crate) async fn chat_import_skill_url(
    app: AppHandle,
    url: String,
) -> Result<crate::chat::skills::SkillImport, String> {
    let dir = config_dir(&app)?;
    let found = crate::chat::skills::from_link(&dir, &url).await?;
    waiting_skill(&app).add(&dir, found).map_err(String::from)
}

/// The learning switches (weekly knowledge review, skills from work); `change` sets them.
#[tauri::command]
pub(crate) fn chat_learning(
    app: AppHandle,
    change: Option<crate::chat::learning::Learning>,
) -> Result<crate::chat::learning::Learning, String> {
    crate::chat::learning::settings(&config_dir(&app)?, change).map_err(String::from)
}

/// Versions the History dialog lists: the store keeps them all (decision C3), the dialog shows
/// the newest.
const VERSIONS_SHOWN: usize = 100;

/// Earlier versions of an item kept in versions (an agent, the memory list…), newest first.
#[tauri::command]
pub(crate) fn chat_versions(
    app: AppHandle,
    kind: String,
    id: String,
) -> Result<Vec<crate::chat::versions::Version>, String> {
    let mut all = crate::chat::versions::list(&config_dir(&app)?, &kind, &id)?;
    all.truncate(VERSIONS_SHOWN);
    Ok(all)
}

#[tauri::command]
pub(crate) fn chat_skill_history(
    app: AppHandle,
    name: String,
) -> Result<Vec<crate::chat::skills::Version>, String> {
    crate::chat::skills::history(&config_dir(&app)?, &name).map_err(String::from)
}

#[tauri::command]
pub(crate) fn chat_restore_skill(
    app: AppHandle,
    name: String,
    version: String,
) -> Result<Vec<crate::chat::skills::Skill>, String> {
    let dir = config_dir(&app)?;
    crate::chat::skills::restore(&dir, &name, &version)?;
    Ok(crate::chat::skills::list(&dir))
}

/// Vibe's "Sensitive data" switch for knowledge.
#[tauri::command]
pub(crate) fn chat_set_keep_sensitive_out(
    app: AppHandle,
    on: bool,
) -> Result<crate::chat::memory::Memories, String> {
    change_memories(&app, |memories| {
        memories.keep_sensitive_out = on;
        Ok(())
    })
}

/// Turns the finished recording into a skill draft for review; the screenshots are dropped then.
#[tauri::command]
pub(crate) async fn chat_record_draft(
    app: AppHandle,
    recorder: tauri::State<'_, crate::chat::recorder::Recorder>,
    model: String,
    note: String,
) -> Result<crate::chat::recorder::Draft, String> {
    let frames = recorder.frames();
    let draft = crate::chat::recorder::draft(&config_dir(&app)?, &model, &frames, &note).await?;
    recorder.discard();
    Ok(draft)
}
