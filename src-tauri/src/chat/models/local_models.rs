//! The built-in model runtime (Osaurus's and LM Studio's local models, OpenBot's on-device
//! dictation): chat models and Whisper speech-to-text run on this computer. Nothing to install:
//! a model is downloaded once from Hugging Face (Settings → Providers → Built-in models) and
//! works offline after that.
//!
//! - Chat models (GGUF, 4-bit): Qwen 2.5, Qwen 3 and SmolLM2, all under free licences. They
//!   appear in the model picker as `local/<id>` and run on llama.cpp's `llama-server`, a process
//!   the app manages (`sidecar.rs`, binary from `runtime.rs`), with tools and a 32K context.
//!   Where that binary cannot be had, candle serves them through a small OpenAI-compatible
//!   endpoint on 127.0.0.1 (`server.rs`), without tools.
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

/// A model that can be downloaded: its files on Hugging Face (`repo`, path) saved as names here.
pub struct Entry {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    pub size_mb: u32,
    pub note: &'static str,
    pub files: &'static [ModelFile],
}

/// One file of a model: where it is on Hugging Face (`repo`, `path`), the name it is saved as,
/// and the SHA-256 it must have. Weights carry one, from Hugging Face's large-file record; the
/// small JSON files have none, because Hugging Face keeps no SHA-256 for them.
pub struct ModelFile {
    pub repo: &'static str,
    pub path: &'static str,
    pub name: &'static str,
    pub sha256: Option<&'static str>,
}

impl ModelFile {
    const fn weights(
        repo: &'static str,
        path: &'static str,
        name: &'static str,
        sha256: &'static str,
    ) -> Self {
        ModelFile {
            repo,
            path,
            name,
            sha256: Some(sha256),
        }
    }

    const fn plain(repo: &'static str, path: &'static str, name: &'static str) -> Self {
        ModelFile {
            repo,
            path,
            name,
            sha256: None,
        }
    }
}

/// The default embedding model (report 05 §3.5: MIT, 69.0 on MMTEB v2, Portuguese, 1024 wide).
pub(crate) const HARRIER: &str = "harrier-oss-v1-0.6b";
/// The default reranker (report 05 §3.5: Apache-2.0, the safe default).
pub(crate) const QWEN3_RERANKER: &str = "qwen3-reranker-0.6b";

