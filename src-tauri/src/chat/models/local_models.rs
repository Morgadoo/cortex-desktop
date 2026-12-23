//! The built-in model runtime (Osaurus's and LM Studio's local models, OpenBot's on-device
//! dictation): chat models and Whisper speech-to-text run on this computer. Nothing to install:
//! a model is downloaded once from Hugging Face (Settings → Model → Models on this computer) and
//! works offline after that.
//!
//! - Chat models (GGUF, 4-bit, `catalog.rs`): the profile models of the hardware table (R5.4:
//!   Qwen3.5, Gemma 4, MiniCPM5, Qwen3.6) and older ones (Qwen 2.5, Qwen 3, SmolLM2), all under
//!   free licences. They appear in the model picker as `local/<id>` and run on llama.cpp's
//!   `llama-server`, a process the app manages (`sidecar.rs`, binary from `runtime.rs`), with
//!   tools and the context of this computer's tier. Where that binary cannot be had, a build with
//!   the `local-models` feature runs the older ones on candle (`candle_chat/`), without tools; the
//!   lightweight build then offers no built-in chat model (R8.7: candle only for Whisper).
//! - Retrieval (R5.6): harrier-oss-v1-0.6b turns text into vectors and Qwen3-Reranker-0.6B orders
//!   search results, each on a `llama-server` of its own, on the processor. MiniLM, on candle,
//!   exists only with `local-models`.
//! - The Decisor (R5.11): Laya, a decision model, on a `llama-server` of its own on the
//!   processor, answering `/v1/systemone`; started in the background by the first decision
//!   that wants it, never waited for.
//! - Speech: Whisper (tiny to large-v3-turbo) on candle, in every build, as the "Built-in"
//!   speech-to-text engine, for the composer's microphone and for dictation anywhere.

use crate::chat::error::ChatError;
use crate::chat::profiles::Profile;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use candle_core::{Device, Tensor};
use serde::Serialize;

pub const VENDOR: &str = "local";

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Chat,
    Speech,
    /// Turns text into vectors, for semantic library search.
    Embedding,
    /// Reads a question beside each passage found and scores how well it answers it.
    Reranker,
    /// Answers choice questions with a probability per option (the Decisor's Laya).
    Decision,
}

/// The model a profile uses with Privado on when the user chose none, if it is on this computer.
pub(crate) struct ProfileDefault {
    /// The family as it appears in model ids with separators removed (`qwen3.5`, `gemma4`).
    pub family: &'static str,
    /// Billions of parameters, as the id says (`26` for `gemma-4-26b-a4b`).
    pub billions: f64,
}

/// The default local model of each profile. Rápido and Inteligente come from the speeds measured
/// on the owner's PC (`docs/modelos-locais-medicoes.md`, report 05 §5.4 and §7.3): 39 tok/s on a
/// 4 GB card, and 16 for a mixture of experts. Equilibrado is Gemma 4 12B since decision C4: it
/// wrote the best European Portuguese of the models that read images, in an automated blind test
/// (`scripts/pt-pt-test/`), ahead of Qwen3.5-9B, which stays the faster alternative. They are the
/// hardware table's row for this PC (`Tier::Ram32`, a test ties the two); without a stored
/// detection they steer the choice among the models already here.
pub(crate) const fn profile_default(profile: Profile) -> ProfileDefault {
    match profile {
        // Qwen3.5-4B.
        Profile::Fast => ProfileDefault {
            family: "qwen3.5",
            billions: 4.0,
        },
        // Gemma 4 12B.
        Profile::Balanced => ProfileDefault {
            family: "gemma4",
            billions: 12.0,
        },
        // Gemma 4 26B-A4B.
        Profile::Smart => ProfileDefault {
            family: "gemma4",
            billions: 26.0,
        },
    }
}

/// Every model the app knows: those offered, then those retired.
fn known() -> impl Iterator<Item = &'static Entry> {
    CATALOG.iter().chain(catalog::RETIRED)
}

pub fn entry(id: &str) -> Option<&'static Entry> {
    known().find(|e| e.id == id)
}

/// Whether the model can be downloaded now.
pub(crate) fn offered(id: &str) -> bool {
    CATALOG.iter().any(|e| e.id == id && built(e))
}

