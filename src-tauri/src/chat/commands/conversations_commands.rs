//! Conversations: listing, sending, steering, editing, rating, an answer widget's state, branching, deleting exchanges, the trash, and completing the message being typed.

use super::*;

#[tauri::command]
pub(crate) async fn chat_suggest_card(
    state: State<'_, ChatState>,
    text: String,
) -> Result<Option<(crate::chat::decisor::cards::Card, f64, bool)>, String> {
    Ok(state
        .part::<crate::chat::decisor::cards::Cards>()
        .preview(&text)
        .await)
}

#[tauri::command]
pub fn chat_groups(
    app: AppHandle,
    edit: Option<store::chat_groups::GroupEdit>,
) -> Result<store::chat_groups::ChatGroups, String> {
    store::chat_groups::catalogue(&config_dir(&app)?, edit).map_err(String::from)
}

/// Lets one chat read a folder the user just chose in the folder picker; returns the chat's
/// folders.
#[tauri::command]
pub fn chat_add_chat_folder(
    app: AppHandle,
    state: State<'_, ChatState>,
    conversation_id: String,
    dir: String,
) -> Result<Vec<String>, String> {
    crate::chat::code::add_to_chat(
        &config_dir(&app)?,
        &state.part::<crate::chat::code::PickedFolders>(),
        &conversation_id,
        &dir,
    )
    .map_err(String::from)
}

/// Takes a folder added to a chat off it again. A reply being written reads it no more from its
/// next call on: each call reads what the chat may use.
#[tauri::command]
pub fn chat_remove_chat_folder(
    app: AppHandle,
    state: State<'_, ChatState>,
    conversation_id: String,
    dir: String,
) -> Result<Vec<String>, String> {
    let config = config_dir(&app)?;
    // Added again later, it is read only again.
    let place = crate::tools::allowed_folder::AllowedFolder::stored(dir.as_ref()).path;
    let grants = crate::chat::grants::list(&config).into_iter();
    for grant in grants.filter(|g| g.conversation == conversation_id && g.is_for(&place)) {
        state
            .part::<crate::chat::terminal::Terminals>()
            .revoke_grant(&config, &grant.id)
            .map_err(String::from)?;
    }
    crate::chat::code::remove_from_chat(&config, &conversation_id, &dir).map_err(String::from)
}

#[tauri::command]
pub fn chat_assign_project(
    app: AppHandle,
    state: State<'_, ChatState>,
    change: store::assignment::ChatAssignment,
) -> Result<(), String> {
    if state.is_running(&change.id) {
        return Err("running".into());
    }
    store::assignment::assign(&config_dir(&app)?, change).map_err(String::from)
}

#[tauri::command]
pub fn chat_list_conversations(app: AppHandle) -> Result<Vec<ConversationSummary>, String> {
    Ok(store::list_conversations(&config_dir(&app)?))
}

