//! Shared local dispatch and in-memory benchmarks. Comparison never calls a configured provider.
use super::*;
use std::time::Instant;

pub(super) const PORTUGUESE_HINT: &str =
    " Transcrição em português europeu, de Portugal. Estou a falar ao telemóvel.";

#[derive(
    Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum SpeechDevice {
    #[default]
    Automatic,
    Gpu,
    Npu,
    Cpu,
}

#[derive(Clone, Debug)]
pub(super) struct Target {
    pub device: SpeechDevice,
    pub label: String,
    #[cfg(feature = "local-models")]
    pub index: i32,
}

impl Target {
    fn cpu() -> Self {
        Self {
            device: SpeechDevice::Cpu,
            label: "CPU".into(),
            #[cfg(feature = "local-models")]
            index: 0,
        }
    }
}

fn targets(_root: &Path, _id: &str, preference: SpeechDevice) -> Vec<Target> {
    let mut devices = Vec::new();
    #[cfg(feature = "local-models")]
    if preference != SpeechDevice::Cpu {
        devices = speech_native::accelerators(_root, _id);
    }
    devices.push(Target::cpu());
    devices.retain(|d| {
        preference == SpeechDevice::Automatic
            || preference == SpeechDevice::Gpu
            || d.device == preference
            || d.device == SpeechDevice::Cpu
    });
    devices
}

pub(in crate::chat) fn speech_language(language: &str, ui: &str) -> String {
    let code = language
        .trim()
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if code.is_empty() && ui.starts_with("pt") {
        return "pt".into();
    }
    if LANGUAGES.contains(&code.as_str()) {
        code
    } else {
        String::new()
    }
}

fn installed_speech(root: &Path) -> impl Iterator<Item = &'static Entry> + '_ {
    known().filter(move |e| e.kind == Kind::Speech && installed(root, e.id))
}

fn rank(id: &str, ram: u32) -> u32 {
    let (minimum, quality) = match id {
        "whisper-turbo-q5" => (8000, 10),
        "parakeet-v3-int8" => (6000, 9),
        "whisper-large-v3-q5" => (12000, 8),
        "whisper-large-v3-turbo" => (16000, 7),
        "qwen3-asr-int8" => (8000, 6),
        "whisper-medium-q5" => (6000, 5),
        "whisper-small-q5" => (3000, 4),
        "whisper-small" => (6000, 3),
        "whisper-base" => (3000, 2),
        _ => (0, 1),
    };
    if ram >= minimum {
        100 + quality
    } else {
        100 - minimum / 1000
    }
}

pub(in crate::chat) async fn choose_speech(root: &Path, chosen: &str) -> Option<&'static str> {
    if let Some(e) = installed_speech(root).find(|e| e.id == chosen) {
        return Some(e.id);
    }
    let ram = match device::load(root).hardware.and_then(|h| h.ram_total_mb) {
        Some(mb) => mb,
        None => device::detect::detect(None)
            .await
            .ram_total_mb
            .unwrap_or(4096),
    };
    installed_speech(root)
        .max_by_key(|e| rank(e.id, ram))
        .map(|e| e.id)
}

fn run(
    root: &Path,
    id: &str,
    samples: &[f32],
    language: &str,
    live: bool,
    target: &Target,
) -> Result<String, ChatError> {
    #[cfg(feature = "local-models")]
    if id.ends_with("-q5") || id.ends_with("-int8") {
        *speech().lock().map_err(ChatError::internal)? = None;
        return speech_native::recognize(&model_dir(root, id)?, id, samples, language, target);
    }
    debug_assert_eq!(target.device, SpeechDevice::Cpu);
    transcribe(root, id, samples, language, live)
}

fn remember(id: &str, target: &Target) {
    if let Ok(mut devices) = LOCAL_MODELS.speech_devices.lock() {
        devices.insert(id.into(), target.label.clone());
    }
}

pub(in crate::chat) fn dictate(
    root: &Path,
    id: &str,
    samples: &[f32],
    language: &str,
    live: bool,
    preference: SpeechDevice,
) -> Result<String, ChatError> {
    let _guard = LOCAL_MODELS
        .speech_run
        .lock()
        .map_err(ChatError::internal)?;
    let (text, target) = fallback(targets(root, id, preference), |target| {
        run(root, id, samples, language, live, target)
    })?;
    remember(id, &target);
    Ok(text)
}