/// Whether this build runs candle's chat engine and MiniLM: the `local-models` feature (R8.7).
pub(crate) const CANDLE_CHAT: bool = cfg!(feature = "local-models");

/// Whether this build can run the model at all: a candle-only embedder (MiniLM) needs
/// `local-models`; everything else runs on `llama-server`, or is Whisper, in every build.
pub(crate) fn built(e: &Entry) -> bool {
    CANDLE_CHAT || e.kind != Kind::Embedding || served_retrieval(e)
}

static ROOT: OnceLock<PathBuf> = OnceLock::new();

/// What the built-in models have running: downloads, the servers, the speech model once loaded,
/// and with `local-models` candle's chat engine and embedder.
#[derive(Default)]
struct LocalModels {
    /// Models being downloaded, and those asked to stop.
    downloads: Mutex<Vec<String>>,
    cancelled: Mutex<Vec<String>>,
    #[cfg(feature = "local-models")]
    embedder: Mutex<Option<embedding::Embedder>>,
    /// Candle's chat engine, where `llama-server` cannot be had.
    #[cfg(feature = "local-models")]
    candle: candle_chat::CandleChat,
    speech: Mutex<Option<speech_cache::Resident>>,
    speech_notify: OnceLock<Box<dyn Fn(speech_cache::SpeechState) + Send + Sync>>,
    speech_timer: OnceLock<()>,
    speech_devices: Mutex<std::collections::BTreeMap<String, String>>,
    speech_run: Mutex<()>,
    #[cfg(feature = "local-models")]
    detector: Mutex<speech_vad::Detector>,
    /// The `llama-server` the chat models run on, when this computer has its binary.
    sidecar: sidecar::Sidecar,
    /// Who has the graphics card: the chat model, and the other local models as they come.
    gpu: gpu::GpuMemory,
    /// The retrieval models' own servers: a chat turn searches while its model runs, so they
    /// cannot share the chat's.
    embed_sidecar: sidecar::Sidecar,
    rerank_sidecar: sidecar::Sidecar,
    /// The Decisor's own server (R5.11), and when its last start failed: it is not tried again
    /// for a while, so a broken install does not spawn a process per decision.
    decisor_sidecar: sidecar::Sidecar,
    decisor_failed: Mutex<Option<std::time::Instant>>,
    /// What the chat server reads while the person writes.
    ahead: ahead::Ahead,
    /// Held while the runtime downloads, so two first messages fetch it once.
    runtime_fetch: tokio::sync::Mutex<()>,
    /// Held while the startup test runs: one at a time.
    device_test: tokio::sync::Mutex<()>,
    /// Held while the Decisor's vector sums (R5.13) are seeded or updated: one writer at a time.
    decisor_vectors: tokio::sync::Mutex<()>,
}

// Process-wide: a model's weights take gigabytes and the processor runs one at a time, so there is
// one of each per process. The model layer below the turn (connecting a model, embedding a text,
// transcribing) is reached with no app state, from the app, the CLI and the local API alike.
static LOCAL_MODELS: std::sync::LazyLock<LocalModels> =
    std::sync::LazyLock::new(LocalModels::default);

/// Where models are kept: the app's local data folder (not the settings folder, so backups and
/// sync leave gigabytes of weights alone). Set once at start.
pub(crate) fn init(local_data_dir: &Path) {
    let _ = ROOT.set(local_data_dir.join("models"));
}

pub fn root() -> Result<PathBuf, ChatError> {
    ROOT.get()
        .cloned()
        .ok_or_else(|| ChatError::Invalid("The model folder is not set up yet.".into()))
}

fn model_dir(root: &Path, id: &str) -> Result<PathBuf, ChatError> {
    entry(id)
        .ok_or_else(|| format!("Unknown model `{id}`."))
        .map_err(ChatError::Invalid)?;
    Ok(root.join(id))
}

pub(crate) fn installed(root: &Path, id: &str) -> bool {
    model_dir(root, id).is_ok_and(|d| d.join(".complete").exists())
}

/// Downloaded, and with its projector when `vision` asks for one (Equilibrado).
pub(crate) fn installed_for(root: &Path, id: &str, vision: bool) -> bool {
    installed(root, id) && (!vision || root.join(id).join("mmproj.gguf").is_file())
}

