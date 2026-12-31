//! The model that reads an image outside a turn: the text of a photo or scan added to a library
//! (OCR) and the screenshots of a recording turned into a skill.
//!
//! A turn is routed by R5.8's rule and R5.10's gate; these errands used to take the default
//! model, which may be in the cloud while Privado is on. Here they follow the same two rules:
//! with Privado on, or with content whose classification stays on this computer, the image goes
//! only to a model here that reads images, and with none the errand is refused in one sentence
//! that says what to do. Nothing falls back to the cloud. Otherwise the asked model reads it, as
//! before.
//!
//! The content these errands read has no classification of its own (a file the person picks,
//! their own screen), so it gets the one new artifacts get: `internal` unless the person chose
//! otherwise under "Classification of new artifacts". A photo for a confidential library stays
//! here as the library does.

use async_trait::async_trait;
use cortex_artifacts::Classification;
use std::path::{Path, PathBuf};

use crate::chat::artifact_gate::Gate;
use crate::chat::error::ChatError;
use crate::chat::{local_models, profiles, providers};

/// Said when Privado keeps the image here and no model here reads images. The window lists it so
/// it is translated (`chat/route-reason.ts`).
pub(crate) const PRIVATE_NO_EYES: &str = "Not read: Private keeps images on this computer, and there is no model here that reads images. Download the Balanced model under Settings → Model, or turn off Private.";

/// Said when the image is confidential and no model here reads images.
pub(crate) const CONFIDENTIAL_NO_EYES: &str = "Not read: this image is confidential and stays on this computer, and there is no model here that reads images. Download the Balanced model under Settings → Model.";

/// Said when there is no model at all and nothing has to stay here (as before).
const NO_MODEL: &str = "Set up a model first.";

/// What the choice needs to know about the app.
#[async_trait]
pub(crate) trait Eyes: Send + Sync {
    /// Privado is on.
    fn private(&self) -> bool;
    /// The model asked for, as `vendor/model` when it resolves to one.
    async fn asked(&self) -> Option<String>;
    /// The models on this computer that read images, best first.
    async fn here(&self) -> Vec<String>;
    /// Whether `model` runs on this computer.
    fn runs_here(&self, model: &str) -> bool;
}

/// The model that may read an image of `class`: the asked one when nothing has to stay here;
/// else the asked one if it is here and reads images, or the first model here that does. With
/// none, the sentence that says why, and nothing is sent.
pub(crate) async fn choose(eyes: &dyn Eyes, class: Classification) -> Result<String, ChatError> {
    let asked = eyes.asked().await;
    let private = eyes.private();
    if !private && !class.stays_here() {
        return asked.ok_or_else(|| ChatError::Invalid(NO_MODEL.into()));
    }
    let here = eyes.here().await;
    // `runs_here` again: a list that named a cloud model by mistake still sends nothing there.
    asked
        .filter(|m| here.contains(m))
        .or_else(|| here.into_iter().next())
        .filter(|m| eyes.runs_here(m))
        .ok_or_else(|| {
            ChatError::Invalid(
                if private {
                    PRIVATE_NO_EYES
                } else {
                    CONFIDENTIAL_NO_EYES
                }
                .into(),
            )
        })
}

/// The model and its gate for reading an image the person brought in, `asked` for (or the
/// default model): the gate has passed the image, so a backup model may take over only where
/// the image may go. `library` is the classification of the library it is for.
pub(crate) async fn for_image(
    config_dir: &Path,
    asked: Option<String>,
    title: &str,
    library: Option<Classification>,
) -> Result<(String, Gate), ChatError> {
    let class = library
        .filter(|c| c.stays_here())
        .unwrap_or_else(|| crate::chat::privacy::new_artifacts(config_dir));
    let eyes = AppEyes {
        dir: config_dir.to_path_buf(),
        asked,
    };
    let model = choose(&eyes, class).await?;
    let gate = Gate::for_model(config_dir, &model);
    gate.pass(title, class, ())
        .ok_or_else(|| ChatError::Invalid(CONFIDENTIAL_NO_EYES.into()))?;
    Ok((model, gate))
}

