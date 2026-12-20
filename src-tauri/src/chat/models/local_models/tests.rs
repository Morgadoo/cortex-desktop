#[test]
fn a_live_guess_preserves_each_occurrence_in_and_across_windows() {
    for phrase in [
        "Remind me Remind me Remind me Remind me",
        "Remind me to send, to send the report",
        "Book a table for four",
        "Hello. hello",
        "",
    ] {
        let mut text = String::new();
        speech::append_speech(&mut text, phrase);
        assert_eq!(text, phrase);
    }
    let mut text = String::new();
    for piece in [
        "teste de som teste de som",
        "teste de som 1 2 3 4 5 6 7 8 9 10 teste de som",
        "teste de som",
    ] {
        speech::append_speech(&mut text, piece);
    }
    assert_eq!(
        text,
        "teste de som teste de som teste de som 1 2 3 4 5 6 7 8 9 10 teste de som teste de som"
    );
}

use super::*;

#[test]
fn retired_models_stay_usable_while_downloaded() {
    let dir = tempfile::tempdir().unwrap();
    let id = "llama-3.2-1b";
    assert!(!offered(id));
    assert!(list(dir.path()).iter().all(|v| v.id != id));
    let model = dir.path().join(id);
    std::fs::create_dir_all(&model).unwrap();
    std::fs::write(model.join(".complete"), "").unwrap();
    assert!(list(dir.path()).iter().any(|v| v.id == id && v.installed));
    // No llama-server in a temporary folder: only candle (`local-models`) could run it.
    if runtime::locate(dir.path()).is_none() {
        assert_eq!(models(dir.path()).iter().any(|m| m.id == id), CANDLE_CHAT);
    }
    remove(dir.path(), id).unwrap();
    assert!(!installed(dir.path(), id));
}

#[test]
fn mel_filters_match_whispers() {
    let f = mel_filters(80);
    assert_eq!(f.len(), 80 * 201);
    // Each filter is a triangle: non-negative, with weight somewhere, and the first rises from 0 Hz.
    assert!(f.iter().all(|v| *v >= 0.0));
    assert!((0..80).all(|m| f[m * 201..(m + 1) * 201].iter().any(|v| *v > 0.0)));
    assert_eq!(f[0], 0.0);
    assert!(f[1] > 0.0);
}

#[test]
fn wav_files_become_16khz_mono() {
    // 0.1 s of 8 kHz stereo 16-bit: left at half scale, right silent.
    let frames = 800u32;
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + frames * 4).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&8000u32.to_le_bytes());
    wav.extend_from_slice(&(8000u32 * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(frames * 4).to_le_bytes());
    for _ in 0..frames {
        wav.extend_from_slice(&16384i16.to_le_bytes());
        wav.extend_from_slice(&0i16.to_le_bytes());
    }
    let s = wav_samples(&wav).unwrap();
    assert_eq!(s.len(), 1600);
    assert!((s[100] - 0.25).abs() < 1e-3);
    assert!(wav_samples(b"not audio").is_err());
}

/// Downloads the models the live tests use into `CORTEX_FETCH_MODELS` (as `CORTEX_TEST_MODELS`
/// expects them), through the app's own downloader; `CORTEX_FETCH_MODEL_IDS` narrows the list.
/// Models already there are kept.
#[tokio::test]
#[ignore]
async fn fetch_models_for_live_tests() {
    let Ok(dir) = std::env::var("CORTEX_FETCH_MODELS") else {
        return;
    };
    let root = Path::new(&dir).join("models");
    let ids = std::env::var("CORTEX_FETCH_MODEL_IDS").unwrap_or_else(|_| {
        // MiniLM is offered only by a build with `local-models`.
        if CANDLE_CHAT {
            "qwen2.5-0.5b,minilm-l6,whisper-tiny".into()
        } else {
            "qwen2.5-0.5b,whisper-tiny".into()
        }
    });
    for id in ids.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if installed(&root, id) {
            eprintln!("{id}: already downloaded");
            continue;
        }
        let mut last = 0;
        download(&root, id, |done, total| {
            if done >= last + 50_000_000 || done == total {
                eprintln!("{id}: {} of {} MB", done / 1_000_000, total / 1_000_000);
                last = done;
            }
        })
        .await
        .unwrap();
        assert!(installed(&root, id), "{id} is complete");
    }
}