/// Whether a downloaded chat model can be offered: with `local-models` candle runs the older ones,
/// but a model only `llama-server` runs needs that server here (R5.2 D8: candle is never its
/// fallback); without the feature every chat model needs it (R8.7).
pub(crate) fn chat_ready(e: &Entry, served: bool) -> bool {
    e.kind == Kind::Chat && (served || CANDLE_CHAT && e.llama.is_none())
}

/// The chat server's context on this computer: its tier's (R5.4), from the stored detection.
pub(crate) fn chat_context(root: &Path) -> u32 {
    device::load(root).context()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub fit: Option<fit::Fit>,
    pub speech_device: Option<String>,
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub size_mb: u32,
    pub note: String,
    pub installed: bool,
    pub downloading: bool,
}

/// A first visit to Welcome needs detection, without asking any configured model server.
pub(crate) async fn catalogue(root: &Path) -> Vec<View> {
    let stored = device::probe::stored_with_hardware(root).await;
    list_with_device(root, &stored)
}

/// Catalogue tests use a fixture directory without probing the test machine.
#[cfg(test)]
fn list(root: &Path) -> Vec<View> {
    list_with_device(root, &device::load(root))
}

/// The models offered, then the retired ones still on this computer.
fn list_with_device(root: &Path, stored: &device::Stored) -> Vec<View> {
    let device = stored.device();
    known()
        .filter(|e| built(e) && (offered(e.id) || installed(root, e.id)))
        .map(|e| View {
            fit: stored
                .hardware
                .as_ref()
                .zip(device.as_ref())
                .and_then(|(hw, d)| fit::evaluate(e, hw, d, stored.test.as_ref())),
            speech_device: LOCAL_MODELS
                .speech_devices
                .lock()
                .ok()
                .and_then(|d| d.get(e.id).cloned()),
            id: e.id.into(),
            name: e.name.into(),
            kind: e.kind,
            size_mb: e.size_mb,
            note: e.note.into(),
            installed: installed(root, e.id),
            downloading: downloads()
                .lock()
                .is_ok_and(|d| d.contains(&e.id.to_string())),
        })
        .collect()
}

/// The chat models downloaded, for the model picker. On `llama-server` they take tools and the
/// tier's context; on candle (`local-models`), neither, and the models only `llama-server` runs
/// are left out. Without the feature and the server, none.
pub(in crate::chat) fn models(root: &Path) -> Vec<crate::chat::providers::ModelView> {
    let served = runtime::locate(root).is_some();
    let context = chat_context(root);
    known()
        .filter(|e| chat_ready(e, served) && installed(root, e.id))
        .map(|e| crate::chat::providers::ModelView {
            reference: format!("{VENDOR}/{}", e.id),
            vendor: VENDOR.into(),
            provider_label: "Built-in (on this computer)".into(),
            id: e.id.into(),
            name: e.name.into(),
            reasoning: false,
            tools: served,
            context_window: Some(if served { context } else { candle_context() }),
        })
        .collect()
}

