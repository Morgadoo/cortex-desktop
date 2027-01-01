//! The rule with fake sizes, a fake card and fake loaders: no graphics card needed.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// A card of `total` MiB. Loaders put their model's size on it and unloaders take it off; a load
/// that does not fit fails as llama.cpp says it. `hidden` is memory another program took that
/// the reading does not show yet.
#[derive(Clone)]
struct Card {
    total: u64,
    hidden: u64,
    read: bool,
    used: Arc<Mutex<HashMap<Owner, u64>>>,
    unloaded: Arc<Mutex<Vec<Owner>>>,
}

impl Probe for Card {
    fn read(&self) -> Option<super::Card> {
        let used: u64 = self.used.lock().unwrap().values().sum();
        Some(super::Card {
            vram: self.read.then_some(Vram {
                total_mb: self.total,
                free_mb: self.total - used,
            }),
            device: Some("Vulkan0".into()),
        })
    }
}

impl Card {
    fn new(total: u64) -> Self {
        Card {
            total,
            hidden: 0,
            read: true,
            used: Arc::default(),
            unloaded: Arc::default(),
        }
    }

    fn manager(&self) -> GpuMemory {
        GpuMemory::new(Arc::new(self.clone()))
    }

    fn request(&self, owner: Owner, model: &str, mb: u64) -> Request {
        let card = self.clone();
        Request::new(owner, model, mb, move || {
            card.used.lock().unwrap().remove(&owner);
            card.unloaded.lock().unwrap().push(owner);
        })
    }

    /// What a server does when it starts: takes card memory, or fails when there is none.
    fn put(&self, owner: Owner, mb: u64, placement: Placement) -> Result<(), ChatError> {
        let mut used = self.used.lock().unwrap();
        used.remove(&owner);
        if placement == Placement::Cpu {
            return Ok(());
        }
        if used.values().sum::<u64>() + mb + self.hidden > self.total {
            return Err(ChatError::Invalid(
                "ggml_vulkan: vk::Device::allocateMemory: ErrorOutOfDeviceMemory".into(),
            ));
        }
        used.insert(owner, mb);
        Ok(())
    }

    async fn load(
        &self,
        gpu: &GpuMemory,
        owner: Owner,
        model: &str,
        mb: u64,
    ) -> Result<Placement, ChatError> {
        let loaded = gpu
            .load(self.request(owner, model, mb), |target| {
                let card = self.clone();
                async move { card.put(owner, mb, target.placement) }
            })
            .await?;
        Ok(loaded.placement)
    }

    fn on_card(&self) -> Vec<Owner> {
        let mut owners: Vec<Owner> = self.used.lock().unwrap().keys().copied().collect();
        owners.sort_by_key(|o| format!("{o:?}"));
        owners
    }

    fn unloaded(&self) -> Vec<Owner> {
        self.unloaded.lock().unwrap().clone()
    }
}

/// The owner's PC (report 05 §6.4): 3 789 MiB usable, Rápido 3.5 GB, voice's model 1.9 GB.
const RTX_500: u64 = 3_789;

#[tokio::test]
async fn two_models_that_do_not_fit_unload_the_first() {
    let card = Card::new(RTX_500);
    let gpu = card.manager();
    let chat = card.load(&gpu, Owner::Chat, "qwen3.5-4b", 3_500).await;
    assert_eq!(chat.unwrap(), Placement::Gpu);
    let voice = card.load(&gpu, Owner::Voice, "qwen3.5-2b", 1_900).await;
    assert_eq!(voice.unwrap(), Placement::Gpu);
    assert_eq!(card.unloaded(), [Owner::Chat]);
    assert_eq!(card.on_card(), [Owner::Voice]);
    assert_eq!(gpu.placement(Owner::Chat), None);
}

#[tokio::test]
async fn two_models_that_fit_share_the_card() {
    let card = Card::new(8_000);
    let gpu = card.manager();
    card.load(&gpu, Owner::Chat, "qwen3.5-4b", 3_500)
        .await
        .unwrap();
    let embedding = card.load(&gpu, Owner::Embedding, "harrier", 650).await;
    assert_eq!(embedding.unwrap(), Placement::Gpu);
    assert!(card.unloaded().is_empty());
    assert_eq!(card.on_card(), [Owner::Chat, Owner::Embedding]);
}

