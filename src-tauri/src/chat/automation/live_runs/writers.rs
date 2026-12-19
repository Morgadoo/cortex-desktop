//! Where each executor starts its record (design D6): the window's turns and routines write
//! `run.json` only, since the window already holds their events; runs started in a terminal
//! (`-p`, the terminal chat) write their events too, for the app to follow.

use std::path::Path;
use std::sync::Arc;

use tokio::sync::watch;

use super::{Kind, Origin, Recorder, RecordingHost, Start};
use crate::chat::engine::{Finish, TurnRequest};
use crate::chat::host::{Host, TauriHost};

/// The first line of `text`, cut to `max` characters: a run's title from its prompt.
pub(crate) fn title_of(text: &str, max: usize) -> String {
    text.lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_default()
        .trim()
        .chars()
        .take(max)
        .collect()
}

/// A turn of the window, recorded while it runs.
pub(crate) async fn run_app_turn(
    app: tauri::AppHandle,
    request: TurnRequest,
    cancel: watch::Receiver<bool>,
) -> Finish {
    run_window_turn(TauriHost::turn(app, &request), request, cancel, Origin::App).await
}

/// A turn of the window (or a routine, by `origin`), recorded while it runs.
pub(crate) async fn run_window_turn(
    host: TauriHost,
    request: TurnRequest,
    cancel: watch::Receiver<bool>,
    origin: Origin,
) -> Finish {
    let recorder = host
        .config_dir()
        .ok()
        .and_then(|dir| window_recorder(&dir, &request, origin));
    let host = Arc::new(RecordingHost::new(Arc::new(host), recorder.clone()));
    let finish = crate::chat::engine::run_turn_on(host, request, cancel).await;
    if let Some(r) = recorder {
        if let Finish::Unverified(reason) = finish {
            r.unverified(reason, false);
        } else {
            r.finish_as_events_say();
        }
    }
    finish
}

/// The record of a window turn: its conversation's title, unless the chat is confidential
/// (R5.10), and a code turn when it works in a folder.
fn window_recorder(dir: &Path, request: &TurnRequest, origin: Origin) -> Option<Recorder> {
    let conversation = crate::chat::store::load_conversation(dir, &request.conversation_id).ok();
    let confidential = conversation.as_ref().is_some_and(|c| c.confidential);
    let title = match &conversation {
        _ if confidential => String::new(),
        Some(c) if !c.title.is_empty() => c.title.clone(),
        _ => title_of(&request.text, 120),
    };
    let kind = match origin {
        Origin::Routine => Kind::Routine,
        _ if request.workdir.is_some() => Kind::Code,
        _ => Kind::Chat,
    };
    Recorder::start(
        dir,
        Start {
            kind,
            origin,
            title,
            model: request.model.clone(),
            conversation: Some(request.conversation_id.clone()),
            workspace: None,
            events: false,
            titled_by_events: !confidential,
        },
    )
}

/// The record of a run started in a terminal: with its events, for the app to follow.
pub(crate) fn terminal_recorder(
    dir: &Path,
    kind: Kind,
    title: String,
    model: &str,
    conversation: &str,
) -> Option<Recorder> {
    Recorder::start(
        dir,
        Start {
            kind,
            origin: Origin::Terminal,
            title,
            model: model.to_string(),
            conversation: Some(conversation.to_string()),
            workspace: None,
            events: true,
            titled_by_events: false,
        },
    )
}
