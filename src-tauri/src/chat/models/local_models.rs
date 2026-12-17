//! The built-in model runtime (Osaurus's and LM Studio's local models, OpenBot's on-device
//! dictation): chat models and Whisper speech-to-text run on this computer. Nothing to install:
//! a model is downloaded once from Hugging Face (Settings → Providers → Built-in models) and
//! works offline after that.
//!
//! - Chat models (GGUF, 4-bit, `catalog.rs`): the profile models of the hardware table (R5.4:
//!   Qwen3.5, Gemma 4, MiniCPM5, Qwen3.6) and older ones (Qwen 2.5, Qwen 3, SmolLM2), all under
//!   free licences. They appear in the model picker as `local/<id>` and run on llama.cpp's
//!   `llama-server`, a process the app manages (`sidecar.rs`, binary from `runtime.rs`), with
//!   tools and the context of this computer's tier. Where that binary cannot be had, candle serves
//!   the older ones through a small OpenAI-compatible endpoint on 127.0.0.1 (`server.rs`),
//!   without tools; the profile models, which candle cannot load, are then not offered.
//! - Retrieval (R5.6): harrier-oss-v1-0.6b turns text into vectors and Qwen3-Reranker-0.6B orders
//!   search results, each on a `llama-server` of its own, on the processor. MiniLM stays on candle.
//! - Speech: Whisper (tiny to large-v3-turbo) as the "Built-in" speech-to-text engine, for the
//!   composer's microphone and for dictation anywhere.

use crate::chat::error::ChatError;
use crate::chat::profiles::Profile;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use candle_core::{Device, Tensor};
use serde::Serialize;
use serde_json::{json, Value};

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
}

/// The model a profile uses with Privado on when the user chose none, if it is on this computer.
pub(crate) struct ProfileDefault {
    /// The family as it appears in model ids with separators removed (`qwen3.5`, `gemma4`).
    pub family: &'static str,
    /// Billions of parameters, as the id says (`26` for `gemma-4-26b-a4b`).
    pub billions: f64,
}

/// The default local model of each profile. PROVISIONAL until decision C4, the blind European
/// Portuguese test only the owner can judge (kit in `scripts/pt-pt-test/`). Chosen from the speeds
/// measured on the owner's PC (`docs/modelos-locais-medicoes.md`, report 05 §5.4) and report 05
/// §7.3: Rápido 39 tok/s on a 4 GB card, Equilibrado 12, Inteligente 16 (a mixture of experts,
/// faster than the 9B). They are the hardware table's row for this PC (`Tier::Ram32`, a test ties
/// the two); without a stored detection they steer the choice among the models already here.
pub(crate) const fn provisional_default(profile: Profile) -> ProfileDefault {
    match profile {
        // Qwen3.5-4B.
        Profile::Fast => ProfileDefault {
            family: "qwen3.5",
            billions: 4.0,
        },
        // Qwen3.5-9B.
        Profile::Balanced => ProfileDefault {
            family: "qwen3.5",
            billions: 9.0,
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
    CATALOG.iter().any(|e| e.id == id)
}

static ROOT: OnceLock<PathBuf> = OnceLock::new();

/// What the built-in models have running: downloads, the loaded weights, the requests waiting
/// for them, and the embedder and speech model once loaded.
#[derive(Default)]
struct LocalModels {
    /// Models being downloaded, and those asked to stop.
    downloads: Mutex<Vec<String>>,
    cancelled: Mutex<Vec<String>>,
    embedder: Mutex<Option<embedding::Embedder>>,
    /// The chat model in memory; fair, so requests take turns in arrival order.
    loaded: parking_lot::FairMutex<Option<generation::Loaded>>,
    /// Requests waiting for the runtime's thread, and the signal that one arrived.
    pending: (
        Mutex<std::collections::VecDeque<generation::Job>>,
        std::sync::Condvar,
    ),
    /// Requests waiting for or using the processor.
    queued: std::sync::atomic::AtomicUsize,
    speech: Mutex<Option<speech::Speech>>,
    /// The `llama-server` the chat models run on, when this computer has its binary.
    sidecar: sidecar::Sidecar,
    /// Who has the graphics card: the chat model, and the other local models as they come.
    gpu: gpu::GpuMemory,
    /// The retrieval models' own servers: a chat turn searches while its model runs, so they
    /// cannot share the chat's.
    embed_sidecar: sidecar::Sidecar,
    rerank_sidecar: sidecar::Sidecar,
    /// Held while the runtime downloads, so two first messages fetch it once.
    runtime_fetch: tokio::sync::Mutex<()>,
    /// Held while the startup test runs: one at a time.
    device_test: tokio::sync::Mutex<()>,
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

/// Whether a downloaded chat model can be offered: candle runs the older ones, but a model only
/// `llama-server` runs needs that server here (R5.2 D8: candle is never its fallback).
pub(crate) fn chat_ready(e: &Entry, served: bool) -> bool {
    e.kind == Kind::Chat && (served || e.llama.is_none())
}

/// The chat server's context on this computer: its tier's (R5.4), from the stored detection.
pub(crate) fn chat_context(root: &Path) -> u32 {
    device::load(root).context()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub size_mb: u32,
    pub note: String,
    pub installed: bool,
    pub downloading: bool,
}

/// The models offered, then the retired ones still on this computer.
pub fn list(root: &Path) -> Vec<View> {
    known()
        .filter(|e| offered(e.id) || installed(root, e.id))
        .map(|e| View {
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
/// tier's context; on candle, neither, and the models only `llama-server` runs are left out.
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
            context_window: Some(if served { context } else { CONTEXT as u32 }),
        })
        .collect()
}

/// Whether the built-in chat models run on `llama-server` here (its binary is on this computer),
/// so they get the chat's tools and full prompt; on candle they get a short brief and none.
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

/// The graphics card's manager, for every part of the app that loads a local model (R5.5).
pub(crate) fn gpu() -> &'static gpu::GpuMemory {
    &LOCAL_MODELS.gpu
}

/// For a chat turn whose model is `model_id`: keeps the built-in chat model on its device until
/// the turn ends, with the notice to show if it moved to the processor. `None` for other models.
pub(crate) fn turn_hold(model_id: Option<&str>) -> Option<gpu::Hold> {
    LOCAL_MODELS.gpu.hold(gpu::Owner::Chat, model_id?)
}

mod catalog;
pub(crate) mod device;
mod downloads;
mod embedding;
mod generation;
pub(crate) mod gpu;
mod runtime;
mod server;
mod sidecar;
mod speech;
pub use catalog::{Entry, ModelFile, CATALOG};
pub(crate) use catalog::{HARRIER, QWEN3_RERANKER};
pub(crate) use downloads::*;
pub(in crate::chat) use embedding::*;
pub use generation::*;
pub use server::*;
pub(in crate::chat) use speech::*;

#[cfg(test)]
mod tests;