#[tokio::test]
async fn a_chat_turn_in_progress_is_never_unloaded() {
    let card = Card::new(RTX_500);
    let gpu = card.manager();
    card.load(&gpu, Owner::Chat, "qwen3.5-4b", 3_500)
        .await
        .unwrap();
    let turn = gpu.hold(Owner::Chat, "qwen3.5-4b").unwrap();
    assert_eq!(turn.notice, None);

    // Voice outranks chat, but not mid-answer: it goes to the processor.
    let voice = card.load(&gpu, Owner::Voice, "qwen3.5-2b", 1_900).await;
    assert_eq!(voice.unwrap(), Placement::Cpu);
    assert!(card.unloaded().is_empty());
    assert_eq!(card.on_card(), [Owner::Chat]);

    // Another chat asking for another built-in model is refused, not served by stopping this one.
    let other = card.load(&gpu, Owner::Chat, "qwen3.5-9b", 6_600).await;
    assert_eq!(other.unwrap_err().to_string(), BUSY);
    assert_eq!(
        gpu.placement(Owner::Chat),
        Some(("qwen3.5-4b".into(), Placement::Gpu))
    );

    // The turn over, voice takes the card.
    drop(turn);
    let voice = card.load(&gpu, Owner::Voice, "qwen3.5-2b", 1_900).await;
    assert_eq!(voice.unwrap(), Placement::Gpu);
    assert_eq!(card.unloaded(), [Owner::Chat]);
}

#[tokio::test]
async fn a_lower_rank_does_not_take_the_card_from_the_chat_model() {
    let card = Card::new(RTX_500);
    let gpu = card.manager();
    card.load(&gpu, Owner::Chat, "qwen3.5-4b", 3_500)
        .await
        .unwrap();
    for (owner, model) in [(Owner::Embedding, "harrier"), (Owner::Decisor, "laya")] {
        let placed = card.load(&gpu, owner, model, 650).await;
        assert_eq!(placed.unwrap(), Placement::Cpu, "{owner:?}");
    }
    assert!(card.unloaded().is_empty());
    assert_eq!(card.on_card(), [Owner::Chat]);
}

#[tokio::test]
async fn switching_profile_unloads_the_old_model_before_loading_the_new() {
    let card = Card::new(RTX_500);
    let gpu = card.manager();
    card.load(&gpu, Owner::Chat, "qwen3.5-4b", 3_500)
        .await
        .unwrap();
    // The same model again (the next turn) is kept.
    card.load(&gpu, Owner::Chat, "qwen3.5-4b", 3_500)
        .await
        .unwrap();
    assert!(card.unloaded().is_empty());
    // Another profile's model: the old one leaves the card before the new one loads.
    let balanced = card.load(&gpu, Owner::Chat, "qwen3.5-9b", 3_000).await;
    assert_eq!(balanced.unwrap(), Placement::Gpu);
    assert_eq!(card.unloaded(), [Owner::Chat]);
    assert_eq!(
        gpu.placement(Owner::Chat),
        Some(("qwen3.5-9b".into(), Placement::Gpu))
    );
}

#[tokio::test]
async fn without_a_reading_one_owner_holds_the_card() {
    let mut card = Card::new(100_000);
    card.read = false;
    let gpu = card.manager();
    card.load(&gpu, Owner::Embedding, "harrier", 100)
        .await
        .unwrap();
    let decisor = card.load(&gpu, Owner::Decisor, "laya", 100).await;
    assert_eq!(decisor.unwrap(), Placement::Gpu);
    assert_eq!(card.unloaded(), [Owner::Embedding]);
    // A chat turn pins the chat model: the Decisor cannot unload it, so it runs on the processor.
    card.load(&gpu, Owner::Chat, "qwen3.5-4b", 3_500)
        .await
        .unwrap();
    let _turn = gpu.hold(Owner::Chat, "qwen3.5-4b").unwrap();
    let decisor = card.load(&gpu, Owner::Decisor, "laya", 100).await;
    assert_eq!(decisor.unwrap(), Placement::Cpu);
    assert_eq!(card.on_card(), [Owner::Chat]);
}

