//! One resident speech engine. The run lock serializes callers; eviction only takes the slot.
use super::*;
use gpu::Owner;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Cold,
    Loading,
    Ready,
    Error,
}
#[derive(Clone, Serialize)]
pub struct SpeechState {
    pub state: Phase,
    pub device: String,
}
impl SpeechState {
    pub(super) fn new(state: Phase, device: &str) -> Self {
        Self {
            state,
            device: device.into(),
        }
    }
}

pub(in crate::chat) fn observe_speech(f: impl Fn(SpeechState) + Send + Sync + 'static) {
    let _ = LOCAL_MODELS.speech_notify.set(Box::new(f));
}
pub(super) fn publish(state: Phase, device: &str) {
    if let Some(send) = LOCAL_MODELS.speech_notify.get() {
        send(SpeechState::new(state, device));
    }
}

pub(super) enum Engine {
    Candle(Box<speech::Speech>),
    #[cfg(test)]
    Fixture,
    #[cfg(feature = "local-models")]
    Native(speech_native::Native),
}
impl Engine {
    fn load(root: &Path, id: &str, _target: &Target) -> Result<Self, ChatError> {
        #[cfg(test)]
        if id.starts_with("fixture-") {
            return Ok(Self::Fixture);
        }
        #[cfg(feature = "local-models")]
        if id.ends_with("-q5") || id.ends_with("-int8") {
            return speech_native::load(&model_dir(root, id)?, id, _target).map(Self::Native);
        }
        speech::load_speech(root, id)
            .map(Box::new)
            .map(Self::Candle)
    }
}

pub(super) struct Resident<T = Engine> {
    generation: uuid::Uuid,
    pub id: String,
    pub target: Target,
    pub preference: SpeechDevice,
    used: Instant,
    minutes: u32,
    engine: T,
}
impl<T> Resident<T> {
    fn expired(&self, now: Instant) -> bool {
        self.minutes != 0
            && now.duration_since(self.used) >= Duration::from_secs(u64::from(self.minutes) * 60)
    }
    fn matches(&self, id: &str, target: &Target) -> bool {
        self.id == id
            && self.target.device == target.device
            && self.target.label == target.label
            && {
                #[cfg(feature = "local-models")]
                {
                    self.target.index == target.index
                }
                #[cfg(not(feature = "local-models"))]
                {
                    true
                }
            }
    }
}
fn discard<T>(slot: &mut Option<Resident<T>>, matches: impl FnOnce(&Resident<T>) -> bool) -> bool {
    if slot.as_ref().is_some_and(matches) {
        *slot = None;
        true
    } else {
        false
    }
}
fn invalidate(matches: impl FnOnce(&Resident) -> bool, release: bool) {
    if let Ok(mut slot) = LOCAL_MODELS.speech.lock() {
        if discard(&mut slot, matches) {
            if release {
                gpu().release(Owner::Speech);
            }
            publish(Phase::Cold, "");
        }
    }
}
pub(super) fn remove(id: &str) {
    let _run = LOCAL_MODELS
        .speech_run
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    invalidate(|s| s.id == id, true);
}
fn start_timer() {
    LOCAL_MODELS.speech_timer.get_or_init(|| {
        tokio::spawn(async {
            loop {
                tokio::time::sleep(Duration::from_secs(5)).await;
                let _ = tokio::task::spawn_blocking(|| {
                    if let Ok(_run) = LOCAL_MODELS.speech_run.try_lock() {
                        invalidate(|s| s.expired(Instant::now()), true);
                    }
                })
                .await;
            }
        });
    });
}

pub(super) fn preferred(id: &str, preference: SpeechDevice) -> Option<Target> {
    LOCAL_MODELS
        .speech
        .lock()
        .ok()?
        .as_ref()
        .filter(|s| s.id == id && s.preference == preference)
        .map(|s| s.target.clone())
}

// Never hold the slot while waiting for the manager: a pending eviction may call back.
fn place(root: &Path, id: &str, target: &Target) -> Result<gpu::Pin, ChatError> {
    let generation = uuid::Uuid::new_v4();
    let mb = entry(id).map_or(1100, |e| u64::from(e.size_mb)) + 768;
    let card = target.device == SpeechDevice::Gpu;
    let wanted = if card {
        gpu::Wanted::Card(gpu::Card {
            device: Some(target.label.clone()),
            vram: target.vram,
        })
    } else {
        gpu::Wanted::Processor
    };
    let request = gpu::Request::new(Owner::Speech, id, mb, move || {
        invalidate(|s| s.generation == generation, false)
    })
    .on(wanted)
    .reserved_for(Duration::from_secs(5));
    tokio::runtime::Handle::current()
        .block_on(gpu().load(request, |placement| async move {
            if card && placement.placement != gpu::Placement::Gpu {
                return Err(ChatError::Invalid(gpu::NO_ROOM.into()));
            }
            let engine = Engine::load(root, id, target)?;
            let pin = gpu().pin(Owner::Speech);
            *LOCAL_MODELS.speech.lock().map_err(ChatError::internal)? = Some(Resident {
                generation,
                id: id.into(),
                target: target.clone(),
                preference: target.device,
                used: Instant::now(),
                minutes: 10,
                engine,
            });
            Ok(pin)
        }))
        .map(|loaded| loaded.value)
}

