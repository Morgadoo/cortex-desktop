#[test]
fn a_live_guess_says_a_repeated_phrase_once() {
    assert_eq!(
        collapse_repeats("Remind me Remind me Remind me Remind me"),
        "Remind me"
    );
    assert_eq!(
        collapse_repeats("Remind me to send, to send the report"),
        "Remind me to send, the report"
    );
    assert_eq!(
        collapse_repeats("Book a table for four"),
        "Book a table for four"
    );
    assert_eq!(collapse_repeats("Hello. hello"), "Hello.");
    assert_eq!(collapse_repeats(""), "");
}

use super::*;

#[test]
fn prompts_follow_each_models_format() {
    let msgs = vec![
        json!({"role": "system", "content": "Be brief."}),
        json!({"role": "user", "content": [{"type": "text", "text": "Hi"}]}),
        json!({"role": "assistant", "content": "Hello!"}),
        json!({"role": "tool", "content": "42"}),
        json!({"role": "user", "content": "Thanks"}),
    ];
    let t = turns(&msgs);
    assert_eq!(t[1], ("user".into(), "Hi".into()));
    assert_eq!(t[3], ("user".into(), "Tool result:\n42".into()));
    let chatml = render(Template::ChatMl, &t);
    assert!(chatml
        .starts_with("<|im_start|>system\nBe brief.<|im_end|>\n<|im_start|>user\nHi<|im_end|>"));
    assert!(chatml.ends_with("<|im_start|>assistant\n"));
    let llama = render(Template::Llama3, &t);
    assert!(llama.starts_with(
        "<|begin_of_text|><|start_header_id|>system<|end_header_id|>\n\nBe brief.<|eot_id|>"
    ));
    assert!(llama.ends_with("<|start_header_id|>assistant<|end_header_id|>\n\n"));
    let qwen3 = render(Template::Qwen3, &t);
    assert!(qwen3.starts_with("<|im_start|>system\nBe brief.<|im_end|>\n"));
    assert!(qwen3.ends_with("<|im_start|>assistant\n<think>\n\n</think>\n\n"));
}

#[test]
fn the_tokenizer_picks_the_chat_format() {
    let llama3 = |t: &str| t == "<|start_header_id|>";
    let chatml = |t: &str| t == "<|im_start|>";
    assert_eq!(template_for("llama", llama3), Template::Llama3);
    // SmolLM2: Llama's architecture, ChatML's tokens.
    assert_eq!(template_for("llama", chatml), Template::ChatMl);
    assert_eq!(template_for("qwen2", chatml), Template::ChatMl);
    assert_eq!(template_for("qwen3", chatml), Template::Qwen3);
}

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
    assert!(models(dir.path()).iter().any(|m| m.id == id));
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