#[tokio::test]
async fn concurrent_requests_are_taken_one_at_a_time() {
    let card = Card::new(RTX_500);
    let gpu = card.manager();
    let loading = Arc::new(AtomicUsize::new(0));
    let most = Arc::new(AtomicUsize::new(0));
    let load = |owner: Owner, model: &'static str, mb: u64| {
        let (card, gpu, loading, most) = (card.clone(), &gpu, loading.clone(), most.clone());
        async move {
            gpu.load(card.request(owner, model, mb), |placement| {
                let (card, loading, most) = (card.clone(), loading.clone(), most.clone());
                async move {
                    let now = loading.fetch_add(1, Ordering::SeqCst) + 1;
                    most.fetch_max(now, Ordering::SeqCst);
                    // A server takes a while to load: plenty of time for another to slip in.
                    tokio::time::sleep(Duration::from_millis(30)).await;
                    let put = card.put(owner, mb, placement.placement);
                    loading.fetch_sub(1, Ordering::SeqCst);
                    put
                }
            })
            .await
        }
    };
    let (chat, voice, speech) = tokio::join!(
        load(Owner::Chat, "qwen3.5-4b", 3_500),
        load(Owner::Voice, "qwen3.5-2b", 1_900),
        load(Owner::Speech, "nemotron", 750),
    );
    assert_eq!(most.load(Ordering::SeqCst), 1, "two loads ran at once");
    // None ran out of memory: each counted what the one before it had loaded.
    for loaded in [chat, voice, speech] {
        assert!(loaded.is_ok());
    }
    let used: u64 = card.used.lock().unwrap().values().sum();
    assert!(used <= RTX_500, "{used} MiB on a {RTX_500} MiB card");
}

#[tokio::test]
async fn out_of_card_memory_falls_back_to_the_processor_and_says_so_once() {
    let mut card = Card::new(RTX_500);
    // Another program took memory after the reading.
    card.hidden = 1_000;
    let gpu = card.manager();
    let chat = card.load(&gpu, Owner::Chat, "qwen3.5-4b", 3_500).await;
    assert_eq!(chat.unwrap(), Placement::Cpu);
    assert_eq!(
        gpu.placement(Owner::Chat),
        Some(("qwen3.5-4b".into(), Placement::Cpu))
    );
    assert_eq!(
        gpu.hold(Owner::Chat, "qwen3.5-4b").unwrap().notice,
        Some(NO_ROOM)
    );
    // The next turn: tried on the card again, still no room, and not said again.
    card.load(&gpu, Owner::Chat, "qwen3.5-4b", 3_500)
        .await
        .unwrap();
    assert_eq!(gpu.hold(Owner::Chat, "qwen3.5-4b").unwrap().notice, None);
    // Room again: back on the card.
    card.hidden = 0;
    let back = card.load(&gpu, Owner::Chat, "qwen3.5-4b", 3_500).await;
    assert_eq!(back.unwrap(), Placement::Gpu);
}

#[tokio::test]
async fn a_failure_that_is_not_memory_is_the_error_and_frees_the_slot() {
    let card = Card::new(RTX_500);
    let gpu = card.manager();
    let calls = AtomicUsize::new(0);
    let failed = gpu
        .load(card.request(Owner::Chat, "broken", 500), |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            async { Err::<(), _>(ChatError::Invalid("cannot load the model".into())) }
        })
        .await;
    assert_eq!(failed.unwrap_err().to_string(), "cannot load the model");
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "not retried on the processor"
    );
    assert_eq!(gpu.placement(Owner::Chat), None);
    assert!(gpu.hold(Owner::Chat, "broken").is_none());
}

#[tokio::test]
async fn a_released_model_counts_no_more() {
    let card = Card::new(RTX_500);
    let gpu = card.manager();
    card.load(&gpu, Owner::Voice, "qwen3.5-2b", 1_900)
        .await
        .unwrap();
    let _busy = gpu.pin(Owner::Voice);
    gpu.release(Owner::Voice);
    card.used.lock().unwrap().clear();
    let chat = card.load(&gpu, Owner::Chat, "qwen3.5-4b", 3_000).await;
    assert_eq!(chat.unwrap(), Placement::Gpu);
}

fn holder(model: &str, mb: u64, since: u64) -> Holder {
    Holder {
        model: model.into(),
        vram_mb: mb,
        placement: Placement::Gpu,
        unload: Arc::new(|| {}),
        since,
        notice: false,
        reserved_until: None,
    }
}