fn fallback(
    devices: Vec<Target>,
    mut infer: impl FnMut(&Target) -> Result<String, ChatError>,
) -> Result<(String, Target), ChatError> {
    for target in devices {
        match infer(&target) {
            Ok(text) => {
                return Ok((text, target));
            }
            Err(error) if target.device == SpeechDevice::Cpu => return Err(error),
            Err(_) => continue,
        }
    }
    unreachable!("CPU is always last")
}

#[derive(Serialize)]
pub struct Comparison {
    id: String,
    device: String,
    seconds: f64,
    factor: f64,
    text: Option<String>,
}

fn benchmark<'a>(
    jobs: impl Iterator<Item = (&'a str, Target)>,
    samples: &[f32],
    mut infer: impl FnMut(&str, &Target, &[f32]) -> Result<String, ChatError>,
) -> Vec<Comparison> {
    let duration = samples.len() as f64 / 16000.;
    jobs.map(|(id, target)| {
        let start = Instant::now();
        let text = infer(id, &target, samples).ok();
        let seconds = start.elapsed().as_secs_f64();
        Comparison {
            id: id.into(),
            device: target.label,
            seconds,
            factor: seconds / duration,
            text,
        }
    })
    .collect()
}

pub(in crate::chat) async fn compare_speech(
    audio: String,
    language: String,
) -> Result<Vec<Comparison>, ChatError> {
    use base64::Engine as _;
    tokio::task::spawn_blocking(move || {
        if audio.len() > 2_000_000 {
            return Err(ChatError::Invalid("That recording is too long.".into()));
        }
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(audio)
            .map_err(ChatError::internal)?;
        // Never use the ffmpeg temporary-file fallback for a comparison.
        let samples = wav_samples(&bytes)?;
        if !(1600..=480000).contains(&samples.len()) {
            return Err(ChatError::Invalid(
                "The recording could not be read.".into(),
            ));
        }
        let root = root()?;
        let _guard = LOCAL_MODELS
            .speech_run
            .lock()
            .map_err(ChatError::internal)?;
        *speech().lock().map_err(ChatError::internal)? = None;
        let jobs = installed_speech(&root).flat_map(|e| {
            targets(&root, e.id, SpeechDevice::Automatic)
                .into_iter()
                .map(move |d| (e.id, d))
        });
        Ok(benchmark(jobs, &samples, |id, target, pcm| {
            let text = run(&root, id, pcm, &language, false, target)?;
            remember(id, target);
            Ok(text)
        }))
    })
    .await
    .map_err(ChatError::internal)?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accelerator_failures_reach_cpu_in_order() {
        use SpeechDevice::*;
        let devices = [Gpu, Npu, Cpu].map(|device| Target {
            device,
            ..Target::cpu()
        });
        let mut seen = Vec::new();
        let (_, actual) = fallback(devices.into(), |d| {
            seen.push(d.device);
            if d.device == Cpu {
                Ok("Olá".into())
            } else {
                Err(ChatError::Invalid("test".into()))
            }
        })
        .unwrap();
        assert_eq!(seen, [Gpu, Npu, Cpu]);
        assert_eq!(actual.device, Cpu);
    }

    #[test]
    fn same_phrase_survives_a_failed_engine() {
        let pcm = vec![0.1; 32000];
        let mut seen = Vec::new();
        let results = benchmark(
            ["one", "broken", "two"]
                .into_iter()
                .map(|id| (id, Target::cpu())),
            &pcm,
            |id, _, samples| {
                assert!(std::ptr::eq(samples, pcm.as_slice()));
                seen.push(id.to_owned());
                if id == "broken" {
                    Err(ChatError::Invalid("test".into()))
                } else {
                    Ok("Olá".into())
                }
            },
        );
        assert_eq!(seen, ["one", "broken", "two"]);
        assert!(results[1].text.is_none());
        assert_eq!(results[2].text.as_deref(), Some("Olá"));
        assert_eq!(results[2].factor, results[2].seconds / 2.);
    }

    #[test]
    fn explicit_language_and_memory_tiers() {
        assert_eq!(speech_language("pt-PT", "en"), "pt");
        assert_eq!(speech_language("", "pt"), "pt");
        assert_eq!(speech_language("de", "pt"), "de");
        assert!(rank("whisper-base", 4096) > rank("whisper-turbo-q5", 4096));
        assert!(rank("whisper-base", 30000) < rank("whisper-turbo-q5", 30000));
    }
}
