//! The graphics card's memory, one owner at a time (report 05 §6.4, decision C5). Every part of
//! the app that loads a local model (the chat model, embeddings, the reranker, the Decisor,
//! voice) asks here first. Requests are taken one at a time; before a model goes on the card,
//! the models it would not fit beside are unloaded, never one in use and never one of a higher
//! rank; when the card has no room, the model runs on the processor and the person is told.
//!
//! ```ignore
//! let gpu = crate::chat::local_models::gpu();
//! let request = gpu::Request::new(gpu::Owner::Decisor, "laya", 900, move || server.stop());
//! let loaded = gpu.load(request, |target| start_server(target)).await?;
//! let _busy = gpu.pin(gpu::Owner::Decisor); // while deciding: never unloaded meanwhile
//! ```

use crate::chat::error::ChatError;
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex};

/// Card memory left free beside the models: the low end of llama.cpp's `--fit-target` range, so
/// the desktop and a model's growing buffers keep some room.
const MARGIN_MB: u64 = 512;

/// Shown in the conversation when a model runs on the processor because the card had no room.
/// The window translates it: `BACKEND_NOTICES` in `webview/pages/app/chat/transcript.ts`.
pub(crate) const NO_ROOM: &str = "The graphics card has no room for this model now, so it runs on the processor and answers more slowly.";

/// The error when a chat asks for a different built-in model while another chat is answering.
pub(crate) const BUSY: &str = "Another chat is still answering with a different model on this computer. Try again when it finishes.";

/// Who puts a model on the card. Each has one slot: asking for another model replaces its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(dead_code, reason = "R5.7 and R7 load their models as these owners")]
pub(crate) enum Owner {
    /// The built-in chat model (`llama-server`, R5.2).
    Chat,
    /// Embeddings for search (R5.6).
    Embedding,
    /// The reranker for search (R5.6).
    Reranker,
    /// The Decisor's small model, Laya (R5.7).
    Decisor,
    /// Speech to text in voice mode (R7).
    Speech,
    /// The fast conversation model of voice mode (R7).
    Voice,
}

impl Owner {
    /// Who may unload whom: a model is unloaded only for one of the same rank or higher.
    fn rank(self) -> u8 {
        match self {
            // Report 05 §6.4 runs them on the processor beside a chat model.
            Owner::Embedding | Owner::Reranker => 0,
            Owner::Decisor => 1,
            Owner::Chat => 2,
            // Voice mode takes the card; text answers meanwhile run on the processor (C5).
            Owner::Speech | Owner::Voice => 3,
        }
    }
}

/// Where a model is loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placement {
    /// On the graphics card, as much of it as fits, when this computer has one.
    Gpu,
    /// On the processor only (`llama-server --device none`).
    Cpu,
}

/// The card's memory, in MiB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Vram {
    pub total_mb: u64,
    pub free_mb: u64,
}

/// The card the models go on: its memory when this computer says (not for integrated cards or
/// Apple Silicon), and the name the bundled `llama-server` gives it (`--device`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Card {
    pub vram: Option<Vram>,
    pub device: Option<String>,
}

/// Reads the card in use; `None` when the models run on the processor (no card the runtime can
/// use, or the person chose the processor). The app's is `device::InUse` (R5.3).
pub(crate) trait Probe: Send + Sync {
    fn read(&self) -> Option<Card>;
}

/// Where a loader puts its model: the placement and, on a card, which one by `llama-server`'s
/// name (`None`: its own choice).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    pub placement: Placement,
    pub device: Option<String>,
}

impl From<Placement> for Target {
    fn from(placement: Placement) -> Self {
        Target {
            placement,
            device: None,
        }
    }
}

/// Which device a request is for: the one in use, or one the startup test measures.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Wanted {
    #[default]
    InUse,
    Processor,
    Card(Card),
}

/// Stops an owner's model at once.
pub(crate) type Unload = Arc<dyn Fn() + Send + Sync>;

/// A model to load: whose, which, its estimated card memory, and how to unload it.
pub(crate) struct Request {
    pub owner: Owner,
    pub model: String,
    pub vram_mb: u64,
    pub unload: Unload,
    /// How long after it is ready the model stays put unless pinned meanwhile: the time for the
    /// turn that asked for it to take its pin (see [`Request::reserved_for`]).
    pub reserve: std::time::Duration,
    /// The device: the one in use, or one asked for (see [`Request::on`]). `Wanted::Processor`
    /// is asked by its owner, not for lack of room: never placed on the card and never unloads
    /// another owner's model.
    pub wanted: Wanted,
}