/// With Whisper downloaded (`CORTEX_TEST_MODELS`) and a recording (`CORTEX_TEST_WAV`).
#[test]
#[ignore]
fn a_downloaded_whisper_transcribes() {
    let (Ok(dir), Ok(wav)) = (
        std::env::var("CORTEX_TEST_MODELS"),
        std::env::var("CORTEX_TEST_WAV"),
    ) else {
        return;
    };
    let root = Path::new(&dir).join("models");
    let samples = audio_samples(&std::fs::read(wav).unwrap()).unwrap();
    let started = std::time::Instant::now();
    let text = transcribe(&root, "whisper-tiny", &samples, "", false).unwrap();
    eprintln!(
        "{:.1} s of audio in {:?}: {text}",
        samples.len() as f64 / 16_000.0,
        started.elapsed()
    );
    assert!(text.to_lowercase().contains("country"), "{text}");
}

/// With MiniLM downloaded (`CORTEX_TEST_MODELS`): similar sentences land close together.
#[cfg(feature = "local-models")]
#[test]
#[ignore]
fn a_downloaded_embedder_groups_meanings() {
    let Ok(dir) = std::env::var("CORTEX_TEST_MODELS") else {
        return;
    };
    let root = Path::new(&dir).join("models");
    let v = embed_texts(
        &root,
        "minilm-l6",
        &[
            "How do I cancel the contract?".into(),
            "Termination clause: either party may end the agreement with 30 days notice.".into(),
            "The bakery sells sourdough on Saturdays.".into(),
        ],
    )
    .unwrap();
    assert_eq!(v.len(), 3);
    assert_eq!(v[0].len(), 384);
    let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
    eprintln!(
        "contract~termination {:.3}, contract~bakery {:.3}",
        dot(&v[0], &v[1]),
        dot(&v[0], &v[2])
    );
    assert!(dot(&v[0], &v[1]) > dot(&v[0], &v[2]) + 0.1);
}

#[test]
fn the_catalog_is_well_formed() {
    for e in CATALOG {
        // A retrieval model on llama-server, and a chat model only llama-server runs, need only
        // their GGUF, which holds the tokenizer.
        if native_speech(e) {
            assert!(e.files.iter().all(|f| f.revision.len() == 40));
        } else if served_retrieval(e) || e.llama.is_some() || e.kind == Kind::Decision {
            assert_eq!(e.files.len(), 1, "{}", e.id);
        } else {
            assert!(
                e.files.iter().any(|f| f.name == "tokenizer.json"),
                "{}",
                e.id
            );
        }
        match e.kind {
            Kind::Chat | Kind::Reranker | Kind::Decision => {
                assert!(e.files.iter().any(|f| f.name == "model.gguf"))
            }
            Kind::Embedding if served_retrieval(e) => {}
            Kind::Speech if native_speech(e) => {
                assert!(matches!(e.files[0].name, "model.bin" | "encoder.int8.onnx"))
            }
            Kind::Speech | Kind::Embedding => assert!(
                e.files.iter().any(|f| f.name == "model.safetensors")
                    && e.files.iter().any(|f| f.name == "config.json")
            ),
        }
        // Every weight file is pinned by its SHA-256; a wrong download is refused.
        for f in e.files {
            let weights =
                native_speech(e) || f.name.ends_with(".gguf") || f.name.ends_with(".safetensors");
            assert_eq!(weights, f.sha256.is_some(), "{} {}", e.id, f.name);
            if let Some(sum) = f.sha256 {
                assert!(
                    sum.len() == 64 && sum.chars().all(|c| c.is_ascii_hexdigit()),
                    "{}",
                    e.id
                );
            }
        }
    }
    let dir = tempfile::tempdir().unwrap();
    assert!(list(dir.path()).iter().all(|v| !v.installed));
    assert!(models(dir.path()).is_empty());
    // The defaults of semantic search are offered, and candle never loads them.
    for id in [HARRIER, QWEN3_RERANKER] {
        assert!(offered(id) && served_retrieval(entry(id).unwrap()), "{id}");
    }
    assert_eq!(entry(HARRIER).unwrap().kind, Kind::Embedding);
    assert_eq!(entry(QWEN3_RERANKER).unwrap().kind, Kind::Reranker);
    // The Decisor's model (R5.11): offered in every build, one pinned GGUF, never retrieval.
    let laya = entry(LAYA).unwrap();
    assert_eq!(laya.kind, Kind::Decision);
    assert!(offered(LAYA) && !served_retrieval(laya));
    assert_eq!(laya.files[0].repo, "ggml-org/Laya-GGUF");
    assert_eq!(laya.files[0].revision.len(), 40);
    let flash = entry(FLASH).unwrap();
    assert_eq!(flash.kind, Kind::Decision);
    assert!(offered(FLASH) && !served_retrieval(flash));
    assert_eq!(flash.files[0].bytes, 3_816_314_208);
    assert_eq!(flash.files[0].repo, "fxoz/pplx-decider-flash-v1.3-GGUF");
    assert!(!served_retrieval(entry("minilm-l6").unwrap()));
}

