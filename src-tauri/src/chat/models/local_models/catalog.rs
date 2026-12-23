//! The built-in models that can be downloaded (report 05 §7.2, roadmap R5.4): each file's place
//! on Hugging Face, the revision it was read at, its SHA-256 and its size.
//!
//! Every pin was read from Hugging Face's file metadata (`/api/models/<repo>` for the revision,
//! `/tree/<revision>?expand=1` for the size and the large-file SHA-256), never from memory and
//! without downloading the file. A download fetches that revision and keeps the file only if its
//! SHA-256 matches. Which of these models a profile uses on this computer is the hardware table's
//! choice (`device/table.rs`); the rest stay in "Ver todos" (the list "Models on this computer").

use super::Kind;

#[cfg(feature = "local-models")]
mod speech_models;

/// A model that can be downloaded: its files on Hugging Face (`repo`, path) saved as names here.
pub struct Entry {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    /// The download in MB (10⁶ bytes), without the vision projector.
    pub size_mb: u32,
    pub note: &'static str,
    pub files: &'static [ModelFile],
    /// A chat model only `llama-server` runs: candle cannot load its architecture.
    pub(crate) llama: Option<LlamaChat>,
}

/// One file of a model: where it is on Hugging Face (`repo`, `path`, at `revision`), the name it
/// is saved as, its SHA-256 and its size. Weights carry both, from Hugging Face's large-file
/// record; the small JSON files have neither, because Hugging Face keeps no SHA-256 for them.
pub struct ModelFile {
    pub repo: &'static str,
    pub path: &'static str,
    pub name: &'static str,
    pub sha256: Option<&'static str>,
    /// Bytes; 0 when not pinned (asked of Hugging Face before the download).
    pub bytes: u64,
    /// The commit the pin was read at, or `main` for the pins made before R5.4.
    pub revision: &'static str,
}

impl ModelFile {
    const fn weights(
        repo: &'static str,
        path: &'static str,
        name: &'static str,
        sha256: &'static str,
        bytes: u64,
    ) -> Self {
        ModelFile {
            repo,
            path,
            name,
            sha256: Some(sha256),
            bytes,
            revision: "main",
        }
    }

    const fn plain(repo: &'static str, path: &'static str, name: &'static str) -> Self {
        ModelFile {
            repo,
            path,
            name,
            sha256: None,
            bytes: 0,
            revision: "main",
        }
    }

    /// The same file at a fixed commit, so a later push to the repository cannot change it.
    const fn at(self, revision: &'static str) -> Self {
        ModelFile { revision, ..self }
    }
}

/// What the hardware table and Privado need to know of a chat model on `llama-server`.
pub(crate) struct LlamaChat {
    /// The family as it appears in model ids with separators removed (`qwen3.5`, `gemma4`), so
    /// the same model on a local server (`qwen3.5:4b`) is recognised.
    pub family: &'static str,
    /// Billions of parameters, as the id says (`26` for `gemma-4-26b-a4b`).
    pub billions: f64,
    /// Parameters read per token, in billions: all of them, or the active ones of a mixture.
    pub active_billions: f64,
    /// The vision projector, saved as `mmproj.gguf`; downloaded with Equilibrado (report 05 §7.1).
    pub projector: Option<ModelFile>,
}

impl LlamaChat {
    /// The projector's size in MB, 0 without one.
    pub(crate) fn projector_mb(&self) -> u32 {
        self.projector
            .as_ref()
            .map_or(0, |f| (f.bytes / 1_000_000) as u32)
    }
}

/// The default embedding model (report 05 §3.5: MIT, 69.0 on MMTEB v2, Portuguese, 1024 wide).
pub(crate) const HARRIER: &str = "harrier-oss-v1-0.6b";
/// The default reranker (report 05 §3.5: Apache-2.0, the safe default).
pub(crate) const QWEN3_RERANKER: &str = "qwen3-reranker-0.6b";
/// The Decisor's local model (canonical vision §3, R5.11): Laya multilingual, a decision model
/// llama.cpp serves on `/v1/systemone` (report 05 §4.4).
pub(crate) const LAYA: &str = "laya-multilingual";
pub(crate) const FLASH: &str = "decider-flash-v1.3";