impl Request {
    pub(crate) fn new(
        owner: Owner,
        model: &str,
        vram_mb: u64,
        unload: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Request {
            owner,
            model: model.to_string(),
            vram_mb,
            unload: Arc::new(unload),
            reserve: std::time::Duration::ZERO,
            wanted: Wanted::InUse,
        }
    }

    /// For one device instead of the one in use. `Wanted::Processor`: the search models (report
    /// 05 §6.4), registered so the manager knows every local model without taking the card from
    /// anyone, and the startup test measuring the processor. `Wanted::Card`: the startup test
    /// measuring one card, which still waits for the card like any load, so it never takes it
    /// from an answering chat.
    pub(crate) fn on(mut self, wanted: Wanted) -> Self {
        if wanted == Wanted::Processor {
            self.vram_mb = 0;
        }
        self.wanted = wanted;
        self
    }

    /// Kept from other owners for `reserve` after it is ready, or until a pin takes over: a chat
    /// model connected for a turn is not unloaded before the turn pins it.
    pub(crate) fn reserved_for(mut self, reserve: std::time::Duration) -> Self {
        self.reserve = reserve;
        self
    }
}

/// What the loader gave back, and where the model ended up.
#[derive(Debug)]
pub(crate) struct Loaded<T> {
    pub value: T,
    pub placement: Placement,
}

/// A model loaded through the manager.
struct Holder {
    model: String,
    vram_mb: u64,
    placement: Placement,
    unload: Unload,
    /// Load order: among models of one rank, the oldest goes first.
    since: u64,
    /// It went to the processor for lack of room, and no turn has said so yet.
    notice: bool,
    /// Not unloaded for another owner until then (the request's `reserve`).
    reserved_until: Option<std::time::Instant>,
}

#[derive(Default)]
struct Table {
    holders: HashMap<Owner, Holder>,
    pins: HashMap<Owner, usize>,
    loads: u64,
}

impl Table {
    fn pinned(&self, owner: Owner) -> bool {
        self.pins.get(&owner).is_some_and(|n| *n > 0)
    }

    /// Pinned, or reserved for the turn that is about to pin it.
    fn kept(&self, owner: Owner) -> bool {
        self.pinned(owner)
            || self.holders.get(&owner).is_some_and(|h| {
                h.reserved_until
                    .is_some_and(|t| t > std::time::Instant::now())
            })
    }
}

/// What to do with a request.
#[derive(Debug, PartialEq)]
enum Plan {
    /// Unload these, then load there.
    Load {
        placement: Placement,
        evict: Vec<Owner>,
    },
    /// The owner's own model is in use and another was asked for.
    Busy,
}

/// The rule (design D3): keep the owner's model if it is already on the card; never touch a
/// pinned one; share when it fits; else unload the movable models, lowest rank and oldest
/// first, until it fits; else alone on the card if everything else may go; else the processor.
fn plan(table: &Table, owner: Owner, model: &str, vram_mb: u64, card: Option<Vram>) -> Plan {
    let own = table.holders.get(&owner);
    let mut evict = Vec::new();
    match own {
        Some(h) if h.model == model && h.placement == Placement::Gpu => {
            return Plan::Load {
                placement: Placement::Gpu,
                evict,
            }
        }
        Some(h) if h.model != model => {
            if table.pinned(owner) {
                return Plan::Busy;
            }
            evict.push(owner);
        }
        _ => {}
    }
    // The owner's model being replaced gives its memory back.
    let freed = own
        .filter(|h| h.placement == Placement::Gpu)
        .map_or(0, |h| h.vram_mb);
    let mut others: Vec<(Owner, &Holder)> = table
        .holders
        .iter()
        .filter(|(o, h)| **o != owner && h.placement == Placement::Gpu)
        .map(|(o, h)| (*o, h))
        .collect();
    others.sort_by_key(|(o, h)| (o.rank(), h.since));
    let movable = |o: Owner| !table.kept(o) && o.rank() <= owner.rank();
    let all_movable = others.iter().all(|(o, _)| movable(*o));
    let alone = |mut evict: Vec<Owner>| {
        evict.extend(others.iter().map(|(o, _)| *o));
        Plan::Load {
            placement: Placement::Gpu,
            evict,
        }
    };
    let processor = |evict| Plan::Load {
        placement: Placement::Cpu,
        evict,
    };
    // No reading: nothing shares the card.
    let Some(card) = card else {
        return if all_movable {
            alone(evict)
        } else {
            processor(evict)
        };
    };
    let need = vram_mb + MARGIN_MB;
    let mut free = card.free_mb + freed;
    let mut extra = Vec::new();
    for (o, h) in others.iter().filter(|(o, _)| movable(*o)) {
        if free >= need {
            break;
        }
        free += h.vram_mb;
        extra.push(*o);
    }
    if free >= need {
        evict.extend(extra);
        Plan::Load {
            placement: Placement::Gpu,
            evict,
        }
    } else if all_movable {
        // Larger than the card: it runs partly on it (`--fit`), with the card to itself.
        alone(evict)
    } else {
        processor(evict)
    }
}

