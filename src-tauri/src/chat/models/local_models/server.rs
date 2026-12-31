//! The endpoint the engine talks to: the managed `llama-server`'s OpenAI-compatible chat
//! completions, on 127.0.0.1 only; candle's own (`candle_chat/`) with the `local-models` feature.

use super::*;
use crate::chat::error::ChatError;

/// The model a `local/<id>` reference runs on, through the built-in endpoint. Whoever asks for
/// it comes before what it is reading ahead.
pub(in crate::chat::models) async fn connect(
    reference: &str,
) -> Result<rig_core::DynModel<rig_core::operation::Completion>, ChatError> {
    super::ahead::give_way();
    connect_quietly(reference).await
}

/// [`connect`] for the reading ahead itself.
pub(super) async fn connect_quietly(
    reference: &str,
) -> Result<rig_core::DynModel<rig_core::operation::Completion>, ChatError> {
    let id = reference
        .strip_prefix(VENDOR)
        .and_then(|r| r.strip_prefix('/'))
        .ok_or_else(|| ChatError::Invalid("Not a built-in model.".into()))?;
    let root = root()?;
    if !installed(&root, id) {
        return Err(ChatError::Invalid(format!(
            "Download {} first (Settings → Model → Models on this computer).",
            entry(id).map_or(id, |e| e.name)
        )));
    }
    // llama-server when its binary can be had (bundled, or downloaded now: the user is talking
    // to a built-in model), else candle where the build has it. A server that fails to start is
    // an error, not hidden.
    let (port, key) = match super::runtime::obtain(&root).await {
        Ok(binary) => {
            let served = serve(
                super::gpu(),
                &super::LOCAL_MODELS.sidecar,
                || super::LOCAL_MODELS.sidecar.shutdown(),
                &binary,
                &model_dir(&root, id)?,
                id,
                super::gpu::Wanted::InUse,
                super::chat_context(&root),
            )
            .await?
            .value;
            (served.port, Some(served.key))
        }
        Err(e) => candle_fallback(id, &e.to_string()).await?,
    };
    let base = format!("http://127.0.0.1:{port}/v1");
    let key = key.and_then(|key| crate::chat::egress::Key::new(&key, &base));
    let settings = crate::chat::providers::ProviderSettings {
        enabled: true,
        base_url: Some(base),
        ..Default::default()
    };
    crate::chat::providers::connect(
        &format!("llamacpp/{id}"),
        &settings,
        key,
        crate::chat::egress::only_here(),
    )
}

/// The port of candle's endpoint for model `id` when no `llama-server` can be had (`reason`):
/// candle cannot load the profile models (R5.2 D8), so for them it says why instead of trying.
#[cfg(feature = "local-models")]
async fn candle_fallback(id: &str, reason: &str) -> Result<(u16, Option<String>), ChatError> {
    if let Some(model) = entry(id).filter(|e| !super::chat_ready(e, false)) {
        return Err(only_on_llama_server(model.name, reason));
    }
    log::warn!("no llama-server here, so {id} runs on candle: {reason}");
    Ok((super::candle_chat::endpoint().await?, None))
}

/// Without `local-models` there is no candle chat engine: every built-in chat model needs
/// `llama-server` (R8.7).
#[cfg(not(feature = "local-models"))]
async fn candle_fallback(id: &str, reason: &str) -> Result<(u16, Option<String>), ChatError> {
    Err(only_on_llama_server(
        entry(id).map_or(id, |e| e.name),
        reason,
    ))
}

pub(super) fn only_on_llama_server(name: &str, reason: &str) -> ChatError {
    ChatError::Invalid(format!(
        "{name} runs only on llama.cpp's server, which could not be had on this computer: {reason}"
    ))
}

/// The chat model's server, through the graphics card's manager (R5.5): the models it would not
/// fit beside are unloaded first, and when the card has no room it runs on the processor. On the
/// device in use (R5.3), or the one the startup test asks for, with `context` tokens (the tier's,
/// R5.4).
#[allow(clippy::too_many_arguments)]
pub(super) async fn serve(
    gpu: &super::gpu::GpuMemory,
    sidecar: &super::sidecar::Sidecar,
    unload: impl Fn() + Send + Sync + 'static,
    binary: &Path,
    dir: &Path,
    id: &str,
    wanted: super::gpu::Wanted,
    context: u32,
) -> Result<super::gpu::Loaded<super::sidecar::Endpoint>, ChatError> {
    let projector_mb = std::fs::metadata(dir.join("mmproj.gguf")).map_or(0, |m| m.len() >> 20);
    let size_mb = entry(id).map_or(0, |e| e.size_mb);
    let request = super::gpu::Request::new(
        super::gpu::Owner::Chat,
        id,
        super::gpu::chat_estimate_mb(size_mb, projector_mb),
        unload,
    )
    // The turn that connected takes its pin within milliseconds; this only covers the gap.
    .reserved_for(std::time::Duration::from_secs(30))
    .on(wanted);
    let loaded = gpu
        .load(request, |target| {
            let mode = super::sidecar::Mode {
                ctx: context,
                ..match target.placement {
                    super::gpu::Placement::Cpu => super::sidecar::Mode::CHAT_ON_PROCESSOR,
                    super::gpu::Placement::Gpu => super::sidecar::Mode::CHAT,
                }
            };
            sidecar.ensure_with(binary, dir, id, target, mode)
        })
        .await?;
    log::info!("built-in model {id} runs on {:?}", loaded.placement);
    Ok(loaded)
}