fn native_speech(e: &Entry) -> bool {
    e.kind == Kind::Speech && (e.id.ends_with("-q5") || e.id.ends_with("-int8"))
}

#[test]
fn speech_exports_follow_the_build_feature() {
    for id in [
        "whisper-turbo-q5",
        "whisper-large-v3-q5",
        "whisper-medium-q5",
        "whisper-small-q5",
        "parakeet-v3-int8",
        "qwen3-asr-int8",
    ] {
        assert_eq!(
            entry(id).is_some_and(native_speech),
            cfg!(feature = "local-models"),
            "{id}"
        );
    }
}

#[test]
fn every_weight_file_is_pinned_with_its_size_and_revision() {
    for e in CATALOG {
        let projector = e.llama.as_ref().and_then(|l| l.projector.as_ref());
        let mut weights_bytes = 0;
        for f in e.files.iter().chain(projector) {
            let weights =
                native_speech(e) || f.name.ends_with(".gguf") || f.name.ends_with(".safetensors");
            assert_eq!(weights, f.bytes > 0, "{} {}: size", e.id, f.name);
            assert_eq!(weights, f.sha256.is_some(), "{} {}: SHA-256", e.id, f.name);
            if weights && f.name != "mmproj.gguf" {
                weights_bytes += f.bytes;
            }
            // A full commit, or `main` for the pins made before R5.4.
            assert!(
                f.revision == "main"
                    || (f.revision.len() == 40
                        && f.revision.chars().all(|c| c.is_ascii_hexdigit())),
                "{} {}",
                e.id,
                f.revision
            );
        }
        // The listed size is the weights' (within 10%, for the older rounded ones).
        let listed = u64::from(e.size_mb) * 1_000_000;
        assert!(
            listed.abs_diff(weights_bytes) * 10 <= weights_bytes,
            "{}: {} MB listed, {} bytes",
            e.id,
            e.size_mb,
            weights_bytes
        );
        // The profile models are pinned to a commit, with the exact size.
        if e.llama.is_some() {
            assert!(e.files.iter().all(|f| f.revision != "main"), "{}", e.id);
            assert_eq!(
                u64::from(e.size_mb),
                weights_bytes.div_ceil(1_000_000),
                "{}",
                e.id
            );
        }
    }
    // R5.1's defaults are in the catalogue now (R5.2 D8), with their measured sizes.
    for (id, bytes) in [
        ("qwen3.5-4b", 2_740_937_888),
        ("qwen3.5-9b", 5_680_522_464),
        ("gemma-4-26b-a4b", 16_947_541_728),
    ] {
        assert!(offered(id), "{id}");
        assert_eq!(entry(id).unwrap().files[0].bytes, bytes, "{id}");
    }
}

#[test]
fn a_download_fetches_the_pinned_revision_and_equilibrado_brings_its_projector() {
    let e = entry("qwen3.5-4b").unwrap();
    let urls: Vec<String> = files_to_fetch(e, true).into_iter().map(file_url).collect();
    let base = "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/e87f176479d0855a907a41277aca2f8ee7a09523";
    if std::env::var("CORTEX_MODELS_URL").is_err() {
        assert_eq!(
            urls,
            [
                format!("{base}/Qwen3.5-4B-Q4_K_M.gguf"),
                format!("{base}/mmproj-F16.gguf"),
            ]
        );
    }
    let names: Vec<&str> = files_to_fetch(e, true).iter().map(|f| f.name).collect();
    assert_eq!(names, ["model.gguf", "mmproj.gguf"]);
    // Without vision (Rápido, or the Built-in models list), the model alone.
    assert_eq!(files_to_fetch(e, false).len(), 1);
    // A model without a projector asked for vision: still the model alone.
    assert_eq!(
        files_to_fetch(entry("minicpm5-15b-a2.5b").unwrap(), true).len(),
        1
    );
    // Equilibrado on an 8 GB computer is the 4B with its projector.
    let c = device::Candidate::of("qwen3.5-4b", Profile::Balanced).unwrap();
    assert!(c.vision);
    assert_eq!(c.size_mb(), 2_741 + 672);
}