/// A request for the processor: only the owner's own other model is replaced, and not while
/// it is in use.
fn on_processor(table: &Table, owner: Owner, model: &str) -> Plan {
    let mut evict = Vec::new();
    if table.holders.get(&owner).is_some_and(|h| h.model != model) {
        if table.pinned(owner) {
            return Plan::Busy;
        }
        evict.push(owner);
    }
    Plan::Load {
        placement: Placement::Cpu,
        evict,
    }
}

/// The manager. One per app, in `LocalModels`; the tests make their own with a fake probe.
pub(crate) struct GpuMemory {
    /// Held from the decision to the end of the load, so two loads never count the same free
    /// memory.
    order: tokio::sync::Mutex<()>,
    table: Arc<Mutex<Table>>,
    probe: Arc<dyn Probe>,
}

impl Default for GpuMemory {
    fn default() -> Self {
        GpuMemory::new(Arc::new(super::device::InUse))
    }
}

/// While it lives, the owner's model is not unloaded.
pub(crate) struct Pin {
    owner: Owner,
    table: Arc<Mutex<Table>>,
}

impl Drop for Pin {
    fn drop(&mut self) {
        if let Ok(mut t) = self.table.lock() {
            if let Some(n) = t.pins.get_mut(&self.owner) {
                *n = n.saturating_sub(1);
            }
        }
    }
}

/// What a chat turn keeps while it runs: the pin, and the notice to show once.
pub(crate) struct Hold {
    _pin: Pin,
    pub notice: Option<&'static str>,
}

impl GpuMemory {
    pub(crate) fn new(probe: Arc<dyn Probe>) -> Self {
        GpuMemory {
            order: tokio::sync::Mutex::new(()),
            table: Arc::new(Mutex::new(Table::default())),
            probe,
        }
    }

    fn table(&self) -> std::sync::MutexGuard<'_, Table> {
        // A panic while holding it leaves plain data, still usable.
        self.table.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Loads `request`'s model with `loader`, which must honour the placement it is given: decides
    /// where, unloads who must go, runs the loader, and when the card runs out of memory runs it
    /// again on the processor. Requests wait for one another.
    pub(crate) async fn load<T, F, Fut>(
        &self,
        request: Request,
        mut loader: F,
    ) -> Result<Loaded<T>, ChatError>
    where
        F: FnMut(Target) -> Fut,
        Fut: Future<Output = Result<T, ChatError>>,
    {
        let _one = self.order.lock().await;
        let Request {
            owner,
            model,
            vram_mb,
            unload,
            reserve,
            wanted,
        } = request;
        let card = match wanted {
            Wanted::InUse => {
                let probe = self.probe.clone();
                // Detection runs `nvidia-smi` and `llama-server --list-devices`: off the async
                // threads.
                tokio::task::spawn_blocking(move || probe.read())
                    .await
                    .unwrap_or_default()
            }
            Wanted::Processor => None,
            Wanted::Card(card) => Some(card),
        };
        let device = card.as_ref().and_then(|c| c.device.clone());
        // The processor in use is a choice, not a card short of room: nothing to tell.
        let chosen_processor = card.is_none();
        // Decided, taken off the table and put on it in one go, so a turn's pin cannot slip in
        // between; the models leaving are stopped after, outside the lock.
        let (placement, gone, before) = {
            let mut t = self.table();
            let before = t
                .holders
                .get(&owner)
                .filter(|h| h.model == model)
                .map(|h| (h.placement, h.since, h.notice));
            let decided = match &card {
                // On the processor, chosen: only the owner's own other model makes way.
                None => on_processor(&t, owner, &model),
                Some(c) => plan(&t, owner, &model, vram_mb, c.vram),
            };
            let Plan::Load { placement, evict } = decided else {
                return Err(ChatError::Invalid(BUSY.into()));
            };
            // A search model asks at every search: said when it changes, not each time.
            let same = before.is_some_and(|(p, _, _)| p == placement);
            if !(chosen_processor && same) {
                log::info!(
                    "graphics card: {owner:?} {model} ({vram_mb} MiB) on {placement:?}, unloading {evict:?}, card {card:?}"
                );
            }
            let gone: Vec<(Owner, Unload)> = evict
                .iter()
                .filter_map(|o| t.holders.remove(o).map(|h| (*o, h.unload)))
                .collect();
            t.loads += 1;
            let since = before.map_or(t.loads, |(_, since, _)| since);
            let notice = before.is_some_and(|(_, _, n)| n);
            let holder = Holder {
                model: model.clone(),
                vram_mb,
                placement,
                unload,
                since,
                notice,
                reserved_until: None,
            };
            t.holders.insert(owner, holder);
            (placement, gone, before)
        };
        for (owner, unload) in gone {
            log::info!("graphics card: unloading the {owner:?} model");
            unload();
        }
        let target = Target {
            placement,
            device: device.filter(|_| placement == Placement::Gpu),
        };
        let result = match loader(target).await {
            Err(e) if placement == Placement::Gpu && out_of_memory(&e.to_string()) => {
                log::warn!("{model} ran out of graphics card memory; loading it on the processor");
                self.set_placement(owner, Placement::Cpu);
                loader(Placement::Cpu.into())
                    .await
                    .map(|v| (v, Placement::Cpu))
            }
            other => other.map(|v| (v, placement)),
        };
        let mut t = self.table();
        match result {
            Ok((value, placed)) => {
                if let Some(h) = t.holders.get_mut(&owner) {
                    // Said once per move to the processor, not at every turn on it.
                    let moved = before.is_none_or(|(p, _, _)| p != Placement::Cpu);
                    h.notice |= placed == Placement::Cpu && moved && !chosen_processor;
                    h.placement = placed;
                    h.reserved_until =
                        (!reserve.is_zero()).then(|| std::time::Instant::now() + reserve);
                }
                Ok(Loaded {
                    value,
                    placement: placed,
                })
            }
            Err(e) => {
                t.holders.remove(&owner);
                Err(e)
            }
        }
    }