/// Whether `error` is one of the refusals above, which hold for every image the person adds at
/// once and so are said once.
pub(crate) fn refused(error: &str) -> bool {
    error == PRIVATE_NO_EYES || error == CONFIDENTIAL_NO_EYES
}

/// The text in the image at `path` (`media_type`, as `libraries::is_image` names it) for a library
/// of `class`: OCR with the model [`for_image`] chooses from the default model.
pub(crate) async fn read_text(
    config_dir: &Path,
    path: &Path,
    media_type: &str,
    class: Classification,
) -> Result<String, ChatError> {
    use base64::Engine as _;
    use rig_core::completion::message::{ImageMediaType, Message, MimeType, UserContent};
    let name = path
        .file_name()
        .map_or_else(|| "image".into(), |n| n.to_string_lossy().into_owned());
    let media = ImageMediaType::from_mime_type(media_type)
        .ok_or_else(|| ChatError::Invalid(format!("{media_type} images are not supported.")))?;
    let (model, gate) = for_image(config_dir, None, &name, Some(class)).await?;
    let bytes = crate::chat::at_rest::read(path).map_err(|e| ChatError::Invalid(e.to_string()))?;
    let message = Message::User {
        content: vec![
            UserContent::text(OCR_PROMPT),
            UserContent::image_base64(
                base64::engine::general_purpose::STANDARD.encode(bytes),
                Some(media),
                None,
            ),
        ],
    };
    let request = rig_core::completion::CompletionRequest::new(message).max_tokens(8_000u64);
    let text = crate::chat::connect::ask_text_gated(config_dir, &model, request, 180, Some(&gate))
        .await
        .map_err(|e| {
            ChatError::Invalid(format!(
                "{model} could not read it ({e}); it needs a model that can see images."
            ))
        })?;
    if text.trim().eq_ignore_ascii_case("NO TEXT") {
        return Err(ChatError::Invalid("no text was found in the image.".into()));
    }
    Ok(text)
}

const OCR_PROMPT: &str = "Transcribe all the text in this image exactly, in reading order, keeping headings, lists and \
    table rows (as Markdown). Describe charts, photos and diagrams in one short line each, in square brackets. \
    Output only the transcription. If there is no text at all, reply NO TEXT.";

/// The app's models.
struct AppEyes {
    dir: PathBuf,
    asked: Option<String>,
}

#[async_trait]
impl Eyes for AppEyes {
    fn private(&self) -> bool {
        providers::load(&self.dir).profiles.private
    }

    fn runs_here(&self, model: &str) -> bool {
        profiles::runs_here(&providers::load(&self.dir), model)
    }

    async fn asked(&self) -> Option<String> {
        let file = providers::load(&self.dir);
        let reference = match self.asked.clone().or_else(|| file.default_model.clone()) {
            Some(r) => r,
            None => providers::models(&file).await.first()?.reference.clone(),
        };
        // A profile or Automático stands for a model; one that does not resolve now is left to
        // the request, which says why, unless the image has to stay here.
        match crate::chat::connect::concrete(&self.dir, &reference).await {
            Ok(model) => Some(model),
            Err(_) if file.profiles.private => None,
            Err(_) => Some(reference),
        }
    }

    async fn here(&self) -> Vec<String> {
        let file = providers::load(&self.dir);
        let mut out = Vec::new();
        // Built-in models read images only with their projector (Equilibrado's, R5.4).
        if let Ok(root) = local_models::root() {
            out.extend(
                local_models::models(&root)
                    .into_iter()
                    .filter(|m| local_models::installed_for(&root, &m.id, true))
                    .map(|m| m.reference),
            );
        }
        // A local server does not say which of its models see; the request says when one cannot.
        out.extend(
            providers::local_provider_models(&file)
                .await
                .into_iter()
                .map(|m| m.reference),
        );
        out
    }
}

#[cfg(test)]
mod tests;