/// A Qwen3.5 model: Unsloth's conversions, the ones R5.1 measured (report 05 §5.4); dense.
const fn qwen35(billions: f64, projector: Option<ModelFile>) -> Option<LlamaChat> {
    Some(LlamaChat {
        family: "qwen3.5",
        billions,
        active_billions: billions,
        projector,
    })
}

pub const CATALOG: &[Entry] = &[
    // The profile models (report 05 §7.2, R5.4), all Apache-2.0, Q4_K_M. Pins read 2026-12-17.
    Entry {
        id: "qwen3.5-0.8b",
        name: "Qwen3.5 0.8B",
        kind: Kind::Chat,
        size_mb: 533,
        note: "Fast on computers with 4 GB of memory: titles, short answers, rewrites.",
        files: &[
            // unsloth/Qwen3.5-0.8B-GGUF @ 6ab461498e2023f6e3c1baea90a8f0fe38ab64d0
            ModelFile::weights(
                "unsloth/Qwen3.5-0.8B-GGUF",
                "Qwen3.5-0.8B-Q4_K_M.gguf",
                "model.gguf",
                "bd258782e35f7f458f8aced1adc053e6e92e89bc735ba3be89d38a06121dc517",
                532_517_120,
            )
            .at("6ab461498e2023f6e3c1baea90a8f0fe38ab64d0"),
        ],
        // Never Equilibrado in the table, so no projector.
        llama: qwen35(0.8, None),
    },
    Entry {
        id: "qwen3.5-2b",
        name: "Qwen3.5 2B",
        kind: Kind::Chat,
        size_mb: 1_281,
        note: "Fast on 8 GB; everyday answers on 4 GB. Reads images.",
        files: &[
            // unsloth/Qwen3.5-2B-GGUF @ f6d5376be1edb4d416d56da11e5397a961aca8ae
            ModelFile::weights(
                "unsloth/Qwen3.5-2B-GGUF",
                "Qwen3.5-2B-Q4_K_M.gguf",
                "model.gguf",
                "aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223",
                1_280_835_840,
            )
            .at("f6d5376be1edb4d416d56da11e5397a961aca8ae"),
        ],
        llama: qwen35(
            2.0,
            Some(
                ModelFile::weights(
                    "unsloth/Qwen3.5-2B-GGUF",
                    "mmproj-F16.gguf",
                    "mmproj.gguf",
                    "7035e9cb8d7c6a9681d07eef9a364783e86ea4cd73faab2eabb4f43a101830c7",
                    668_227_264,
                )
                .at("f6d5376be1edb4d416d56da11e5397a961aca8ae"),
            ),
        ),
    },
    Entry {
        id: "qwen3.5-4b",
        name: "Qwen3.5 4B",
        kind: Kind::Chat,
        size_mb: 2_741,
        note: "Everyday answers on 8 GB; fast with a graphics card. Reads images.",
        files: &[
            // unsloth/Qwen3.5-4B-GGUF @ e87f176479d0855a907a41277aca2f8ee7a09523
            ModelFile::weights(
                "unsloth/Qwen3.5-4B-GGUF",
                "Qwen3.5-4B-Q4_K_M.gguf",
                "model.gguf",
                "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4",
                2_740_937_888,
            )
            .at("e87f176479d0855a907a41277aca2f8ee7a09523"),
        ],
        llama: qwen35(
            4.0,
            Some(
                ModelFile::weights(
                    "unsloth/Qwen3.5-4B-GGUF",
                    "mmproj-F16.gguf",
                    "mmproj.gguf",
                    "cd88edcf8d031894960bb0c9c5b9b7e1fea6ebee02b9f7ce925a00d12891f864",
                    672_423_616,
                )
                .at("e87f176479d0855a907a41277aca2f8ee7a09523"),
            ),
        ),
    },
    Entry {
        id: "qwen3.5-9b",
        name: "Qwen3.5 9B",
        kind: Kind::Chat,
        size_mb: 5_681,
        note: "Writing, documents and images on 16 GB or more.",
        files: &[
            // unsloth/Qwen3.5-9B-GGUF @ 3885219b6810b007914f3a7950a8d1b469d598a5
            ModelFile::weights(
                "unsloth/Qwen3.5-9B-GGUF",
                "Qwen3.5-9B-Q4_K_M.gguf",
                "model.gguf",
                "03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8",
                5_680_522_464,
            )
            .at("3885219b6810b007914f3a7950a8d1b469d598a5"),
        ],
        llama: qwen35(
            9.0,
            Some(
                ModelFile::weights(
                    "unsloth/Qwen3.5-9B-GGUF",
                    "mmproj-F16.gguf",
                    "mmproj.gguf",
                    "f70dc3509053962b0d0d3ee8a7eacebf5d60aa560cad78254ae8698516ae029f",
                    918_166_080,
                )
                .at("3885219b6810b007914f3a7950a8d1b469d598a5"),
            ),
        ),
    },
    Entry {
        id: "gemma-4-12b",
        name: "Gemma 4 12B",
        kind: Kind::Chat,
        size_mb: 7_122,
        note: "Google's dense 12B: careful answers and the best European Portuguese; 32 GB or a graphics card of 8 GB.",
        files: &[
            // unsloth/gemma-4-12b-it-GGUF @ fc034cfff751157913579611efad8462ac1be606
            ModelFile::weights(
                "unsloth/gemma-4-12b-it-GGUF",
                "gemma-4-12b-it-Q4_K_M.gguf",
                "model.gguf",
                "0a270ec9fe6b34f4a0d33992b6135117b484ebc4766ab76b51d4ae8c457e4c42",
                7_121_861_440,
            )
            .at("fc034cfff751157913579611efad8462ac1be606"),
        ],
        llama: Some(LlamaChat {
            family: "gemma4",
            billions: 12.0,
            active_billions: 12.0,
            projector: Some(
                ModelFile::weights(
                    "unsloth/gemma-4-12b-it-GGUF",
                    "mmproj-F16.gguf",
                    "mmproj.gguf",
                    "91f086971e56d7a7d8d39e271873fccdb49541bd259d6e02c401a4f1cb7a219e",
                    175_115_840,
                )
                .at("fc034cfff751157913579611efad8462ac1be606"),
            ),
        }),
    },
    Entry {
        id: "gemma-4-26b-a4b",
        name: "Gemma 4 26B-A4B",
        kind: Kind::Chat,
        size_mb: 16_948,
        note: "Reasoning and code on 32 GB: a mixture of experts, faster than its size.",
        files: &[
            // unsloth/gemma-4-26B-A4B-it-GGUF @ c099eb48e663fd284577b04978a94ffccb261841; the
            // UD-Q4_K_M R5.1 measured (report 05 §5.4).
            ModelFile::weights(
                "unsloth/gemma-4-26B-A4B-it-GGUF",
                "gemma-4-26B-A4B-it-UD-Q4_K_M.gguf",
                "model.gguf",
                "f2c28b3dc4776931ac6f879e11f203dec637ea0f14267a86ec8f6165f63f293f",
                16_947_541_728,
            )
            .at("c099eb48e663fd284577b04978a94ffccb261841"),
        ],
        llama: Some(LlamaChat {
            family: "gemma4",
            billions: 26.0,
            active_billions: 3.8,
            projector: Some(
                ModelFile::weights(
                    "unsloth/gemma-4-26B-A4B-it-GGUF",
                    "mmproj-F16.gguf",
                    "mmproj.gguf",
                    "418a6d8723067cd712235facbbc5cba6c8fbbd413fc1292d2aace5a027d5a42f",
                    1_193_058_784,
                )
                .at("c099eb48e663fd284577b04978a94ffccb261841"),
            ),
        }),
    },
    Entry {
        id: "minicpm5-15b-a2.5b",
        name: "MiniCPM5 15B-A2.5B",
        kind: Kind::Chat,
        size_mb: 9_116,
        note: "Reasoning and code on 16 GB: 2.5B active parameters, quick on a processor. English and Chinese first.",
        files: &[
            // openbmb/MiniCPM5-15B-A2.5B-GGUF @ b88a7997e986940c7c55bb6f584ff73d2322ae66, the
            // maker's own conversion. Text only.
            ModelFile::weights(
                "openbmb/MiniCPM5-15B-A2.5B-GGUF",
                "MiniCPM5-15B-A2.5B-Q4_K_M.gguf",
                "model.gguf",
                "658e7b698a9ad0a7bd061b9a676a48c5c6acc0cf8bb98e327d6b3c8b306cf523",
                9_115_883_936,
            )
            .at("b88a7997e986940c7c55bb6f584ff73d2322ae66"),
        ],
        llama: Some(LlamaChat {
            family: "minicpm5",
            billions: 15.0,
            active_billions: 2.5,
            projector: None,
        }),
    },
    Entry {
        id: "qwen3.6-35b-a3b",
        name: "Qwen3.6 35B-A3B",
        kind: Kind::Chat,
        size_mb: 22_135,
        note: "The strongest for code here; 32 GB of memory or a large graphics card.",
        files: &[
            // unsloth/Qwen3.6-35B-A3B-GGUF @ a483e9e6cbd595906af30beda3187c2663a1118c
            ModelFile::weights(
                "unsloth/Qwen3.6-35B-A3B-GGUF",
                "Qwen3.6-35B-A3B-UD-Q4_K_M.gguf",
                "model.gguf",
                "ac0e2c1189e055faa36eff361580e79c5bd6f8e76bffb4ce547f167d53e31a61",
                22_134_528_992,
            )
            .at("a483e9e6cbd595906af30beda3187c2663a1118c"),
        ],
        // Only ever Inteligente, which reads no images: no projector.
        llama: Some(LlamaChat {
            family: "qwen3.6",
            billions: 35.0,
            active_billions: 3.0,
            projector: None,
        }),
    },
    // Older chat models: candle or llama-server. Pins from main; sizes read 2026-12-17.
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
                491_400_032,
            ),
            ModelFile::plain(
                "Qwen/Qwen2.5-0.5B-Instruct",
                "tokenizer.json",
                "tokenizer.json",
            ),
        ],
        llama: None,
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
                1_117_320_736,
            ),
            ModelFile::plain(
                "Qwen/Qwen2.5-1.5B-Instruct",
                "tokenizer.json",
                "tokenizer.json",
            ),
        ],
        llama: None,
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
                1_055_609_536,
            ),
            ModelFile::plain(
                "HuggingFaceTB/SmolLM2-1.7B-Instruct",
                "tokenizer.json",
                "tokenizer.json",
            ),
        ],
        llama: None,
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
                2_497_280_256,
            ),
            ModelFile::plain("Qwen/Qwen3-4B", "tokenizer.json", "tokenizer.json"),
        ],
        llama: None,
    },
    Entry {
        id: "qwen2.5-7b",
        name: "Qwen 2.5 7B",
        kind: Kind::Chat,
        size_mb: 4_700,
        note: "The strongest of the older models; 16 GB of memory, slower on a laptop.",
        files: &[
            ModelFile::weights(
                "bartowski/Qwen2.5-7B-Instruct-GGUF",
                "Qwen2.5-7B-Instruct-Q4_K_M.gguf",
                "model.gguf",
                "65b8fcd92af6b4fefa935c625d1ac27ea29dcb6ee14589c55a8f115ceaaa1423",
                4_683_074_240,
            ),
            ModelFile::plain(
                "Qwen/Qwen2.5-7B-Instruct",
                "tokenizer.json",
                "tokenizer.json",
            ),
        ],
        llama: None,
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
                90_868_376,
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
        llama: None,
    },
    Entry {
        id: HARRIER,
        name: "Harrier 0.6B (embeddings)",
        kind: Kind::Embedding,
        size_mb: 640,
        note: "Semantic search in Portuguese and 90+ other languages, on this computer.",
        files: &[
            // mradermacher/harrier-oss-v1-0.6b-GGUF @ d79decec1ab9442e969e79804515b9c31683d30e.
            // Reviewed in R5.4 (2026-12-17): Microsoft publishes only the safetensors, and
            // neither ggml-org, Unsloth nor Microsoft has a GGUF of it; every GGUF is a community
            // conversion, and this Q8_0 is the most downloaded and the one report 05 §6.4
            // budgets. The SHA-256 pin refuses any other file. Switch if ggml-org publishes one.
            ModelFile::weights(
                "mradermacher/harrier-oss-v1-0.6b-GGUF",
                "harrier-oss-v1-0.6b.Q8_0.gguf",
                "model.gguf",
                "ba2c9408f82cfdb73aaf70aaea9f125f3fb24c5e76ce0efb469e1530e5ec53e4",
                639_448_320,
            )
            .at("d79decec1ab9442e969e79804515b9c31683d30e"),
        ],
        llama: None,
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
                639_153_184,
            ),
        ],
        llama: None,
    },
    Entry {
        id: FLASH,
        name: "Decider Flash v1.3 (4B, Apache-2.0)",
        kind: Kind::Decision,
        size_mb: 3816,
        note: "Decider Flash v1.3 got 57 out of 68 cases right in tests.",
        files: &[ModelFile::weights(
            "fxoz/pplx-decider-flash-v1.3-GGUF",
            "pplx-decider-flash-v1.3-Q4_K_M.gguf",
            "model.gguf",
            "be71648b53548959a995f5a4404264d9edefeab775ff51d3b6a14b3b882c7600",
            3_816_314_208,
        )
        .at("6ff75cda62a1cbbceda5d0a24b81dab874a28b85")],
        llama: None,
    },
    Entry {
        id: LAYA,
        name: "Laya (Decisor)",
        kind: Kind::Decision,
        size_mb: 449,
        note: "Picks the profile, spots personal data and judges the risk of an action, on the processor.",
        files: &[
            // ggml-org/Laya-GGUF @ 83d83a173ecc9a04c5360f3a051e82d498c19b69: llama.cpp's own
            // conversion of convaiinnovations/laya-multilingual (Apache-2.0, mmBERT-base 322M,
            // 100+ languages). Q8_0, as report 05 §4.4 budgets; BF16 is twice the size.
            ModelFile::weights(
                "ggml-org/Laya-GGUF",
                "Laya-Q8_0.gguf",
                "model.gguf",
                "ac6a51fd7a7907bc9dd61e85f7e6b989f57a635e2232a8f0345f5c51ca6cb3ea",
                449_397_728,
            )
            .at("83d83a173ecc9a04c5360f3a051e82d498c19b69"),
        ],
        llama: None,
    },
    #[cfg(feature = "local-models")]
    speech_models::TURBO,
    #[cfg(feature = "local-models")]
    speech_models::LARGE,
    #[cfg(feature = "local-models")]
    speech_models::MEDIUM,
    #[cfg(feature = "local-models")]
    speech_models::SMALL,
    #[cfg(feature = "local-models")]
    speech_models::PARAKEET,
    #[cfg(feature = "local-models")]
    speech_models::QWEN,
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
                151_061_672,
            ),
            ModelFile::plain("openai/whisper-tiny", "config.json", "config.json"),
            ModelFile::plain("openai/whisper-tiny", "tokenizer.json", "tokenizer.json"),
        ],
        llama: None,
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
                290_403_936,
            ),
            ModelFile::plain("openai/whisper-base", "config.json", "config.json"),
            ModelFile::plain("openai/whisper-base", "tokenizer.json", "tokenizer.json"),
        ],
        llama: None,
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
                966_995_080,
            ),
            ModelFile::plain("openai/whisper-small", "config.json", "config.json"),
            ModelFile::plain("openai/whisper-small", "tokenizer.json", "tokenizer.json"),
        ],
        llama: None,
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
                1_617_824_864,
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
        llama: None,
    },
];

/// Chat models no longer offered because their licences are not free software (the Llama
/// Community License, the Qwen Research License). Copies already downloaded keep working and can
/// be deleted: they are listed only while installed, and cannot be downloaded again.
pub(super) const RETIRED: &[Entry] = &[
    Entry {
        id: "qwen2.5-3b",
        name: "Qwen 2.5 3B",
        kind: Kind::Chat,
        size_mb: 2_000,
        note: RETIRED_NOTE,
        files: &[],
        llama: None,
    },
    Entry {
        id: "llama-3.2-1b",
        name: "Llama 3.2 1B",
        kind: Kind::Chat,
        size_mb: 810,
        note: RETIRED_NOTE,
        files: &[],
        llama: None,
    },
    Entry {
        id: "llama-3.2-3b",
        name: "Llama 3.2 3B",
        kind: Kind::Chat,
        size_mb: 2_000,
        note: RETIRED_NOTE,
        files: &[],
        llama: None,
    },
];

const RETIRED_NOTE: &str =
    "No longer offered: its licence is not free software. It still works; delete it to free the space.";