    fn set_placement(&self, owner: Owner, placement: Placement) {
        if let Some(h) = self.table().holders.get_mut(&owner) {
            h.placement = placement;
        }
    }

    /// Whether something is using the owner's model.
    pub(crate) fn pinned(&self, owner: Owner) -> bool {
        self.table().pinned(owner)
    }

    /// Whether a chat model can load without another leaving: none is loaded, and the card is
    /// free of the app's other models.
    pub(crate) fn idle(&self) -> bool {
        let t = self.table();
        t.holders
            .iter()
            .all(|(o, h)| *o != Owner::Chat && h.placement == Placement::Cpu)
    }

    /// Keeps the owner's model loaded while the pin lives.
    pub(crate) fn pin(&self, owner: Owner) -> Pin {
        *self.table().pins.entry(owner).or_default() += 1;
        Pin {
            owner,
            table: self.table.clone(),
        }
    }

    /// The owner stopped its model by itself (it was deleted, or its server ended).
    pub(crate) fn release(&self, owner: Owner) {
        self.table().holders.remove(&owner);
    }

    /// A pin on the owner's slot if it holds `model`, with the notice it has not shown yet.
    pub(crate) fn hold(&self, owner: Owner, model: &str) -> Option<Hold> {
        let notice = {
            let mut t = self.table();
            let h = t.holders.get_mut(&owner).filter(|h| h.model == model)?;
            // The pin takes over from the reservation.
            h.reserved_until = None;
            std::mem::take(&mut h.notice).then_some(NO_ROOM)
        };
        Some(Hold {
            _pin: self.pin(owner),
            notice,
        })
    }

    /// Where the owner's model is, if it has one loaded.
    #[cfg(test)]
    pub(crate) fn placement(&self, owner: Owner) -> Option<(String, Placement)> {
        self.table()
            .holders
            .get(&owner)
            .map(|h| (h.model.clone(), h.placement))
    }
}

/// Whether a load's error says the card ran out of memory (llama.cpp's CUDA, Vulkan and Metal
/// back ends word it differently).
pub(crate) fn out_of_memory(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    [
        "out of memory",
        "outofdevicememory",
        "failed to allocate",
        "unable to allocate",
        "insufficient memory",
    ]
    .iter()
    .any(|sign| text.contains(sign))
}

/// The card memory a chat model needs: its weights, a 32K context and buffers, and its image
/// projector. Errs high (report 05 §6.4 measured 3.5 GB for Rápido's 2.74 GB of weights at 8K),
/// which only makes sharing rarer; R5.4 brings measured sizes.
pub(crate) fn chat_estimate_mb(size_mb: u32, projector_mb: u64) -> u64 {
    let size = u64::from(size_mb);
    size + size / 4 + 512 + projector_mb
}

#[cfg(test)]
mod tests;
