//! Serialized recognizer adapter; weights stay resident between calls.
use std::path::Path;
#[cfg(feature = "openvino")]
mod npu;
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
};
pub trait Engine: Send {
    fn decode(&mut self, audio: &[f32], language: &str, live: bool) -> Option<String>;
    fn finalize(&mut self, audio: &[f32], language: &str) -> Option<String> {
        self.decode(audio, language, false)
    }
}
pub struct Loaded {
    pub device: String,
    pub engine: Box<dyn Engine>,
}

fn choose<T, U>(
    mut cards: Vec<(bool, T)>,
    npu: Option<T>,
    cpu: T,
    load: impl FnMut(T) -> Option<U>,
) -> Option<U> {
    cards.sort_by_key(|(integrated, _)| *integrated);
    cards
        .into_iter()
        .map(|(_, card)| card)
        .chain(npu)
        .chain([cpu])
        .find_map(load)
}

#[test]
fn tries_discrete_then_integrated_then_npu_then_cpu() {
    let mut attempts = Vec::new();
    let result = choose(
        vec![(true, "integrated"), (false, "discrete")],
        Some("npu"),
        "cpu",
        |device| {
            attempts.push(device);
            (device == "cpu").then_some(device)
        },
    );
    assert_eq!(attempts, ["discrete", "integrated", "npu", "cpu"]);
    assert_eq!(result, Some("cpu"));
}

enum Device {
    #[cfg(any(feature = "cuda", feature = "vulkan"))]
    Gpu(String, i32),
    #[cfg(feature = "openvino")]
    Npu,
    Cpu,
}

#[cfg(any(feature = "cuda", feature = "vulkan"))]
fn gpus() -> Vec<(bool, Device)> {
    use whisper_rs::whisper_rs_sys as sys;
    let mut cards = Vec::new();
    let mut ordinal = 0;
    // SAFETY: ggml owns registry entries and their strings. Release each successful probe.
    unsafe {
        for i in 0..sys::ggml_backend_dev_count() {
            let dev = sys::ggml_backend_dev_get(i);
            let integrated = match sys::ggml_backend_dev_type(dev) {
                sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_GPU => false,
                sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_IGPU => true,
                _ => continue,
            };
            // Whisper counts both kinds, including devices that fail initialization.
            let index = ordinal;
            ordinal += 1;
            let probe = sys::ggml_backend_dev_init(dev, std::ptr::null());
            if probe.is_null() {
                continue;
            }
            sys::ggml_backend_free(probe);
            let reg = sys::ggml_backend_dev_backend_reg(dev);
            let backend = std::ffi::CStr::from_ptr(sys::ggml_backend_reg_name(reg))
                .to_string_lossy()
                .to_lowercase();
            let name =
                std::ffi::CStr::from_ptr(sys::ggml_backend_dev_description(dev)).to_string_lossy();
            cards.push((integrated, Device::Gpu(format!("{backend}:{name}"), index)));
        }
    }
    cards
}

pub fn load(path: &Path, device: &str) -> Option<Loaded> {
    #[cfg(any(feature = "cuda", feature = "vulkan"))]
    let cards = if matches!(device, "cpu" | "npu") {
        Vec::new()
    } else {
        gpus()
    };
    #[cfg(not(any(feature = "cuda", feature = "vulkan")))]
    let cards = Vec::new();
    #[cfg(feature = "openvino")]
    let npu = (device != "cpu").then_some(Device::Npu);
    #[cfg(not(feature = "openvino"))]
    let npu = None;
    let _ = device;
    choose(cards, npu, Device::Cpu, |candidate| {
        let (device, engine): (String, _) = match candidate {
            #[cfg(any(feature = "cuda", feature = "vulkan"))]
            Device::Gpu(label, index) => (label, whisper(path, Some(index))?),
            #[cfg(feature = "openvino")]
            Device::Npu => ("openvino:NPU".into(), npu::load(path)?),
            Device::Cpu => ("cpu".into(), whisper(path, None)?),
        };
        eprintln!("Speech device: {device}");
        Some(Loaded { device, engine })
    })
}
fn whisper(path: &Path, gpu: Option<i32>) -> Option<Box<dyn Engine>> {
    let mut p = WhisperContextParameters::default();
    p.use_gpu(gpu.is_some());
    if let Some(index) = gpu {
        p.gpu_device(index);
    }
    if let Ok(state) = WhisperContext::new_with_params(path, p).and_then(|ctx| ctx.create_state()) {
        return Some(Box::new(state));
    }
    None
}
fn preview_context(samples: usize) -> i32 {
    // Cover the whole open phrase plus half a second, aligned to 8 steps.
    (samples.div_ceil(320) + 25).next_multiple_of(8).min(1500) as i32
}
#[test]
fn preview_covers_the_phrase_without_full_window_padding() {
    assert_eq!(preview_context(16000), 80);
    assert_eq!(preview_context(12 * 16000), 632);
    assert_eq!(preview_context(30 * 16000), 1500);
}
impl Engine for WhisperState {
    fn decode(&mut self, audio: &[f32], language: &str, live: bool) -> Option<String> {
        recognize(self, audio, language, live, live)
    }
    fn finalize(&mut self, audio: &[f32], language: &str) -> Option<String> {
        recognize(self, audio, language, true, false)
    }
}
fn recognize(
    state: &mut WhisperState,
    audio: &[f32],
    language: &str,
    live: bool,
    preview: bool,
) -> Option<String> {
    let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_special(false);
    p.set_print_timestamps(false);
    p.set_no_context(true);
    p.set_language((!language.is_empty()).then_some(language));
    // Avoid synchronizing several CPU workers for each short preview under load.
    p.set_n_threads(if live { 1 } else { 2 });
    if live {
        if preview {
            p.set_max_tokens((audio.len() / 4000 + 1) as i32);
        }
        p.set_single_segment(true);
        // Keep timestamp predictions: without an end marker short clips can
        // continue a sequence far past the audio. Tiny contexts also loop.
        p.set_suppress_blank(true);
        p.set_temperature(0.0);
        p.set_temperature_inc(0.0);
        p.set_audio_ctx(preview_context(audio.len()).max(448));
    }
    state.full(p, audio).ok()?;
    let mut text = String::new();
    for segment in state.as_iter() {
        if live && segment.no_speech_probability() > 0.6 {
            continue;
        }
        text.push_str(&segment.to_str_lossy().ok()?);
    }
    Some(text.trim().to_owned())
}