/// Whether `reference` names a built-in model of this computer.
pub(in crate::chat) fn is_built_in(reference: &str) -> bool {
    reference
        .strip_prefix(VENDOR)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// The tokens one request to a built-in model may hold: the context its server is started with.
pub(in crate::chat) fn built_in_window() -> u64 {
    let window = match root() {
        Ok(root) if runtime::locate(&root).is_some() => chat_context(&root),
        Ok(_) => candle_context(),
        Err(_) => 0,
    };
    // With nothing here to run one yet, what it will have once there is.
    u64::from(if window == 0 {
        sidecar::CONTEXT
    } else {
        window
    })
}

/// The context of a chat model on candle.
#[cfg(feature = "local-models")]
fn candle_context() -> u32 {
    candle_chat::CONTEXT as u32
}

/// Without `local-models` no chat model runs on candle, so `models` never asks.
#[cfg(not(feature = "local-models"))]
fn candle_context() -> u32 {
    0
}

/// Whether the built-in chat models run on `llama-server` here (its binary is on this computer),
/// so they get the chat's tools and full prompt; on candle they get a short brief and none.
#[cfg(feature = "local-models")]
pub(crate) fn on_llama_server() -> bool {
    root().is_ok_and(|r| runtime::locate(&r).is_some())
}

/// The built-in model `llama-server` is serving now, its base URL and its key, without starting
/// one (the Decisor's local tier reads it; R5.7).
pub(crate) fn serving() -> Option<(String, String, String)> {
    let (model, endpoint) = LOCAL_MODELS.sidecar.serving()?;
    Some((
        model,
        format!("http://127.0.0.1:{}/v1", endpoint.port),
        endpoint.key,
    ))
}

/// Stops the local model server at once: the app is exiting.
pub(crate) fn shutdown() {
    LOCAL_MODELS.sidecar.shutdown();
    LOCAL_MODELS.embed_sidecar.shutdown();
    LOCAL_MODELS.rerank_sidecar.shutdown();
    LOCAL_MODELS.decisor_sidecar.shutdown();
}

/// Whether a model runs on `llama-server` for retrieval (a GGUF embedding model or a reranker),
/// so candle never loads it and its download brings the runtime.
pub(crate) fn served_retrieval(e: &Entry) -> bool {
    matches!(e.kind, Kind::Embedding | Kind::Reranker)
        && e.files.iter().any(|f| f.name == "model.gguf")
}

/// The server of a built-in retrieval model, started if needed: `None` when the model is not
/// downloaded or this computer has no `llama-server` (nothing is fetched at search time).
pub(crate) async fn serve_retrieval(id: &str) -> Result<Option<sidecar::Endpoint>, ChatError> {
    let Some(e) = entry(id).filter(|e| served_retrieval(e)) else {
        return Ok(None);
    };
    // No models folder (the CLI before start-up, tests): no model is downloaded.
    let Ok(root) = root() else {
        return Ok(None);
    };
    if !installed(&root, id) {
        return Ok(None);
    }
    let Some(binary) = runtime::locate(&root) else {
        return Ok(None);
    };
    let (sidecar, mode, owner): (&'static sidecar::Sidecar, _, _) = match e.kind {
        Kind::Reranker => (
            &LOCAL_MODELS.rerank_sidecar,
            sidecar::Mode::RERANKER,
            gpu::Owner::Reranker,
        ),
        _ => (
            &LOCAL_MODELS.embed_sidecar,
            sidecar::Mode::EMBEDDING,
            gpu::Owner::Embedding,
        ),
    };
    let dir = model_dir(&root, id)?;
    // Registered with the card's manager (R5.5) so it knows every local model, but on the
    // processor (report 05 §6.4): searching never takes the card from the chat model.
    let request = gpu::Request::new(owner, id, 0, || sidecar.shutdown()).on(gpu::Wanted::Processor);
    let loaded = gpu()
        .load(request, |target| {
            sidecar.ensure_with(&binary, &dir, id, target, mode)
        })
        .await?;
    Ok(Some(loaded.value))
}

/// "Modelo do Decisor" on this computer: the local chat model by default.
pub(crate) fn decisor_model() -> device::DecisorModel {
    root().map_or_else(|_| Default::default(), |r| device::load(&r).decisor)
}

/// How long a failed start of the Decisor's server keeps it from being tried again.
const DECISOR_RETRY: std::time::Duration = std::time::Duration::from_secs(600);

/// The Decisor's server when it is ready: its model, base URL and key. Otherwise `None`, and,
/// when the selected model is downloaded and this computer has `llama-server`, the server is started in the
/// background, so a decision never waits for a model to load (R5.11 D2). Nothing is downloaded.
pub(crate) fn decisor_server(id: &'static str) -> Option<(String, String, String)> {
    let models = &*LOCAL_MODELS;
    if let Some((model, endpoint)) = models.decisor_sidecar.serving().filter(|(m, _)| m == id) {
        return Some((
            model,
            format!("http://127.0.0.1:{}", endpoint.port),
            endpoint.key,
        ));
    }
    let root = root().ok()?;
    if !installed(&root, id) {
        return None;
    }
    let recently_failed = models
        .decisor_failed
        .lock()
        .is_ok_and(|f| f.is_some_and(|at| at.elapsed() < DECISOR_RETRY));
    if recently_failed || tokio::runtime::Handle::try_current().is_err() {
        return None;
    }
    let binary = runtime::locate(&root)?;
    let dir = model_dir(&root, id).ok()?;
    tokio::spawn(async move {
        let sidecar = &LOCAL_MODELS.decisor_sidecar;
        // On the processor (report 05 §8): the Decisor never takes the card from the chat model.
        let request = gpu::Request::new(gpu::Owner::Decisor, id, 0, || sidecar.shutdown())
            .on(gpu::Wanted::Processor);
        let started = gpu()
            .load(request, |target| {
                sidecar.ensure_with(&binary, &dir, id, target, sidecar::Mode::DECISION)
            })
            .await;
        if let Err(e) = started {
            log::warn!("the Decisor's model did not start: {e}");
            if let Ok(mut f) = LOCAL_MODELS.decisor_failed.lock() {
                *f = Some(std::time::Instant::now());
            }
        }
    });
    None
}

/// harrier's server for the Decisor's "Rápido (vetores)" reader (R5.13): its base URL and key
/// when it is serving. Otherwise `None`, and when harrier is downloaded its server is started in
/// the background (on the processor, as for search), so a decision never waits for it. Nothing
/// is downloaded.
pub(crate) fn decisor_vectors_server() -> Option<(String, String)> {
    if let Some((model, endpoint)) = LOCAL_MODELS.embed_sidecar.serving() {
        if model == HARRIER {
            return Some((format!("http://127.0.0.1:{}", endpoint.port), endpoint.key));
        }
    }
    let root = root().ok()?;
    if !installed(&root, HARRIER) || tokio::runtime::Handle::try_current().is_err() {
        return None;
    }
    tokio::spawn(async {
        if let Err(e) = serve_retrieval(HARRIER).await {
            log::warn!("harrier did not start for the Decisor: {e}");
        }
    });
    None
}

/// Held while the Decisor's vector sums are written (R5.13).
pub(crate) fn decisor_vectors_lock() -> &'static tokio::sync::Mutex<()> {
    &LOCAL_MODELS.decisor_vectors
}