/// With a model downloaded (`CORTEX_TEST_MODELS=<local data dir>`): a real answer and its speed.
/// `CORTEX_TEST_MODEL_ID` picks the model (Qwen 2.5 0.5B unless set).
#[test]
#[ignore]
fn a_downloaded_model_answers() {
    let Ok(dir) = std::env::var("CORTEX_TEST_MODELS") else {
        return;
    };
    let root = Path::new(&dir).join("models");
    let id = std::env::var("CORTEX_TEST_MODEL_ID").unwrap_or_else(|_| "qwen2.5-0.5b".into());
    let long_system = "You are a helpful assistant. ".repeat(
        std::env::var("CORTEX_TEST_SYSTEM_REPEAT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1),
    );
    let msgs = vec![
        json!({"role": "system", "content": long_system}),
        json!({"role": "user", "content": "What is the capital of Portugal? One sentence."}),
    ];
    // Loaded once first, so the timing is of answering.
    generate(
        &root,
        &id,
        &msgs[1..],
        &Params {
            temperature: Some(0.0),
            top_p: None,
            max_tokens: Some(1),
        },
        |_| true,
    )
    .unwrap();
    let started = std::time::Instant::now();
    let mut first: Option<std::time::Duration> = None;
    let mut text = String::new();
    let usage = generate(
        &root,
        &id,
        &msgs,
        &Params {
            temperature: Some(0.0),
            top_p: None,
            max_tokens: Some(40),
        },
        |p| {
            first.get_or_insert(started.elapsed());
            text.push_str(p);
            true
        },
    )
    .unwrap();
    eprintln!(
        "prompt {} tokens, answer {} tokens, first piece after {:?}, all in {:?}: {text}",
        usage.prompt,
        usage.completion,
        first,
        started.elapsed()
    );
    assert!(text.contains("Lisbon"), "{text}");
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
    let ids = std::env::var("CORTEX_FETCH_MODEL_IDS")
        .unwrap_or_else(|_| "qwen2.5-0.5b,minilm-l6,whisper-tiny".into());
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

#[test]
fn the_queue_has_a_limit_and_frees_places() {
    let held: Vec<Place> = (0..QUEUE_LIMIT).map_while(|_| Place::take()).collect();
    assert!(held.len() <= QUEUE_LIMIT);
    if held.len() == QUEUE_LIMIT {
        assert!(Place::take().is_none(), "full");
    }
    drop(held);
    assert!(Place::take().is_some());
}

/// With MiniLM downloaded (`CORTEX_TEST_MODELS`): similar sentences land close together.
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

/// With Qwen 0.5B downloaded (`CORTEX_TEST_MODELS`): requests waiting together are answered
/// together, correctly, with more tokens per second and a first word sooner for the requests
/// that would otherwise wait their turn.
#[test]
#[ignore]
fn waiting_requests_are_batched() {
    let Ok(dir) = std::env::var("CORTEX_TEST_MODELS") else {
        return;
    };
    let root = Path::new(&dir).join("models");
    let questions = [
        "Name the three primary colours, then describe each in one sentence.",
        "What is the capital of France? Then give two facts about it.",
        "Count from one to ten in words, separated by commas.",
        "Say hello in Portuguese, then explain when to use it.",
    ];
    // (answer, tokens, time to the first piece)
    let ask = |q: &str, since: std::time::Instant| {
        let msgs = vec![json!({"role": "user", "content": q})];
        let mut text = String::new();
        let mut first = None;
        let usage = generate(
            &root,
            "qwen2.5-0.5b",
            &msgs,
            &Params {
                temperature: Some(0.0),
                top_p: None,
                max_tokens: Some(64),
            },
            |p| {
                first.get_or_insert_with(|| since.elapsed());
                text.push_str(p);
                true
            },
        )
        .unwrap();
        (text, usage.completion, first.unwrap_or_default())
    };
    ask("Warm up.", std::time::Instant::now());
    let started = std::time::Instant::now();
    let alone: Vec<_> = questions.iter().map(|q| ask(q, started)).collect();
    let serial = started.elapsed();
    let started = std::time::Instant::now();
    let together: Vec<_> = std::thread::scope(|s| {
        let handles: Vec<_> = questions
            .iter()
            .map(|q| s.spawn(move || ask(q, started)))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let batched = started.elapsed();
    let rate = |rows: &[(String, usize, std::time::Duration)], took: std::time::Duration| {
        rows.iter().map(|r| r.1).sum::<usize>() as f64 / took.as_secs_f64()
    };
    let wait = |rows: &[(String, usize, std::time::Duration)]| {
        rows.iter().map(|r| r.2.as_secs_f64()).sum::<f64>() / rows.len() as f64
    };
    eprintln!(
        "one after another: {serial:?}, {:.1} tokens/s, first word after {:.2}s on average",
        rate(&alone, serial),
        wait(&alone)
    );
    eprintln!(
        "together:          {batched:?}, {:.1} tokens/s, first word after {:.2}s on average",
        rate(&together, batched),
        wait(&together)
    );
    for (a, b) in alone.iter().zip(&together) {
        eprintln!("alone:    {:?}\ntogether: {:?}", a.0, b.0);
    }
    let expect = [
        ["red", "blue"],
        ["Paris", "Paris"],
        ["three", "seven"],
        ["Olá", "Olá"],
    ];
    for ((text, _, _), words) in together.iter().zip(expect) {
        assert!(
            words.iter().all(|w| text.contains(w)),
            "a batched answer is right: {text}"
        );
    }
    assert!(
        wait(&together) < wait(&alone) * 0.8,
        "the first word comes sooner for requests that would wait"
    );
    assert!(
        rate(&together, batched) > rate(&alone, serial) * 0.85,
        "no slower overall"
    );
}

/// With Qwen 0.5B downloaded: padding is hidden from attention (which token pads makes no
/// difference) and a padded prompt picks the same next token as alone. The logits are not
/// bit-identical: the shifted positions change rounding, which quantization amplifies.
#[test]
#[ignore]
fn padding_is_neutral() {
    let Ok(dir) = std::env::var("CORTEX_TEST_MODELS") else {
        return;
    };
    let root = Path::new(&dir).join("models");
    let mut m = load(&root, "qwen2.5-0.5b").unwrap();
    let a = m
        .tokenizer
        .encode(
            "<|im_start|>user\nWhat is the capital of France?<|im_end|>\n<|im_start|>assistant\n",
            false,
        )
        .unwrap()
        .get_ids()
        .to_vec();
    let run = |m: &mut Loaded, ids: Vec<u32>, rows: usize, pads: &[usize]| {
        m.weights.clear();
        let width = ids.len() / rows;
        m.weights
            .forward(
                &Tensor::from_vec(ids, (rows, width), &Device::Cpu).unwrap(),
                0,
                pads,
            )
            .unwrap()
    };
    let alone = run(&mut m, a.clone(), 1, &[0]).get(0).unwrap();
    let best = |t: &Tensor| t.argmax(0).unwrap().to_scalar::<u32>().unwrap();
    for k in [1usize, 7] {
        let padded = |token: u32| {
            let mut ids = vec![token; k];
            ids.extend(&a);
            ids
        };
        let stop = m.stop[0];
        let one = run(&mut m, padded(stop), 1, &[k]).get(0).unwrap();
        let other = run(&mut m, padded(42), 1, &[k]).get(0).unwrap();
        let leak = (&one - &other)
            .unwrap()
            .abs()
            .unwrap()
            .max(0)
            .unwrap()
            .to_scalar::<f32>()
            .unwrap();
        assert_eq!(leak, 0.0, "padding is invisible");
        assert_eq!(best(&one), best(&alone), "same next token with {k} pads");
    }
}

#[test]
fn the_catalog_is_well_formed() {
    for e in CATALOG {
        // A retrieval model on llama-server, and a chat model only llama-server runs, need only
        // their GGUF, which holds the tokenizer.
        if served_retrieval(e) || e.llama.is_some() {
            assert_eq!(e.files.len(), 1, "{}", e.id);
        } else {
            assert!(
                e.files.iter().any(|f| f.name == "tokenizer.json"),
                "{}",
                e.id
            );
        }
        match e.kind {
            Kind::Chat | Kind::Reranker => {
                assert!(e.files.iter().any(|f| f.name == "model.gguf"))
            }
            Kind::Embedding if served_retrieval(e) => {}
            Kind::Speech | Kind::Embedding => assert!(
                e.files.iter().any(|f| f.name == "model.safetensors")
                    && e.files.iter().any(|f| f.name == "config.json")
            ),
        }
        // Every weight file is pinned by its SHA-256; a wrong download is refused.
        for f in e.files {
            let weights = f.name.ends_with(".gguf") || f.name.ends_with(".safetensors");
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
    assert!(!served_retrieval(entry("minilm-l6").unwrap()));
}

#[test]
fn every_weight_file_is_pinned_with_its_size_and_revision() {
    for e in CATALOG {
        let projector = e.llama.as_ref().and_then(|l| l.projector.as_ref());
        let mut weights_bytes = 0;
        for f in e.files.iter().chain(projector) {
            let weights = f.name.ends_with(".gguf") || f.name.ends_with(".safetensors");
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
    assert!(chat_ready(old, false), "candle runs Qwen 2.5");
    assert!(!chat_ready(entry("whisper-tiny").unwrap(), true));
    // Downloaded with no llama-server here: only the older model is offered for chat.
    let dir = tempfile::tempdir().unwrap();
    for id in ["qwen3.5-4b", "qwen2.5-0.5b"] {
        std::fs::create_dir_all(dir.path().join(id)).unwrap();
        std::fs::write(dir.path().join(id).join(".complete"), b"").unwrap();
    }
    if runtime::locate(dir.path()).is_none() {
        let ids: Vec<String> = models(dir.path()).into_iter().map(|m| m.id).collect();
        assert_eq!(ids, ["qwen2.5-0.5b"]);
    }
    // Equilibrado counts as downloaded only with its projector.
    assert!(installed_for(dir.path(), "qwen3.5-4b", false));
    assert!(!installed_for(dir.path(), "qwen3.5-4b", true));
    std::fs::write(dir.path().join("qwen3.5-4b").join("mmproj.gguf"), b"x").unwrap();
    assert!(installed_for(dir.path(), "qwen3.5-4b", true));
}
