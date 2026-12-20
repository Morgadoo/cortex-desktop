//! Serialized recognizer adapter; weights stay resident between calls.
use std::path::Path;
#[cfg(feature = "openvino")]
mod npu;
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
};
pub trait Engine: Send {
    fn decode(&mut self, audio: &[f32], language: &str, live: bool) -> Option<String>;
}
pub fn load(path: &Path, device: &str) -> Option<Box<dyn Engine>> {
    if device == "cpu" {
        return whisper(path, false);
    }
    #[cfg(any(feature = "cuda", feature = "vulkan"))]
    if device != "npu" {
        use whisper_rs::whisper_rs_sys as sys;
        // SAFETY: this reads the backend registry; the borrowed device is never dereferenced.
        let gpu = unsafe {
            sys::ggml_backend_dev_by_type(sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_GPU)
        };
        if !gpu.is_null() {
            if let Some(engine) = whisper(path, true) {
                return Some(engine);
            }
        }
    }
    #[cfg(feature = "openvino")]
    if let Some(engine) = npu::load(path) {
        return Some(engine);
    }
    whisper(path, false)
}
fn whisper(path: &Path, gpu: bool) -> Option<Box<dyn Engine>> {
    let mut p = WhisperContextParameters::default();
    p.use_gpu(gpu);
    if let Ok(state) = WhisperContext::new_with_params(path, p).and_then(|ctx| ctx.create_state()) {
        return Some(Box::new(state));
    }
    None
}
impl Engine for WhisperState {
    fn decode(&mut self, audio: &[f32], language: &str, live: bool) -> Option<String> {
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
            // Bound speculative decoding without filtering repeated words.
            p.set_max_tokens((audio.len() / 1600 + 8) as i32);
            p.set_single_segment(true);
            p.set_temperature_inc(0.);
            p.set_audio_ctx(((audio.len() / 320 + 100).min(1500)) as i32);
        }
        self.full(p, audio).ok()?;
        let mut text = String::new();
        for segment in self.as_iter() {
            text.push_str(&segment.to_str_lossy().ok()?);
        }
        Some(text.trim().to_owned())
    }
}
