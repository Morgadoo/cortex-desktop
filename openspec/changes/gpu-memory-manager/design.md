# Design: gpu-memory-manager

## Context

`master` at `fb273ece` (R5.2 merged):

- `local_models/sidecar.rs`: one supervised `llama-server` for one built-in chat model. `ensure(binary, dir, model)` reuses the running server for the same model, else stops it and starts another; a failed start is retried with back-off up to five times. `--fit` (llama.cpp's default) fits the layers to the card's free memory at start, with a 1 GiB margin.
- `local_models/server.rs::connect` obtains the binary and calls `ensure`; candle is the fallback when there is no binary. candle runs on the processor only (`Device::Cpu`), as does Whisper.
- `LocalModels` (in the one `LOCAL_MODELS` static, listed in `check-statics.py`) holds the sidecar.
- Parallel packages: R5.3 (device detection, `local_models/device.rs`), R5.6 (embedding and reranker servers), R5.7 (the Decisor, Laya), later R7 (voice). They need one place that decides who is on the card.

## Goals / Non-Goals

**Goals:** report 05 §6.4's rule as code with a small API the other packages call; the chat sidecar routed through it; a chat answer never loses its model mid-turn; out of card memory falls back to the processor and says so.

**Non-Goals:** see the proposal's Out of scope.

## Decisions

### D1. One module, layer 1 (`models/`)

`chat/models/local_models/gpu.rs`, beside the sidecar, in layer 1 (`models/`). It depends on nothing above; the turn (layer 2) calls into it. The manager is a field of `LocalModels`, so no new static. Other packages reach it with `crate::chat::local_models::gpu()`.

### D2. The API

```rust
pub(crate) enum Owner { Chat, Embedding, Reranker, Decisor, Speech, Voice }
pub(crate) enum Placement { Gpu, Cpu }

pub(crate) struct Request {
    pub owner: Owner,
    pub model: String,
    pub vram_mb: u64,                       // estimated card memory
    pub unload: Arc<dyn Fn() + Send + Sync>, // stops this owner's model at once
}

impl GpuMemory {
    /// Decides the placement, unloads who must go, then runs `loader` with it. On out of
    /// card memory, runs it again on the processor.
    pub(crate) async fn load<T, F, Fut>(&self, request: Request, loader: F)
        -> Result<Loaded<T>, ChatError>
    where F: FnMut(Placement) -> Fut, Fut: Future<Output = Result<T, ChatError>>;
    /// Not unloaded while the pin lives (a turn in progress).
    pub(crate) fn pin(&self, owner: Owner) -> Pin;
    /// The owner stopped its model by itself.
    pub(crate) fn release(&self, owner: Owner);
}
```

One slot per owner: an owner asking for another model replaces its own. R5.6's two servers are two owners (`Embedding`, `Reranker`); R7's are `Speech` and `Voice`. The loader returns any `T` (the sidecar returns its endpoint) and must honour the placement: `Gpu` is "the card, as much as fits", `Cpu` is "the processor only" (`--device none` for `llama-server`). A loader error whose text says the card ran out of memory (`out_of_memory`: "out of memory", `ErrorOutOfDeviceMemory`, "failed to allocate", …) triggers the processor retry.

### D3. The rule

Requests are taken one at a time: a `tokio` mutex is held from the decision to the end of the load, so two components never measure the same free memory and both load. Then:

1. The owner already holds the same model on the card: keep it.
2. The owner holds another model and is pinned: refuse ("Another chat is still answering with a different model…"); never stop an answer. Not pinned: its model is unloaded (replaced).
3. Free memory: the probe's measured free MiB plus the requester's own model being replaced; without a probe, see 5.
4. If `vram_mb + 512` (margin) fits, load on the card beside the others (sharing). Else unload the movable holders one by one, lowest rank first, then the oldest, until it fits. *Movable*: not pinned, and of the requester's rank or lower. If it still does not fit:
   - every holder is movable: unload them all and load on the card alone (a model larger than the card still runs partly on it, through `--fit`, as report 05 §6.4 says of Equilibrado);
   - otherwise: load on the **processor**, unloading no one.
5. No probe reading (macOS, Intel, no tool): one owner strictly. Alone or all others movable: the card, after unloading them. Else the processor.

Ranks: `Embedding`, `Reranker` 0; `Decisor` 1; `Chat` 2; `Speech`, `Voice` 3. So voice mode takes the card from an idle chat model and a text answer meanwhile runs on the processor (§6.4, C5); a search or the Decisor never unloads the chat model, and runs on the processor beside it when the card is full (§6.4's table puts them on the processor). The decision is a pure function (`plan`) over the table and the reading, tested on its own.

Unload callbacks are called after the table's lock is released. A holder's process may have died by itself; its slot stays until replaced or released, and only overstates the memory used.

### D4. Reading the card

`trait Probe { fn read(&self) -> Option<Vram> }` (total and free MiB), so the tests use fakes and R5.3 can give a richer one. The system probe, run off the async threads:

- Linux: each `/sys/class/drm/card*/device/mem_info_vram_total` and `_used` (amdgpu; bytes).
- Linux and Windows: `nvidia-smi --query-gpu=memory.total,memory.free --format=csv,noheader,nounits`, when it runs. No network.
- The card with the most memory is the one counted. macOS (unified memory) and Intel cards give no reading: D3.5.

### D5. Estimates

`chat_estimate_mb(size_mb, projector_mb) = size + size/4 + 512 + projector`: weights, a 32K context and buffers. Report 05 §6.4 measured Rápido at 3.5 GB for 2.74 GB of weights at 8K; the estimate errs high, which only makes sharing rarer. R5.4 replaces it with measured sizes per profile.

### D6. The sidecar

`ensure(binary, dir, model, placement)`: the running server is reused only for the same model and placement. `Placement::Cpu` adds `--device none --n-gpu-layers 0`. When a start fails or the server crashes and its output says it ran out of memory, neither the start's three port retries nor the supervisor's back-off try again: it gives up at once (no back-off: the next try would fail the same way), so the manager's processor retry comes within seconds. `connect` passes `Request { owner: Chat, unload: sidecar.shutdown }`. Deleting the running model releases the chat slot.

A model placed on the processor is asked for again at the next turn's `connect`: if the card is free by then, the manager places it on the card and the sidecar restarts there (a few seconds, between turns only).

### D7. Pinning a turn and telling the person

`turn_hold(model_id)` returns a pin on `Chat` when the chat slot holds that model, and the notice if the model was put on the processor for lack of card memory since the last turn (once per load). `TurnSteps` keeps the hold for the whole turn (all its steps and tools) and shows the notice as a conversation notice, like the backup-model notice. Between `connect` and the turn's pin, the chat model is *reserved*: `Request::reserved_for(30 s)` keeps it from other owners from the moment it is ready until a pin takes over or the time runs out, so a voice or search load in that gap does not unload it (the owner's own replacement is not blocked by a reservation). Other uses of a built-in model (titles, the local API) do not pin: they are short. A subagent or backup model that asks for a different built-in model while its turn pins the current one gets the refusal, not a deadlock.

The two sentences are written in Rust and listed in `webview/pages/app/chat/transcript.ts` (`BACKEND_NOTICES`), so the catalogue carries them and the window translates them; a Rust test checks the wording matches.

### D8. Platforms

Linux: sysfs (AMD) and `nvidia-smi`. Windows: `nvidia-smi` (installed with the NVIDIA driver). macOS: no reading; Metal's unified memory makes the strict rule the safe one. All three: the processor fallback (`--device none` exists in every `llama-server` build).

### D9. Approval and sandboxing

No commands from a model, no files read for a model. The manager runs `nvidia-smi` (a fixed command, no input) and reads sysfs. Unchanged: the sidecar's isolation (127.0.0.1, per-start key).

## Risks / Trade-offs

- Estimates may be wrong in either direction; `--fit` at start and the out-of-memory fallback cover a low estimate.
- `nvidia-smi` costs ~100 ms; it runs only when a model loads.
- Holding the order lock during a load (up to the health timeout) makes a second component wait for the first to load: that is the serialisation the rule needs.
- Pins rely on the turn holding the chat model; a turn on a cloud model holds nothing.