/// The graphics card's manager, for every part of the app that loads a local model (R5.5).
pub(crate) fn gpu() -> &'static gpu::GpuMemory {
    &LOCAL_MODELS.gpu
}

/// For a chat turn whose model is `model_id`: keeps the built-in chat model on its device until
/// the turn ends, with the notice to show if it moved to the processor. `None` for other models.
pub(crate) fn turn_hold(model_id: Option<&str>) -> Option<gpu::Hold> {
    LOCAL_MODELS.gpu.hold(gpu::Owner::Chat, model_id?)
}

mod ahead;
#[cfg(feature = "local-models")]
mod candle_chat;
mod catalog;
pub(crate) mod device;
mod downloads;
#[cfg(feature = "local-models")]
mod embedding;
mod fit;
pub(crate) mod gpu;
mod runtime;
mod server;
mod sidecar;
mod speech;
mod speech_vad;
pub(crate) use ahead::give_way;
pub(in crate::chat) use ahead::{may_read_ahead, read_ahead};
pub(in crate::chat) use speech_vad::{activity, Activity};
mod speech_cache;
pub(in crate::chat) use speech_cache::{observe_speech, SpeechState};
mod speech_choice;
pub(crate) use speech_choice::SpeechDevice;
pub(in crate::chat) use speech_choice::*;
#[cfg(feature = "local-models")]
mod speech_native;
pub(crate) mod speech_weights;
#[cfg(feature = "local-models")]
pub(in crate::chat) use candle_chat::brief;
#[cfg(feature = "local-models")]
pub(in crate::chat::models) use candle_chat::endpoint;
pub use catalog::{Entry, ModelFile, CATALOG};
pub(crate) use catalog::{FLASH, HARRIER, LAYA, QWEN3_RERANKER};
pub(crate) use downloads::*;
#[cfg(feature = "local-models")]
pub(in crate::chat) use embedding::*;
pub(in crate::chat::models) use server::*;
pub(in crate::chat) use speech::*;

#[cfg(test)]
mod tests;
