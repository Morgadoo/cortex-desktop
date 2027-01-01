//! Speech that may not leave this computer and that nothing here could turn into text.

use super::{egress, ChatError, Path};
use crate::chat::local_models::NO_SPEECH_MODEL;

/// Whether the gate refused the speech: for Private, or for the class of its chat.
pub(in crate::chat) fn refused(why: &ChatError) -> bool {
    let why = why.to_string();
    why == egress::CONTENT_STAYS || why.starts_with("[privado-blocked:")
}

/// What the person is told when such speech `failed`: why it was not sent, and how to get a model.
pub(in crate::chat) fn unheard(dir: &Path, confidential: bool, failed: &ChatError) -> String {
    log::info!("speech that stays here was not transcribed: {failed}");
    let ui_text = crate::chat::ui_language::shown_text(dir);
    match (failed.to_string() == NO_SPEECH_MODEL, confidential) {
        (false, _) => ui_text("Kept on this computer, but not turned into text. Check the speech model in Settings → Voice."),
        (_, true) => ui_text("This is confidential and there is no speech model here. Get one in Settings → Model."),
        _ => ui_text("Private is on and there is no speech model here. Get one in Settings → Model."),
    }
}