pub const CATALOG: &[Entry] = &[
    Entry {
        id: "qwen2.5-0.5b",
        name: "Qwen 2.5 0.5B",
        kind: Kind::Chat,
        size_mb: 500,
        note: "Tiny and quick: short answers, rewrites, titles. Any computer.",
        files: &[
            ModelFile::weights(
                "Qwen/Qwen2.5-0.5B-Instruct-GGUF",
                "qwen2.5-0.5b-instruct-q4_k_m.gguf",
                "model.gguf",
                "74a4da8c9fdbcd15bd1f6d01d621410d31c6fc00986f5eb687824e7b93d7a9db",
            ),
            ModelFile::plain(
                "Qwen/Qwen2.5-0.5B-Instruct",
                "tokenizer.json",
                "tokenizer.json",
            ),
        ],
    },
    Entry {
        id: "qwen2.5-1.5b",
        name: "Qwen 2.5 1.5B",
        kind: Kind::Chat,
        size_mb: 1_100,
        note: "Good everyday answers on most laptops.",
        files: &[
            ModelFile::weights(
                "Qwen/Qwen2.5-1.5B-Instruct-GGUF",
                "qwen2.5-1.5b-instruct-q4_k_m.gguf",
                "model.gguf",
                "6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e",
            ),
            ModelFile::plain(
                "Qwen/Qwen2.5-1.5B-Instruct",
                "tokenizer.json",
                "tokenizer.json",
            ),
        ],
    },
    Entry {
        id: "smollm2-1.7b",
        name: "SmolLM2 1.7B",
        kind: Kind::Chat,
        size_mb: 1_060,
        note: "Hugging Face's small open model; quick, English first.",
        files: &[
            ModelFile::weights(
                "HuggingFaceTB/SmolLM2-1.7B-Instruct-GGUF",
                "smollm2-1.7b-instruct-q4_k_m.gguf",
                "model.gguf",
                "decd2598bc2c8ed08c19adc3c8fdd461ee19ed5708679d1c54ef54a5a30d4f33",
            ),
            ModelFile::plain(
                "HuggingFaceTB/SmolLM2-1.7B-Instruct",
                "tokenizer.json",
                "tokenizer.json",
            ),
        ],
    },
    Entry {
        id: "qwen3-4b",
        name: "Qwen 3 4B",
        kind: Kind::Chat,
        size_mb: 2_500,
        note: "Better reasoning and writing; 8 GB of memory or more.",
        files: &[
            ModelFile::weights(
                "Qwen/Qwen3-4B-GGUF",
                "Qwen3-4B-Q4_K_M.gguf",
                "model.gguf",
                "7485fe6f11af29433bc51cab58009521f205840f5b4ae3a32fa7f92e8534fdf5",
            ),
            ModelFile::plain("Qwen/Qwen3-4B", "tokenizer.json", "tokenizer.json"),
        ],
    },
    Entry {
        id: "qwen2.5-7b",
        name: "Qwen 2.5 7B",
        kind: Kind::Chat,
        size_mb: 4_700,
        note: "The strongest here; 16 GB of memory, slower on a laptop.",
        files: &[
            ModelFile::weights(
                "bartowski/Qwen2.5-7B-Instruct-GGUF",
                "Qwen2.5-7B-Instruct-Q4_K_M.gguf",
                "model.gguf",
                "65b8fcd92af6b4fefa935c625d1ac27ea29dcb6ee14589c55a8f115ceaaa1423",
            ),
            ModelFile::plain(
                "Qwen/Qwen2.5-7B-Instruct",
                "tokenizer.json",
                "tokenizer.json",
            ),
        ],
    },
    Entry {
        id: "minilm-l6",
        name: "MiniLM L6 (embeddings)",
        kind: Kind::Embedding,
        size_mb: 90,
        note: "Semantic search for your libraries, on this computer (English first).",
        files: &[
            ModelFile::weights(
                "sentence-transformers/all-MiniLM-L6-v2",
                "model.safetensors",
                "model.safetensors",
                "53aa51172d142c89d9012cce15ae4d6cc0ca6895895114379cacb4fab128d9db",
            ),
            ModelFile::plain(
                "sentence-transformers/all-MiniLM-L6-v2",
                "config.json",
                "config.json",
            ),
            ModelFile::plain(
                "sentence-transformers/all-MiniLM-L6-v2",
                "tokenizer.json",
                "tokenizer.json",
            ),
        ],
    },
    Entry {
        id: HARRIER,
        name: "Harrier 0.6B (embeddings)",
        kind: Kind::Embedding,
        size_mb: 640,
        note: "Semantic search in Portuguese and 90+ other languages, on this computer.",
        files: &[
            // Microsoft publishes no GGUF; this Q8_0 conversion is the one report 05 §6.4
            // budgets. The pin is Hugging Face's large-file record.
            ModelFile::weights(
                "mradermacher/harrier-oss-v1-0.6b-GGUF",
                "harrier-oss-v1-0.6b.Q8_0.gguf",
                "model.gguf",
                "ba2c9408f82cfdb73aaf70aaea9f125f3fb24c5e76ce0efb469e1530e5ec53e4",
            ),
        ],
    },
    Entry {
        id: QWEN3_RERANKER,
        name: "Qwen3 Reranker 0.6B",
        kind: Kind::Reranker,
        size_mb: 640,
        note: "Puts the passages that answer a question first, in library and project searches.",
        files: &[
            // llama.cpp's own conversion, with the rerank head and template.
            ModelFile::weights(
                "ggml-org/Qwen3-Reranker-0.6B-Q8_0-GGUF",
                "qwen3-reranker-0.6b-q8_0.gguf",
                "model.gguf",
                "22c9979ce4fbcdc5acdc310c6641c32797eff1aa980b8f7a2db8a8ea23429a48",
            ),
        ],
    },
    Entry {
        id: "whisper-tiny",
        name: "Whisper tiny",
        kind: Kind::Speech,
        size_mb: 150,
        note: "Fast dictation; fine for clear speech.",
        files: &[
            ModelFile::weights(
                "openai/whisper-tiny",
                "model.safetensors",
                "model.safetensors",
                "7ebd0e69e78190ffe1438491fa05cc1f5c1aa3a4c4db3bc1723adbb551ea2395",
            ),
            ModelFile::plain("openai/whisper-tiny", "config.json", "config.json"),
            ModelFile::plain("openai/whisper-tiny", "tokenizer.json", "tokenizer.json"),
        ],
    },
    Entry {
        id: "whisper-base",
        name: "Whisper base",
        kind: Kind::Speech,
        size_mb: 290,
        note: "A good balance for dictation.",
        files: &[
            ModelFile::weights(
                "openai/whisper-base",
                "model.safetensors",
                "model.safetensors",
                "07cadb9f25677c8d50df603e66a98fbd842cce45047139baeb16e6219a1e807b",
            ),
            ModelFile::plain("openai/whisper-base", "config.json", "config.json"),
            ModelFile::plain("openai/whisper-base", "tokenizer.json", "tokenizer.json"),
        ],
    },
    Entry {
        id: "whisper-small",
        name: "Whisper small",
        kind: Kind::Speech,
        size_mb: 970,
        note: "More accurate, other languages too; slower.",
        files: &[
            ModelFile::weights(
                "openai/whisper-small",
                "model.safetensors",
                "model.safetensors",
                "1d7734884874f1a1513ed9aa760a4f8e97aaa02fd6d93a3a85d27b2ae9ca596b",
            ),
            ModelFile::plain("openai/whisper-small", "config.json", "config.json"),
            ModelFile::plain("openai/whisper-small", "tokenizer.json", "tokenizer.json"),
        ],
    },
    Entry {
        id: "whisper-large-v3-turbo",
        name: "Whisper large-v3 turbo",
        kind: Kind::Speech,
        size_mb: 1_620,
        note: "The most accurate; best with a fast computer.",
        files: &[
            ModelFile::weights(
                "openai/whisper-large-v3-turbo",
                "model.safetensors",
                "model.safetensors",
                "542566a422ae4f3fd23f1ba11add198fca01bbf82e66e6a2857b3f608b1eb9d1",
            ),
            ModelFile::plain(
                "openai/whisper-large-v3-turbo",
                "config.json",
                "config.json",
            ),
            ModelFile::plain(
                "openai/whisper-large-v3-turbo",
                "tokenizer.json",
                "tokenizer.json",
            ),
        ],
    },
];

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
/// faster than the 9B). Not in [`CATALOG`]: this runtime cannot load them yet (R5.2), so for now
/// they only steer the choice among the models a local server already has.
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