pub(super) struct Job<'a> {
    pub samples: &'a [f32],
    pub language: &'a str,
    pub live: bool,
    #[cfg_attr(not(feature = "local-models"), allow(dead_code))]
    pub history: &'a str,
    pub minutes: u32,
    pub preference: SpeechDevice,
}
pub(super) fn run(
    root: &Path,
    id: &str,
    target: &Target,
    job: &Job<'_>,
) -> Result<String, ChatError> {
    let lock = || LOCAL_MODELS.speech.lock().map_err(ChatError::internal);
    let mut slot = lock()?;
    let mut pin = gpu().pin(Owner::Speech);
    if !slot.as_ref().is_some_and(|s| s.matches(id, target)) {
        drop(pin);
        drop(slot);
        invalidate(|_| true, true);
        publish(Phase::Loading, &target.label);
        pin = place(root, id, target)?;
        slot = lock()?;
        start_timer();
        publish(Phase::Ready, &target.label);
    }
    let resident = slot
        .as_mut()
        .ok_or_else(|| ChatError::Invalid(gpu::BUSY.into()))?;
    resident.preference = job.preference;
    resident.minutes = job.minutes;
    let result = if job.samples.is_empty() {
        Ok(String::new())
    } else {
        match &mut resident.engine {
            #[cfg(test)]
            Engine::Fixture => Ok("fixture".into()),
            Engine::Candle(s) => speech::decode(s, job.samples, job.language, job.live),
            #[cfg(feature = "local-models")]
            Engine::Native(s) => speech_native::recognize(
                s,
                id,
                job.samples,
                job.language,
                target,
                job.live,
                job.history,
            ),
        }
    };
    resident.used = Instant::now();
    drop(pin);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[tokio::test]
    async fn concurrent_warms_reuse_one_load_and_release_only_the_current_idle_generation() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let seen = events.clone();
        observe_speech(move |s| seen.lock().unwrap().push(s.state));
        let request = |id: &'static str, device, minutes| {
            tokio::task::spawn_blocking(move || {
                let _guard = LOCAL_MODELS.speech_run.lock().unwrap();
                let target = Target {
                    device,
                    ..Target::cpu()
                };
                run(
                    Path::new("."),
                    id,
                    &target,
                    &Job {
                        samples: &[],
                        language: "",
                        live: false,
                        history: "",
                        minutes,
                        preference: device,
                    },
                )
            })
        };
        use SpeechDevice::*;
        let (one, two) = tokio::join!(request("fixture-a", Cpu, 10), request("fixture-a", Cpu, 10));
        one.unwrap().unwrap();
        two.unwrap().unwrap();
        assert_eq!(*events.lock().unwrap(), [Phase::Loading, Phase::Ready]);
        let generation = {
            let slot = LOCAL_MODELS.speech.lock().unwrap();
            let s = slot.as_ref().unwrap();
            assert!(!s.expired(s.used + Duration::from_secs(599)));
            assert!(s.expired(s.used + Duration::from_secs(600)));
            s.generation
        };
        request("fixture-b", Cpu, 10).await.unwrap().unwrap();
        request("fixture-b", Npu, 0).await.unwrap().unwrap();
        invalidate(|s| s.generation == generation, false);
        invalidate(|s| s.expired(s.used + Duration::from_secs(3600)), true);
        assert!(preferred("fixture-b", Npu).is_some());
        remove("fixture-b");
        assert!(preferred("fixture-b", Npu).is_none());
        let error = request("missing", Cpu, 10).await.unwrap();
        assert!(error.is_err());
        publish(Phase::Error, "");
        request("fixture-retry", Cpu, 10).await.unwrap().unwrap();
        remove("fixture-retry");
        let events = events.lock().unwrap();
        assert_eq!(
            &events[events.len() - 5..],
            &[
                Phase::Loading,
                Phase::Error,
                Phase::Loading,
                Phase::Ready,
                Phase::Cold
            ]
        );
        assert_eq!(events.iter().filter(|&&e| e == Phase::Loading).count(), 5);
        assert_eq!(events.last(), Some(&Phase::Cold));
    }
}