#[test]
fn the_lowest_rank_and_then_the_oldest_go_first_and_no_more_than_needed() {
    let mut table = Table::default();
    table.holders.insert(Owner::Decisor, holder("laya", 500, 1));
    table
        .holders
        .insert(Owner::Reranker, holder("reranker", 650, 3));
    table
        .holders
        .insert(Owner::Embedding, holder("harrier", 650, 2));
    let card = Some(Vram {
        total_mb: 4_000,
        free_mb: 2_200,
    });
    assert_eq!(
        plan(&table, Owner::Chat, "qwen3.5-4b", 2_300, card),
        Plan::Load {
            placement: Placement::Gpu,
            evict: vec![Owner::Embedding]
        }
    );
    assert_eq!(
        plan(&table, Owner::Chat, "qwen3.5-4b", 2_900, card),
        Plan::Load {
            placement: Placement::Gpu,
            evict: vec![Owner::Embedding, Owner::Reranker]
        }
    ); // Larger than the card (Equilibrado on 4 GB): the card to itself, partly (`--fit`).
    assert_eq!(
        plan(&table, Owner::Chat, "qwen3.5-9b", 6_600, card),
        Plan::Load {
            placement: Placement::Gpu,
            evict: vec![Owner::Embedding, Owner::Reranker, Owner::Decisor]
        }
    );
}

#[test]
fn out_of_memory_is_told_apart_from_other_failures() {
    for text in [
        "ggml_vulkan: vk::Device::allocateMemory: ErrorOutOfDeviceMemory",
        "CUDA error: out of memory",
        "llama_model_load: failed to allocate buffer",
        "ggml_metal: unable to allocate the buffer",
    ] {
        assert!(out_of_memory(text), "{text}");
    }
    assert!(!out_of_memory("error loading model: unknown architecture"));
    assert!(!out_of_memory("The local model server stopped."));
}

#[test]
fn a_chat_model_is_estimated_above_its_weights() {
    // Rápido: 2.74 GB of weights measured at 3.5 GB with an 8K context.
    assert!(chat_estimate_mb(2_740, 0) > 3_500);
    assert_eq!(chat_estimate_mb(1_000, 670), 1_000 + 250 + 512 + 670);
}

#[test]
fn the_window_carries_the_sentences_to_translate_them() {
    let page = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../webview/pages/app/chat/transcript.ts"
    ))
    .unwrap();
    for sentence in [NO_ROOM, BUSY] {
        assert!(page.contains(&format!("'{sentence}'")), "{sentence}");
    }
}

#[test]
fn a_turn_finds_the_built_in_model_by_the_id_it_was_connected_with() {
    // `turn_hold` matches the chat slot against the connected model's id.
    let settings = crate::chat::providers::ProviderSettings {
        enabled: true,
        base_url: Some("http://127.0.0.1:9/v1".into()),
        ..Default::default()
    };
    let model = crate::chat::providers::connect(
        "llamacpp/qwen2.5-0.5b",
        &settings,
        crate::chat::egress::Key::new("k", "http://127.0.0.1:9/v1"),
        crate::chat::egress::only_here(),
    )
    .unwrap();
    assert_eq!(model.id(), Some("qwen2.5-0.5b"));
}

#[tokio::test]
async fn a_model_connected_for_a_turn_waits_for_its_pin() {
    let card = Card::new(RTX_500);
    let gpu = card.manager();
    let request = card
        .request(Owner::Chat, "qwen3.5-4b", 3_500)
        .reserved_for(Duration::from_secs(30));
    let chat = card.clone();
    gpu.load(request, |t| {
        let chat = chat.clone();
        async move { chat.put(Owner::Chat, 3_500, t.placement) }
    })
    .await
    .unwrap();
    // Between the connection and the turn's pin, voice does not take the card.
    let voice = card.load(&gpu, Owner::Voice, "qwen3.5-2b", 1_900).await;
    assert_eq!(voice.unwrap(), Placement::Cpu);
    // The turn pins it, ends, and the reservation is gone with the pin.
    drop(gpu.hold(Owner::Chat, "qwen3.5-4b").unwrap());
    let voice = card.load(&gpu, Owner::Voice, "qwen3.5-2b", 1_900).await;
    assert_eq!(voice.unwrap(), Placement::Gpu);
    assert_eq!(card.unloaded(), [Owner::Chat]);
}