#[tauri::command]
pub async fn chat_get_conversation(
    app: AppHandle,
    id: String,
    before: Option<usize>,
) -> Result<OpenConversation, String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || {
        let (conversation, history_revision) = if before.is_some() {
            let (c, revision) = store::history_snapshot(&dir, &id)?;
            (c, Some(revision))
        } else {
            (store::load_conversation(&dir, &id)?, None)
        };
        let running = app.state::<ChatState>().is_running(&id);
        let mut view = store::view(&conversation);
        let older = before.and_then(|end| store::page(&mut view, end));
        Ok(OpenConversation {
            older,
            history_revision,
            stop_key: engine::stop_key(&conversation),
            resume_limits: engine::resume_limits(&dir, &conversation),
            view,
            running,
            interrupted: (!running)
                .then(|| crate::chat::partials::get(&dir, &id))
                .flatten(),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// `chat_send` refuses with this until `chat_retry_storage` has tried the keychain again.
const STORAGE_LOCKED: &str = "storage-locked";

/// Tries a locked keychain again before an explicit send. Fails only if nothing can be saved:
/// ordinary chats go on when only artifacts are locked.
#[tauri::command]
pub async fn chat_retry_storage(app: AppHandle) -> Result<(), String> {
    let dir = config_dir(&app)?;
    crate::chat::at_rest::ready_to_write(&dir)
        .await
        .map_err(|reason| crate::chat::ui_language::keychain_help(&dir, reason))
}

/// Not async, so the page's next command already sees the turn. The keychain can wait for a
/// person: that part is `chat_retry_storage`, and `storage_checked` says it has run.
#[tauri::command]
pub fn chat_send(
    app: AppHandle,
    state: State<'_, ChatState>,
    mut request: TurnRequest,
    edited: Option<Shown>,
    storage_checked: Option<bool>,
) -> Result<(), String> {
    if !store::valid_id(&request.conversation_id) {
        return Err("invalid conversation id".into());
    }
    if providers::split_reference(&request.model).is_none() {
        return Err("Choose a model first.".into());
    }
    // The page names a new chat's folders; the backend decides whether it gets them.
    let dir = config_dir(&app)?;
    if storage_checked != Some(true) && crate::chat::at_rest::lock_reason(&dir).is_some() {
        return Err(STORAGE_LOCKED.into());
    }
    if let Some(shown) = edited {
        request.edit_index = Some(shown.index);
        let chat = store::load_conversation(&dir, &request.conversation_id)?;
        store::check_shown(&chat, &[&shown])?;
    }
    request.folders = admitted_folders(&app, &state, &dir, &request)?;
    let lock = state.part::<project_ownership::Ownership>();
    let mut guard = lock.lock().map_err(|e| e.to_string())?;
    let agent = project_ownership::validate_turn(&dir, &mut request)?;
    let cancel = engine::begin_send(&state, &dir, &request)?;
    guard.0.retain(|chat, _| state.is_running(chat));
    if let Some(id) = agent {
        guard.0.insert(request.conversation_id.clone(), id);
    }
    // A code task's turn waits for a slot when the limit is reached.
    crate::chat::task_slots::send(&app, request, cancel);
    Ok(())
}

/// The folders a new chat gets of those the page names for it.
fn admitted_folders(
    app: &AppHandle,
    state: &ChatState,
    dir: &std::path::Path,
    request: &TurnRequest,
) -> Result<Vec<String>, crate::chat::error::ChatError> {
    crate::chat::code::check_new_chat(
        dir,
        &request.conversation_id,
        &crate::settings::code_folders(app),
        &state.part::<crate::chat::code::PickedFolders>(),
        request.workdir.as_deref(),
        &request.folders,
    )
}

/// The person is writing a message that would be sent as `request`: a model on this computer
/// reads what it will start with (R5.20). What [`chat_send`] would refuse is not read, and
/// nothing is said about it: the message itself will be.
#[tauri::command]
pub(crate) async fn chat_read_ahead(
    app: AppHandle,
    state: State<'_, ChatState>,
    mut request: TurnRequest,
) -> Result<(), String> {
    let dir = config_dir(&app)?;
    if !store::valid_id(&request.conversation_id)
        || crate::chat::at_rest::lock_reason(&dir).is_some()
    {
        return Ok(());
    }
    let Ok(folders) = admitted_folders(&app, &state, &dir, &request) else {
        return Ok(());
    };
    request.folders = folders;
    if project_ownership::validate_turn(&dir, &mut request).is_ok() {
        let host = std::sync::Arc::new(crate::chat::host::TauriHost::new(app));
        engine::read_ahead(host, request).await;
    }
    Ok(())
}

/// Stops a running turn, or takes a code task's queued turn out of the queue.
#[tauri::command]
pub fn chat_cancel(app: AppHandle, state: State<'_, ChatState>, conversation_id: String) -> bool {
    crate::chat::task_slots::cancel(&app, &conversation_id) || state.cancel(&conversation_id)
}

#[tauri::command]
pub fn chat_answer(state: State<'_, ChatState>, call_id: String, answer: String) -> bool {
    state.answer(&call_id, answer)
}

#[tauri::command]
pub fn chat_set_conversation(
    app: AppHandle,
    state: State<'_, ChatState>,
    update: UpdateConversation,
) -> Result<(), String> {
    // As `chat_assign_project`: a reply works for the project it began in.
    if update.project_id.is_some() && state.is_running(&update.id) {
        return Err("Wait for the reply to finish.".into());
    }
    let dir = config_dir(&app)?;
    let stays = engine::text_stays(&state, &dir, Some(&update.id), "");
    let retract_from = store::edit_conversation(&dir, &update.id, |conversation| {
        if let Some(title) = update.title {
            conversation.greeting_title = false;
            conversation.stand_in_title = false;
            conversation.title = crate::support::text::clip(title.trim(), 120);
        }
        if let Some(pinned) = update.pinned {
            conversation.pinned = pinned;
        }
        if let Some(unread) = update.unread {
            conversation.unread = unread;
        }
        if let Some(model) = update.model.filter(|m| !m.trim().is_empty()) {
            conversation.model = Some(model);
            conversation.chosen_model = None;
        }
        if let Some(tags) = update.tags {
            conversation.tags = store::clean_tags(&tags);
        }
        if let Some(archived) = update.archived {
            conversation.archived = archived;
            if archived {
                conversation.pinned = false;
            }
        }
        if let Some(project_id) = update.project_id {
            conversation.project_id = project_id;
        }
        // Turning sharing off retracts what the chat gave its project's notebook (R4.4).
        let mut retract_from = None;
        if let Some(share) = update.share_with_project {
            if conversation.share_with_project && !share {
                retract_from = conversation.project_id.clone();
            }
            conversation.share_with_project = share;
        }
        if let Some((shown, rating)) = update.rating {
            store::check_shown(conversation, &[&shown])?;
            conversation.ratings.retain(|(i, _)| *i != shown.index);
            if rating != 0 {
                conversation.ratings.push((shown.index, rating.signum()));
            }
            // A rated-down answer waits in the regressions suite for the user's expectations.
            if rating < 0 {
                if let Err(e) = crate::chat::evals::regression_from_rating(
                    &dir,
                    conversation,
                    shown.index,
                    &stays,
                ) {
                    log::warn!("could not keep a regression case: {e}");
                }
            }
            crate::chat::traces::feedback(
                &dir,
                &conversation.id,
                shown.index,
                rating.signum() as i64,
                conversation.model.as_deref(),
                conversation.agent_id.as_deref(),
            );
        }
        Ok::<_, String>(retract_from)
    })?;
    if let Some(project) = retract_from {
        engine::notebook::retract_soon(
            std::sync::Arc::new(crate::chat::host::TauriHost::new(app)),
            project,
        );
    }
    Ok(())
}

/// Something the user did with an answer (`copied`), recorded as a signal in the trace.
#[tauri::command]
pub fn chat_signal(
    app: AppHandle,
    id: String,
    index: Option<usize>,
    kind: String,
) -> Result<(), String> {
    crate::chat::traces::signal(&config_dir(&app)?, &id, index, &kind);
    Ok(())
}

#[tauri::command]
pub fn chat_delete_conversation(
    app: AppHandle,
    state: State<'_, ChatState>,
    id: String,
) -> Result<(), String> {
    state.cancel(&id);
    let dir = config_dir(&app)?;
    store::delete_conversation(&dir, &id).map_err(String::from)?;
    crate::chat::traces::clear_reasons(&dir, Some(&id));
    // It waits for a reply that is still being stopped.
    std::thread::spawn(move || crate::chat::folder_points::remove_chat(&dir, &id));
    Ok(())
}

/// Adds guidance to a running turn; it joins the conversation at the turn's next step.
#[tauri::command]
pub fn chat_steer(
    state: State<'_, ChatState>,
    conversation_id: String,
    text: String,
) -> Result<bool, String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Ok(false);
    }
    Ok(state.steer(&conversation_id, text))
}

/// Makes the call a turn waits to make again now, when its model's service went away; false when
/// the turn waits for nothing.
#[tauri::command]
pub fn chat_try_now(state: State<'_, ChatState>, conversation_id: String) -> bool {
    state.part::<engine::Waits>().try_now(&conversation_id)
}

/// Keeps a temporary conversation, such as the answer chosen in a model comparison.
#[tauri::command]
pub fn chat_keep_conversation(app: AppHandle, id: String) -> Result<(), String> {
    let dir = config_dir(&app)?;
    store::edit_conversation(&dir, &id, |conversation| {
        conversation.temporary = false;
        Ok(())
    })
}

fn follow_up_request_prompt(
    conversation: &store::Conversation,
    interface: Option<&str>,
) -> Option<String> {
    if conversation.limit_stop.is_some() {
        return None;
    }
    let turns = store::turns(conversation);
    let text_of = |t: &store::Turn| {
        t.parts
            .iter()
            .filter_map(|p| {
                if let store::Part::Text { text } = p {
                    Some(text.as_str())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let answer = turns
        .iter()
        .rev()
        .find(|t| t.role == "assistant")
        .map(text_of)
        .filter(|t| !t.trim().is_empty())?;
    let question = turns
        .iter()
        .rev()
        .find(|t| t.role == "user")
        .map(text_of)
        .unwrap_or_default();
    Some(follow_up_prompt(&question, &answer, interface))
}

/// Three short messages the user might send next, from the latest exchange (Open WebUI's
/// follow-up prompts). Empty when the provider gives nothing usable.
#[tauri::command]
pub async fn chat_follow_ups<R: tauri::Runtime>(
    app: AppHandle<R>,
    state: State<'_, ChatState>,
    id: String,
    model: String,
) -> Result<Vec<String>, String> {
    let dir = config_dir(&app)?;
    let conversation = store::load_conversation(&dir, &id)?;
    let interface =
        crate::chat::engine::title_language(&crate::chat::ui_language::shown_code(&dir));
    let Some(prompt) = follow_up_request_prompt(&conversation, interface) else {
        return Ok(Vec::new());
    };
    let request = rig_core::completion::CompletionRequest::new(
        rig_core::completion::message::Message::user(prompt),
    )
    .max_tokens(1_000u64);
    // A chat that holds or refers to confidential content asks no model elsewhere (R5.10).
    let stays = engine::text_stays(&state, &dir, Some(&id), "");
    let title = &conversation.title;
    let Ok((model, gate)) = crate::chat::artifact_gate::for_chat(&dir, &model, title, stays).await
    else {
        return Ok(Vec::new());
    };
    // Privado with no model here: no suggestions, quietly (R5.8).
    let asked = crate::chat::connect::ask_text_gated(&dir, &model, request, 30, Some(&gate));
    match crate::chat::audit::from("follow_ups", &id, None, asked).await {
        Ok(text) => Ok(parse_follow_ups(&text)),
        Err(e) if crate::chat::connect::skipped(&e) => Ok(Vec::new()),
        Err(e) => Err(e.into()),
    }
}

/// Rewrites a message (yours or an answer) in place, without asking for a new reply.
#[tauri::command]
pub fn chat_rewrite_message(
    app: AppHandle,
    state: State<'_, ChatState>,
    id: String,
    shown: Shown,
    text: String,
) -> Result<(), String> {
    if state.is_running(&id) {
        return Err("Wait for the reply to finish.".into());
    }
    let dir = config_dir(&app)?;
    let mut conversation = store::load_conversation(&dir, &id)?;
    store::check_shown(&conversation, &[&shown])?;
    store::rewrite_message(&mut conversation, shown.index, &text)?;
    store::save_conversation(&dir, &conversation).map_err(String::from)
}

/// A conversation as plain text, to add to another one as context.
#[tauri::command]
pub fn chat_conversation_text(app: AppHandle, id: String) -> Result<String, String> {
    let dir = config_dir(&app)?;
    let conversation = store::load_conversation(&dir, &id)?;
    // Its text would leave by whatever model the other chat uses; it goes by reference (R5.10).
    if crate::chat::references::chat_stays(&dir, &conversation) {
        return Err(crate::chat::artifact_gate::CHAT_STAYS.into());
    }
    Ok(crate::chat::store::chat_transcript(&conversation, 60_000))
}

/// Bookmarks a message or removes its bookmark.
#[tauri::command]
pub fn chat_bookmark(app: AppHandle, id: String, shown: Shown, on: bool) -> Result<(), String> {
    let dir = config_dir(&app)?;
    store::edit_conversation(&dir, &id, |conversation| {
        store::check_shown(conversation, &[&shown])?;
        Ok(store::set_bookmark(conversation, shown.index, on)?)
    })
}

/// What the person did to an answer's timer (paused it, added a minute), so it comes back as
/// they left it.
#[tauri::command]
pub async fn chat_widget_state(
    app: AppHandle,
    id: String,
    call_id: String,
    state: serde_json::Value,
) -> Result<(), String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || crate::chat::widgets::set_state(&dir, &id, &call_id, state))
        .await
        .map_err(|e| e.to_string())?
        .map_err(String::from)
}

/// Why a reply was rated down, kept with the conversation.
#[tauri::command]
pub fn chat_rate_reason(
    app: AppHandle,
    id: String,
    shown: Shown,
    reason: String,
) -> Result<(), String> {
    let dir = config_dir(&app)?;
    let reason: String = crate::support::text::clip(reason.trim(), 500);
    store::edit_conversation(&dir, &id, |conversation| {
        store::check_shown(conversation, &[&shown])?;
        conversation
            .rating_reasons
            .retain(|(i, _)| *i != shown.index);
        // The reason also joins the rating in the trace, where the learning loop reads signals.
        crate::chat::traces::feedback_reason(&dir, &id, shown.index, &reason);
        if !reason.is_empty() {
            conversation.rating_reasons.push((shown.index, reason));
        }
        Ok::<_, String>(())
    })
}

/// "Should have used …" by a reply Automático routed: `profile` is `fast`, `balanced` or
/// `smart`. Teaches the Decisor; returns `corrected` or `confirmed`, or nothing when the
/// decision was not logged (a temporary chat).
#[tauri::command]
pub(crate) fn chat_correct_route(
    app: AppHandle,
    id: String,
    shown: Shown,
    profile: String,
) -> Result<Option<String>, String> {
    let dir = config_dir(&app)?;
    let kind = store::edit_conversation(&dir, &id, |conversation| {
        store::check_shown(conversation, &[&shown])?;
        crate::chat::decisor::routing::correct(&dir, conversation, shown.index, &profile)
    })?;
    Ok(kind.map(|k| {
        match k {
            crate::chat::decisor::log::LabelKind::Confirmed => "confirmed",
            crate::chat::decisor::log::LabelKind::Corrected => "corrected",
        }
        .into()
    }))
}

#[tauri::command]
pub fn chat_restore_conversation(app: AppHandle, id: String) -> Result<(), String> {
    crate::chat::backup::restore(&config_dir(&app)?, &id).map_err(String::from)
}

/// Replaces a damaged conversation with its newest backup; returns that backup's date.
#[tauri::command]
pub fn chat_recover_conversation(app: AppHandle, id: String) -> Result<String, String> {
    crate::chat::backup::recover(&config_dir(&app)?, &id).map_err(String::from)
}

/// What fills the model's context window in a conversation.
#[tauri::command]
pub fn chat_context_breakdown(
    app: AppHandle,
    state: State<'_, ChatState>,
    id: String,
) -> Result<crate::chat::context::Breakdown, String> {
    let dir = config_dir(&app)?;
    let c = store::load_conversation(&dir, &id)?;
    let reference = c
        .model
        .clone()
        .or_else(|| providers::load(&dir).default_model)
        .unwrap_or_default();
    Ok(crate::chat::context::breakdown(
        &c.messages,
        c.summary.as_ref(),
        c.cleared_upto,
        c.usage.context_tokens,
        state
            .part::<crate::chat::turn::state_cache::TurnStateCache>()
            .at(&dir)
            .context_window(&reference),
        &c.prompt_parts,
    ))
}

/// Branches a conversation into a new one that continues from the same point.
#[tauri::command]
pub fn chat_fork_conversation(
    app: AppHandle,
    registry: State<'_, crate::tools::registry::ToolRegistry>,
    id: String,
    upto: Option<Shown>,
    without_files: Option<bool>,
    agent_id: Option<String>,
) -> Result<String, String> {
    let dir = config_dir(&app)?;
    let mut c = store::load_conversation(&dir, &id)?;
    store::check_shown(&c, upto.as_ref().as_slice())?;
    let end = upto.map(|shown| shown.index);
    store::branch_copy(&mut c, end, without_files.unwrap_or(false))?;
    // Handed to an agent (LobeHub's forward to another assistant): it carries on from here.
    let handed = agent_id.as_deref().is_some_and(|a| !a.is_empty());
    if let Some(agent) = agent_id.filter(|a| !a.is_empty()) {
        let found = crate::chat::agents::find(&dir, &agent).ok_or("There is no such agent.")?;
        c.agent_id = Some(found.id);
        c.project_id = None;
        c.title = format!(
            "{} ({})",
            if c.title.is_empty() {
                engine::fallback_title(&c)
            } else {
                c.title.clone()
            },
            found.name
        );
    }
    let title = if c.title.is_empty() {
        engine::fallback_title(&c)
    } else {
        c.title.clone()
    };
    c.id = uuid::Uuid::new_v4().to_string();
    c.title = if handed {
        title
    } else {
        format!("{title} (branch)")
    };
    c.pinned = false;
    c.unread = false;
    c.temporary = false;
    c.archived = false;
    c.task_id = None;
    // The branch has spent nothing yet; the original keeps what it cost (budgets count it once).
    c.usage = Default::default();
    c.created_at = chrono::Utc::now();
    c.updated_at = c.created_at;
    store::save_conversation(&dir, &c)?;
    // It holds what that chat read, so its next steps ask as that one's would.
    registry.continue_exposure(&id, &c.id);
    Ok(c.id)
}

/// What a running turn has streamed so far, for a window that opens during it.
#[tauri::command]
pub fn chat_live_events(
    state: State<'_, ChatState>,
    conversation_id: String,
) -> Vec<serde_json::Value> {
    state.replay(&conversation_id)
}

/// The runs started outside this window (R6.25): the live-run registry's runs of other
/// processes, live or ended in the last day.
#[tauri::command]
pub fn chat_live_runs(app: AppHandle) -> Result<Vec<crate::chat::live_runs::LiveRun>, String> {
    Ok(crate::chat::live_runs::watch::outside_runs(&config_dir(
        &app,
    )?))
}

/// Send a command only to the live terminal turn named by the window.
#[tauri::command]
pub fn chat_live_run_control(
    app: AppHandle,
    state: tauri::State<'_, crate::chat::ChatState>,
    id: String,
    command: crate::chat::live_runs::control::Command,
) -> Result<(), String> {
    state
        .part::<crate::chat::live_runs::control::Writer>()
        .send(&config_dir(&app)?, &id, command)
        .map_err(String::from)
}

/// What an outside run streamed so far, as `run:<id>` events, for a window that opens it
/// during or after the run.
#[tauri::command]
pub fn chat_live_run_events(app: AppHandle, id: String) -> Result<Vec<serde_json::Value>, String> {
    Ok(crate::chat::live_runs::watch::events_so_far(
        &config_dir(&app)?,
        &id,
    ))
}

/// Saves a conversation's own model settings.
#[tauri::command]
pub fn chat_set_params(
    app: AppHandle,
    id: String,
    params: store::ChatParams,
) -> Result<store::ChatParams, String> {
    let dir = config_dir(&app)?;
    store::edit_conversation(&dir, &id, |conversation| {
        conversation.params = params.clamped();
        Ok(conversation.params.clone())
    })
}

/// Deletes from a chat, and the reasons of its ratings from the statistics.
fn delete_shown<T>(
    dir: &std::path::Path,
    id: &str,
    shown: &[&Shown],
    delete: impl FnOnce(&mut store::Conversation) -> Result<T, crate::support::error::StoreError>,
) -> Result<T, String> {
    let edit = |chat: &mut _| store::check_shown(chat, shown).and_then(|()| delete(chat));
    let done = store::edit_conversation(dir, id, edit)?;
    crate::chat::traces::clear_reasons(dir, Some(id));
    Ok(done)
}

/// Removes a message the user sent and the reply to it.
#[tauri::command]
pub fn chat_delete_exchange(
    app: AppHandle,
    state: State<'_, ChatState>,
    id: String,
    shown: Shown,
) -> Result<(), String> {
    if state.is_running(&id) {
        return Err("Wait for the reply to finish.".into());
    }
    let delete = |chat: &mut _| store::delete_exchange(chat, shown.index);
    delete_shown(&config_dir(&app)?, &id, &[&shown], delete)
}

/// Deletes the exchanges (prompt and answer) holding the given messages; returns how many went.
#[tauri::command]
pub fn chat_delete_exchanges(
    app: AppHandle,
    state: State<'_, ChatState>,
    id: String,
    shown: Vec<Shown>,
) -> Result<usize, String> {
    if state.is_running(&id) {
        return Err("Wait for the reply to finish.".into());
    }
    let indices: Vec<usize> = shown.iter().map(|s| s.index).collect();
    let delete = |chat: &mut _| store::delete_exchanges(chat, &indices);
    let shown: Vec<&Shown> = shown.iter().collect();
    delete_shown(&config_dir(&app)?, &id, &shown, delete)
}

/// Deletes one conversation from the trash for good, or empties it.
#[tauri::command]
pub fn chat_delete_forever(app: AppHandle, id: Option<String>) -> Result<(), String> {
    crate::chat::backup::delete_forever(&config_dir(&app)?, id.as_deref()).map_err(String::from)
}

/// A continuation for the message being typed (Open WebUI's autocomplete): a few words, or
/// nothing when the message reads as finished. What is typed in a confidential chat (`id`) goes to
/// no model elsewhere.
#[tauri::command]
pub async fn chat_complete_prompt<R: tauri::Runtime>(
    app: AppHandle<R>,
    state: State<'_, ChatState>,
    model: String,
    text: String,
    id: Option<String>,
) -> Result<String, String> {
    let text: String = text
        .chars()
        .rev()
        .take(2_000)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if text.trim().chars().count() < 8 {
        return Ok(String::new());
    }
    let prompt = format!(
        "The user is typing a message to an AI assistant. Suggest how their sentence most likely \
         continues: at most 12 words, in their language and voice, continuing exactly where the text \
         stops (start with a space when the next word is new). Reply with the continuation only, no \
         quotes. If the message already reads as complete, reply with nothing.\n\n<typed>{text}</typed>"
    );
    let request = rig_core::completion::CompletionRequest::new(
        rig_core::completion::message::Message::user(prompt),
    )
    .max_tokens(600u64);
    let dir = config_dir(&app)?;
    let stays = engine::text_stays(&state, &dir, id.as_deref(), &text);
    let Ok((model, gate)) = crate::chat::artifact_gate::for_chat(&dir, &model, "", stays).await
    else {
        return Ok(String::new());
    };
    let asked = crate::chat::connect::ask_text_gated(&dir, &model, request, 10, Some(&gate));
    let out = match crate::chat::audit::from("typing", "", None, asked).await {
        Ok(out) => out,
        Err(e) if e.to_string().contains("no text") || crate::chat::connect::skipped(&e) => {
            return Ok(String::new())
        }
        Err(e) => return Err(e.into()),
    };
    let out = out
        .trim_end()
        .trim_start_matches(['"', '\''])
        .trim_end_matches(['"', '\''])
        .to_string();
    // A continuation, not a new message: keep it short and on one line.
    let out: String = out
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .take(14)
        .collect::<Vec<_>>()
        .join(" ");
    if out.is_empty() {
        return Ok(String::new());
    }
    let joined = if text.ends_with(' ') || out.starts_with([',', '.', '?', '!', ';', ':']) {
        out
    } else {
        format!(" {out}")
    };
    Ok(joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    use rig_core::completion::message::Message;

    /// A chat with the exchanges a, b and c. With `timed`, its messages have the time they were sent.
    fn three_exchanges(dir: &std::path::Path, timed: bool) -> store::Conversation {
        let mut chat = store::Conversation::new("chat".into(), None, None);
        for text in ["a", "b", "c"] {
            chat.messages.push(Message::user(text));
            chat.messages
                .push(Message::assistant(format!("reply {text}")));
        }
        if timed {
            let at = |i| chrono::Utc::now() + chrono::Duration::seconds(i as i64);
            chat.times = (0..6).map(|i| (i, at(i))).collect();
        }
        store::save_conversation(dir, &chat).unwrap();
        chat
    }

    /// The messages as a window shows them, by what it sends for each.
    fn window(chat: &store::Conversation) -> Vec<Shown> {
        let turns = store::view(chat).turns.into_iter();
        let shown = turns.map(|turn| {
            let mut sent = serde_json::to_value(&turn).unwrap();
            sent["text"] = sent["parts"][0]["text"].clone();
            serde_json::from_value(sent).unwrap()
        });
        shown.collect()
    }

    fn one(dir: &std::path::Path, shown: &Shown) -> Result<(), String> {
        let index = shown.index;
        let delete = |chat: &mut _| store::delete_exchange(chat, index);
        delete_shown(dir, "chat", &[shown], delete)
    }

    #[test]
    fn deleting_a_message_refuses_an_old_number_and_clears_its_reason() {
        use crate::chat::traces;

        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let chat = three_exchanges(d, true);
        let since = chrono::Utc::now() - chrono::Duration::hours(1);
        traces::feedback(d, "chat", 3, -1, None, None);
        traces::feedback_reason(d, "chat", 3, "wrong year");
        let messages = || store::load_conversation(d, "chat").unwrap().messages;
        let shown = window(&chat);
        // An answer, and a number past the end.
        let mut past = shown[4].clone();
        past.index = 6;
        for (old, why) in [
            (&shown[3], "not a message you sent"),
            (&past, store::CHAT_CHANGED),
        ] {
            let refused = one(d, old).unwrap_err();
            assert!(refused.contains(why), "{refused}");
            assert_eq!(messages(), chat.messages);
            assert_eq!(traces::rating_reasons(d, since).len(), 1);
        }
        one(d, &shown[2]).unwrap();
        let left = [&chat.messages[..2], &chat.messages[4..]].concat();
        assert_eq!(messages(), left);
        assert!(traces::rating_reasons(d, since).is_empty());
    }

    #[test]
    fn two_windows_on_one_chat_act_only_on_the_messages_they_show() {
        let window_knows = include_str!("../../../../webview/pages/app/chat/shown.ts");
        assert!(window_knows.contains(store::CHAT_CHANGED));
        for timed in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let d = dir.path();
            let chat = three_exchanges(d, timed);
            let messages = || store::load_conversation(d, "chat").unwrap().messages;
            let (first, second) = (window(&chat), window(&chat));
            one(d, &first[0]).unwrap();
            let left = chat.messages[2..].to_vec();
            assert_eq!(messages(), left);
            // The second window still shows b at 2, where c is now.
            assert_eq!(one(d, &second[2]).unwrap_err(), store::CHAT_CHANGED);
            // Of several, one that is not the same refuses all. The first is at its number.
            let current = window(&store::load_conversation(d, "chat").unwrap());
            let several = [&current[0], &second[2]];
            let delete = |chat: &mut _| store::delete_exchanges(chat, &[0, 2]);
            let refused = delete_shown(d, "chat", &several, delete).unwrap_err();
            assert_eq!(refused, store::CHAT_CHANGED);
            // Any other change by number.
            let rewrite = |chat: &mut _| store::rewrite_message(chat, 2, "changed");
            let refused = delete_shown(d, "chat", &[&second[2]], rewrite).unwrap_err();
            assert_eq!(refused, store::CHAT_CHANGED);
            assert_eq!(messages(), left, "timed {timed}");
            // Shown again, it is the right one.
            one(d, &current[0]).unwrap();
            assert_eq!(messages(), chat.messages[4..]);
        }
    }

    #[test]
    fn a_limit_stop_suppresses_the_follow_up_prompt() {
        let mut chat = store::Conversation::new("chat".into(), None, None);
        chat.messages = vec![Message::user("question"), Message::assistant("answer")];
        assert!(follow_up_request_prompt(&chat, None).is_some());
        chat.limit_stop = Some(store::LimitStop {
            limit: store::TurnLimit::Monthly,
            at: 1,
        });
        assert_eq!(follow_up_request_prompt(&chat, None), None);
    }
}