/// Chat models no longer offered because their licences are not free software (the Llama
/// Community License, the Qwen Research License). Copies already downloaded keep working and can
/// be deleted: they are listed only while installed, and cannot be downloaded again.
const RETIRED: &[Entry] = &[
    Entry {
        id: "qwen2.5-3b",
        name: "Qwen 2.5 3B",
        kind: Kind::Chat,
        size_mb: 2_000,
        note: RETIRED_NOTE,
        files: &[],
    },
    Entry {
        id: "llama-3.2-1b",
        name: "Llama 3.2 1B",
        kind: Kind::Chat,
        size_mb: 810,
        note: RETIRED_NOTE,
        files: &[],
    },
    Entry {
        id: "llama-3.2-3b",
        name: "Llama 3.2 3B",
        kind: Kind::Chat,
        size_mb: 2_000,
        note: RETIRED_NOTE,
        files: &[],
    },
];

const RETIRED_NOTE: &str =
    "No longer offered: its licence is not free software. It still works; delete it to free the space.";

/// Every model the app knows: those offered, then those retired.
fn known() -> impl Iterator<Item = &'static Entry> {
    CATALOG.iter().chain(RETIRED)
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

/// The chat models downloaded, for the model picker. On `llama-server` they take tools and a
/// long context; on candle, neither.
pub(in crate::chat) fn models(root: &Path) -> Vec<crate::chat::providers::ModelView> {
    let served = runtime::locate(root).is_some();
    known()
        .filter(|e| e.kind == Kind::Chat && installed(root, e.id))
        .map(|e| crate::chat::providers::ModelView {
            reference: format!("{VENDOR}/{}", e.id),
            vendor: VENDOR.into(),
            provider_label: "Built-in (on this computer)".into(),
            id: e.id.into(),
            name: e.name.into(),
            reasoning: false,
            tools: served,
            context_window: Some(if served {
                sidecar::CONTEXT
            } else {
                CONTEXT as u32
            }),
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

pub(crate) mod device;
mod downloads;
mod embedding;
mod generation;
pub(crate) mod gpu;
mod runtime;
mod server;
mod sidecar;
mod speech;
pub(crate) use downloads::*;
pub(in crate::chat) use embedding::*;
pub use generation::*;
pub use server::*;
pub(in crate::chat) use speech::*;

#[cfg(test)]
mod tests;