#[test]
fn candle_is_never_the_fallback_for_the_profile_models() {
    let new = entry("qwen3.5-4b").unwrap();
    let old = entry("qwen2.5-0.5b").unwrap();
    assert!(chat_ready(new, true) && chat_ready(old, true));
    assert!(!chat_ready(new, false), "candle cannot load Qwen3.5");
    // Only a build with `local-models` has candle's chat engine (R8.7).
    assert_eq!(chat_ready(old, false), CANDLE_CHAT, "candle runs Qwen 2.5");
    assert!(!chat_ready(entry("whisper-tiny").unwrap(), true));
    // Downloaded with no llama-server here: only the older model is offered for chat.
    let dir = tempfile::tempdir().unwrap();
    for id in ["qwen3.5-4b", "qwen2.5-0.5b"] {
        std::fs::create_dir_all(dir.path().join(id)).unwrap();
        std::fs::write(dir.path().join(id).join(".complete"), b"").unwrap();
    }
    if runtime::locate(dir.path()).is_none() {
        let ids: Vec<String> = models(dir.path()).into_iter().map(|m| m.id).collect();
        let expected: &[&str] = if CANDLE_CHAT { &["qwen2.5-0.5b"] } else { &[] };
        assert_eq!(ids, expected);
    }
    // Equilibrado counts as downloaded only with its projector.
    assert!(installed_for(dir.path(), "qwen3.5-4b", false));
    assert!(!installed_for(dir.path(), "qwen3.5-4b", true));
    std::fs::write(dir.path().join("qwen3.5-4b").join("mmproj.gguf"), b"x").unwrap();
    assert!(installed_for(dir.path(), "qwen3.5-4b", true));
}

#[test]
fn candle_chat_and_minilm_follow_the_local_models_feature() {
    assert_eq!(CANDLE_CHAT, cfg!(feature = "local-models"));
    // MiniLM runs only on candle: offered and listed only with the feature.
    let minilm = entry("minilm-l6").unwrap();
    assert_eq!(built(minilm), CANDLE_CHAT);
    assert_eq!(offered("minilm-l6"), CANDLE_CHAT);
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        list(dir.path()).iter().any(|v| v.id == "minilm-l6"),
        CANDLE_CHAT
    );
    // Downloaded by a build with the feature, it stays out of a build without it.
    std::fs::create_dir_all(dir.path().join("minilm-l6")).unwrap();
    std::fs::write(dir.path().join("minilm-l6").join(".complete"), b"").unwrap();
    assert_eq!(
        list(dir.path()).iter().any(|v| v.id == "minilm-l6"),
        CANDLE_CHAT
    );
    // Everything else is in every build: chat models on llama-server, harrier and the reranker.
    for id in ["qwen2.5-0.5b", "qwen3.5-4b", HARRIER, QWEN3_RERANKER] {
        assert!(offered(id), "{id}");
    }
}

#[test]
fn whisper_is_in_every_build() {
    // Dictation is core (R8.7): every Whisper model is offered with or without `local-models`.
    let whispers: Vec<&str> = CATALOG
        .iter()
        .filter(|e| e.kind == Kind::Speech)
        .map(|e| e.id)
        .collect();
    assert!(whispers.contains(&"whisper-tiny"), "{whispers:?}");
    let dir = tempfile::tempdir().unwrap();
    for id in &whispers {
        assert!(offered(id) && built(entry(id).unwrap()), "{id}");
        assert!(list(dir.path()).iter().any(|v| v.id == *id), "{id}");
    }
    // Not downloaded: the engine is there and says what to do, rather than being missing.
    let err = transcribe(dir.path(), "whisper-tiny", &[0.0; 1_600], "", false).unwrap_err();
    assert!(err.to_string().contains("Download"), "{err}");
}