#[tokio::test]
async fn search_models_on_the_processor_never_take_the_card() {
    // No reading, where any card request would clear the card: still nothing moves.
    let mut card = Card::new(RTX_500);
    card.read = false;
    let gpu = card.manager();
    card.load(&gpu, Owner::Chat, "qwen3.5-4b", 3_500)
        .await
        .unwrap();
    for (owner, model) in [
        (Owner::Embedding, "harrier"),
        (Owner::Reranker, "qwen3-reranker"),
    ] {
        let loaded = gpu
            .load(card.request(owner, model, 650).on(Wanted::Processor), |p| {
                let card = card.clone();
                async move { card.put(owner, 650, p.placement) }
            })
            .await
            .unwrap();
        assert_eq!(loaded.placement, Placement::Cpu);
        assert_eq!(gpu.placement(owner), Some((model.into(), Placement::Cpu)));
    }
    assert!(card.unloaded().is_empty(), "{:?}", card.unloaded());
    assert_eq!(card.on_card(), [Owner::Chat]);
    // Registered, so a chat model of any size may still take the whole card.
    card.load(&gpu, Owner::Chat, "qwen3.5-9b", 3_700)
        .await
        .unwrap();
    assert!(!card.unloaded().contains(&Owner::Embedding));
    // A new search model replaces only its own owner's.
    gpu.load(
        card.request(Owner::Embedding, "minilm", 0)
            .on(Wanted::Processor),
        |_| async { Ok(()) },
    )
    .await
    .unwrap();
    assert_eq!(card.unloaded(), [Owner::Chat, Owner::Embedding]);
    assert!(gpu
        .hold(Owner::Embedding, "minilm")
        .unwrap()
        .notice
        .is_none());
}

/// The models run on the processor (R5.3's "Automático" or the person's choice).
struct OnProcessor;

impl Probe for OnProcessor {
    fn read(&self) -> Option<super::Card> {
        None
    }
}

#[tokio::test]
async fn with_the_processor_in_use_nothing_goes_on_the_card_or_leaves_it() {
    let card = Card::new(RTX_500);
    let gpu = card.manager();
    card.load(&gpu, Owner::Decisor, "laya", 500).await.unwrap();
    let on_cpu = GpuMemory::new(Arc::new(OnProcessor));
    let target = on_cpu
        .load(
            card.request(Owner::Chat, "qwen3.5-4b", 3_500),
            |t| async move { Ok::<_, ChatError>(t) },
        )
        .await
        .unwrap();
    assert_eq!(target.value, Target::from(Placement::Cpu));
    assert!(card.unloaded().is_empty());
    // Chosen, not short of room: the turn says nothing about the card.
    assert_eq!(on_cpu.hold(Owner::Chat, "qwen3.5-4b").unwrap().notice, None);
}

#[tokio::test]
async fn the_card_goes_to_the_loader_by_llama_servers_name() {
    let card = Card::new(RTX_500);
    let gpu = card.manager();
    let loaded = gpu
        .load(
            card.request(Owner::Chat, "qwen3.5-4b", 3_500),
            |t| async move { Ok::<_, ChatError>(t) },
        )
        .await
        .unwrap();
    assert_eq!(loaded.value.device.as_deref(), Some("Vulkan0"));
    // The startup test asks for one device; a chat answering keeps the card from it.
    let _turn = gpu.hold(Owner::Chat, "qwen3.5-4b").unwrap();
    let test = gpu
        .load(
            card.request(Owner::Chat, "qwen2.5-0.5b", 900)
                .on(Wanted::Card(super::Card {
                    vram: None,
                    device: Some("Vulkan1".into()),
                })),
            |t| async move { Ok::<_, ChatError>(t) },
        )
        .await;
    assert_eq!(test.unwrap_err().to_string(), BUSY);
    drop(_turn);
    let test = gpu
        .load(
            card.request(Owner::Chat, "qwen2.5-0.5b", 900)
                .on(Wanted::Card(super::Card {
                    vram: None,
                    device: Some("Vulkan1".into()),
                })),
            |t| async move { Ok::<_, ChatError>(t) },
        )
        .await
        .unwrap();
    assert_eq!(test.value.device.as_deref(), Some("Vulkan1"));
    let cpu = gpu
        .load(
            card.request(Owner::Chat, "qwen2.5-0.5b", 900)
                .on(Wanted::Processor),
            |t| async move { Ok::<_, ChatError>(t) },
        )
        .await
        .unwrap();
    assert_eq!(cpu.value, Target::from(Placement::Cpu));
}

#[tokio::test]
async fn speech_decode_pin_defers_voice_eviction() {
    let card = Card::new(RTX_500);
    let gpu = card.manager();
    card.load(&gpu, Owner::Speech, "speech", 3500)
        .await
        .unwrap();
    let pin = gpu.pin(Owner::Speech);
    assert_eq!(
        card.load(&gpu, Owner::Voice, "voice", 1900).await.unwrap(),
        Placement::Cpu
    );
    assert!(card.unloaded().is_empty());
    drop(pin);
    assert_eq!(
        card.load(&gpu, Owner::Voice, "voice", 1900).await.unwrap(),
        Placement::Gpu
    );
    assert_eq!(card.unloaded(), [Owner::Speech]);
}
