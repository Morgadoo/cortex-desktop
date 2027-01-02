//! Optional native engines. Probe the linked runtime before requesting an accelerator:
//! sherpa and whisper.cpp may otherwise silently accept a GPU request on a CPU build.
use super::{ChatError, Path, SpeechDevice, Target, PORTUGUESE_HINT};
use std::ffi::{CStr, CString};
use whisper_rs::whisper_rs_sys as sys;

fn failure() -> ChatError {
    ChatError::Invalid("The speech model is not loaded.".into())
}

#[cfg(not(any(
    all(target_os = "linux", feature = "stt-vulkan"),
    feature = "stt-cuda",
    feature = "stt-openvino"
)))]
pub(super) fn accelerators(_: &Path, _: &str) -> Vec<Target> {
    Vec::new()
}

#[cfg(any(
    all(target_os = "linux", feature = "stt-vulkan"),
    feature = "stt-cuda",
    feature = "stt-openvino"
))]
pub(super) fn accelerators(_root: &Path, id: &str) -> Vec<Target> {
    let mut out = Vec::new();
    if id.ends_with("-q5") {
        #[cfg(all(target_os = "linux", feature = "stt-vulkan"))]
        out.extend(vulkan(id));
        #[cfg(feature = "stt-openvino")]
        if _root.join(id).join("model-encoder-openvino.xml").is_file() {
            out.push(npu());
        }
    } else if id.ends_with("-int8") {
        #[cfg(feature = "stt-cuda")]
        if let Some(card) = cuda_card() {
            out.push(Target {
                device: SpeechDevice::Gpu,
                label: format!("GPU — {card}"),
                index: 0,
                vram: None,
            });
        }
        #[cfg(feature = "stt-openvino")]
        if provider_ready(SpeechDevice::Npu) {
            out.push(npu());
        }
    }
    out
}

#[cfg(all(target_os = "linux", feature = "stt-vulkan"))]
fn vulkan(id: &str) -> Vec<Target> {
    let mut cards = Vec::new();
    let mut index = 0;
    let needed = (super::entry(id).map_or(1100, |e| e.size_mb) as usize + 768) * 1_000_000;
    // SAFETY: ggml owns the registered devices for the process lifetime. Only enumerate
    // valid indices and copy the description before freeing our probe backend.
    unsafe {
        for i in 0..sys::ggml_backend_dev_count() {
            let dev = sys::ggml_backend_dev_get(i);
            if !matches!(
                sys::ggml_backend_dev_type(dev),
                sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_GPU
                    | sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_IGPU
            ) {
                continue;
            }
            let ordinal = index;
            index += 1;
            let (mut free, mut total) = (0, 0);
            sys::ggml_backend_dev_memory(dev, &mut free, &mut total);
            if free < needed {
                continue;
            }
            let probe = sys::ggml_backend_dev_init(dev, std::ptr::null());
            if probe.is_null() {
                continue;
            }
            sys::ggml_backend_free(probe);
            let name = CStr::from_ptr(sys::ggml_backend_dev_description(dev)).to_string_lossy();
            cards.push((
                (
                    sys::ggml_backend_dev_type(dev)
                        == sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_IGPU,
                    id == "whisper-turbo-q5" && !name.to_ascii_lowercase().contains("nvidia"),
                    std::cmp::Reverse(free),
                ),
                Target {
                    device: SpeechDevice::Gpu,
                    index: ordinal,
                    vram: Some(super::gpu::Vram {
                        total_mb: (total >> 20) as u64,
                        free_mb: (free >> 20) as u64,
                    }),
                    label: format!("GPU — {name}"),
                },
            ));
        }
    }
    cards.sort_by_key(|(priority, _)| *priority);
    cards.into_iter().map(|(_, target)| target).collect()
}

#[cfg(feature = "stt-cuda")]
fn cuda_card() -> Option<String> {
    if !provider_ready(SpeechDevice::Gpu) {
        return None;
    }
    let out = std::process::Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,memory.total,memory.free,driver_version",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;
    super::device::detect::parse_nvidia_smi(&String::from_utf8_lossy(&out.stdout))
        .into_iter()
        .next()
        .filter(|card| card.free_mb.is_some_and(|mb| mb >= 2048))
        .map(|card| card.name)
}

#[cfg(feature = "stt-openvino")]
fn npu() -> Target {
    Target {
        device: SpeechDevice::Npu,
        label: "OpenVINO · NPU".into(),
        index: 0,
        vram: None,
    }
}

#[cfg(any(feature = "stt-cuda", feature = "stt-openvino"))]
fn provider_ready(device: SpeechDevice) -> bool {
    use std::ptr::null_mut;
    // SAFETY: the API table is owned by sherpa's linked ONNX Runtime. Request API 17
    // (OpenVINO V2), check every status and release each successful allocation once.
    unsafe {
        let Some(api) = ((*ort_sys::OrtGetApiBase()).GetApi)(17).as_ref() else {
            return false;
        };
        let ok = |status: ort_sys::OrtStatusPtr| {
            if status.0.is_null() {
                true
            } else {
                (api.ReleaseStatus)(status.0);
                false
            }
        };
        let mut options = null_mut();
        if !ok((api.CreateSessionOptions)(&mut options)) {
            return false;
        }
        let ready = if device == SpeechDevice::Gpu {
            let mut cuda = null_mut();
            if ok((api.CreateCUDAProviderOptions)(&mut cuda)) {
                let ready = ok((api.SessionOptionsAppendExecutionProvider_CUDA_V2)(
                    options, cuda,
                ));
                (api.ReleaseCUDAProviderOptions)(cuda);
                ready
            } else {
                false
            }
        } else {
            ok((api.SessionOptionsAppendExecutionProvider_OpenVINO_V2)(
                options,
                &c"device_type".as_ptr(),
                &c"NPU".as_ptr(),
                1,
            ))
        };
        (api.ReleaseSessionOptions)(options);
        ready
    }
}

pub(super) enum Native {
    Whisper(Context),
    Sherpa(sherpa_onnx::OfflineRecognizer),
}

pub(super) struct Context(*mut sys::whisper_context);
// SAFETY: sole owner, moved between blocking workers under the speech mutex.
// whisper.cpp permits sequential use; no state or segment pointers escape.
unsafe impl Send for Context {}
impl Drop for Context {
    fn drop(&mut self) {
        // SAFETY: only constructed for a non-null owned context.
        unsafe { sys::whisper_free(self.0) }
    }
}
fn threads(target: &Target) -> i32 {
    if target.device == SpeechDevice::Gpu {
        4
    } else {
        6
    }
}
pub(super) fn load(dir: &Path, id: &str, target: &Target) -> Result<Native, ChatError> {
    if id.ends_with("-q5") {
        return load_whisper(dir, target);
    }
    let threads = threads(target);
    let mut config = sherpa_onnx::OfflineRecognizerConfig::default();
    let model = &mut config.model_config;
    model.num_threads = threads;
    // sherpa 2.0.4 defaults the OpenVINO provider's device_type to NPU.
    model.provider = Some(
        match target.device {
            SpeechDevice::Gpu => "cuda",
            SpeechDevice::Npu => "openvino",
            _ => "cpu",
        }
        .into(),
    );
    let path = |name: &str| Some(dir.join(name).to_string_lossy().into_owned());
    if id == "parakeet-v3-int8" {
        model.transducer.encoder = path("encoder.int8.onnx");
        model.transducer.decoder = path("decoder.int8.onnx");
        model.transducer.joiner = path("joiner.int8.onnx");
        model.tokens = path("tokens.txt");
    } else {
        model.qwen3_asr.conv_frontend = path("conv_frontend.onnx");
        model.qwen3_asr.encoder = path("encoder.int8.onnx");
        model.qwen3_asr.decoder = path("decoder.int8.onnx");
        model.qwen3_asr.tokenizer = Some(dir.to_string_lossy().into_owned());
        model.tokens = Some(String::new());
    }
    let recognizer = sherpa_onnx::OfflineRecognizer::create(&config).ok_or_else(failure)?;
    Ok(Native::Sherpa(recognizer))
}
pub(super) fn recognize(
    engine: &mut Native,
    id: &str,
    samples: &[f32],
    language: &str,
    target: &Target,
    live: bool,
    history: &str,
) -> Result<String, ChatError> {
    let recognizer = match engine {
        Native::Whisper(ctx) => return whisper(ctx, samples, language, target, live, history),
        Native::Sherpa(r) => r,
    };
    let mut text = Vec::new();
    // Bound the attention matrix for long dictations. Parakeet detects the language.
    for chunk in samples.chunks(30 * 16000) {
        let stream = recognizer.create_stream();
        if let ("qwen3-asr-int8", Some(name)) = (id, qwen_language(language)) {
            stream.set_option("language", name);
        }
        stream.accept_waveform(16000, chunk);
        recognizer.decode(&stream);
        text.push(stream.get_result().ok_or_else(failure)?.text);
    }
    Ok(text.join(" ").trim().to_owned())
}

/// Qwen's prompt uses the English language name, unlike Whisper's ISO tokens.
fn qwen_language(code: &str) -> Option<&'static str> {
    Some(match code {
        "pt" => "Portuguese",
        "en" => "English",
        "fr" => "French",
        "de" => "German",
        "es" => "Spanish",
        "ar" => "Arabic",
        "zh" => "Chinese",
        "yue" => "Cantonese",
        "id" => "Indonesian",
        "it" => "Italian",
        "ko" => "Korean",
        "ru" => "Russian",
        "th" => "Thai",
        "vi" => "Vietnamese",
        "ja" => "Japanese",
        "tr" => "Turkish",
        "hi" => "Hindi",
        "ms" => "Malay",
        "nl" => "Dutch",
        "sv" => "Swedish",
        "da" => "Danish",
        "fi" => "Finnish",
        "pl" => "Polish",
        "cs" => "Czech",
        "tl" => "Filipino",
        "fa" => "Persian",
        "el" => "Greek",
        "hu" => "Hungarian",
        "mk" => "Macedonian",
        "ro" => "Romanian",
        _ => return None,
    })
}

fn load_whisper(dir: &Path, target: &Target) -> Result<Native, ChatError> {
    let file = CString::new(dir.join("model.bin").to_string_lossy().as_bytes())
        .map_err(ChatError::internal)?;
    // SAFETY: file lives through initialization. OpenVINO needs the raw API.
    unsafe {
        let mut options = sys::whisper_context_default_params();
        options.flash_attn = true;
        options.use_gpu = target.device == SpeechDevice::Gpu;
        options.gpu_device = target.index;
        let ctx = sys::whisper_init_from_file_with_params(file.as_ptr(), options);
        if ctx.is_null() {
            return Err(failure());
        }
        #[cfg(feature = "stt-openvino")]
        if target.device == SpeechDevice::Npu
            && sys::whisper_ctx_init_openvino_encoder(
                ctx,
                std::ptr::null(),
                c"NPU".as_ptr(),
                std::ptr::null(),
            ) != 0
        {
            sys::whisper_free(ctx);
            return Err(failure());
        }
        Ok(Native::Whisper(Context(ctx)))
    }
}

// Whisper uses one encoder position per 20 ms at 16 kHz. Round up for the
// last partial frame and keep the live path's 1.28 s of trailing context.
fn audio_context(samples: usize, live: bool, cpu: bool) -> i32 {
    const SHORT_CLIP: usize = 10 * 16_000;
    if live || (cpu && (1..=SHORT_CLIP).contains(&samples)) {
        (samples.div_ceil(320) + 64).min(1500) as i32
    } else {
        0 // Let Whisper use the full model context.
    }
}

fn whisper(
    context: &mut Context,
    samples: &[f32],
    language: &str,
    target: &Target,
    live: bool,
    history: &str,
) -> Result<String, ChatError> {
    let ctx = context.0;
    let hint = if language == "pt" {
        PORTUGUESE_HINT
    } else {
        ""
    };
    let offset = history.char_indices().rev().nth(149).map_or(0, |(i, _)| i);
    let prompt =
        CString::new(format!("{hint} {}", &history[offset..])).map_err(ChatError::internal)?;
    let language = CString::new(if language.is_empty() {
        "auto"
    } else {
        language
    })
    .map_err(ChatError::internal)?;
    let count = i32::try_from(samples.len()).map_err(ChatError::internal)?;
    // SAFETY: buffers remain valid through whisper_full; copy segments before reuse.
    unsafe {
        let mut params = sys::whisper_full_default_params(
            sys::whisper_sampling_strategy_WHISPER_SAMPLING_GREEDY,
        );
        params.n_threads = threads(target);
        params.language = language.as_ptr();
        params.print_progress = false;
        params.print_realtime = false;
        params.print_timestamps = false;
        params.no_timestamps = true;
        params.no_context = true;
        params.audio_ctx = audio_context(samples.len(), live, target.device == SpeechDevice::Cpu);
        if live {
            params.single_segment = true;
            params.temperature_inc = 0.;
            params.greedy.best_of = 1;
        }
        if !hint.is_empty() || !history.is_empty() {
            params.initial_prompt = prompt.as_ptr();
        }
        if sys::whisper_full(ctx, params, samples.as_ptr(), count) == 0 {
            let mut text = String::new();
            for i in 0..sys::whisper_full_n_segments(ctx) {
                text.push_str(
                    &CStr::from_ptr(sys::whisper_full_get_segment_text(ctx, i)).to_string_lossy(),
                );
            }
            Ok(text.trim().to_owned())
        } else {
            Err(failure())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_cpu_finals_include_partial_frames_and_trailing_context() {
        for (samples, expected) in [
            (1, 65),
            (319, 65),
            (320, 65),
            (321, 66),
            (64_000, 264),
            (160_000, 564),
        ] {
            assert_eq!(audio_context(samples, false, true), expected);
            assert_eq!(audio_context(samples, false, false), 0);
        }
        for samples in [0, 160_001, 480_000, 960_001] {
            assert_eq!(audio_context(samples, false, true), 0);
        }
    }

    #[test]
    fn live_context_stays_bounded_on_every_device() {
        for cpu in [false, true] {
            assert_eq!(audio_context(160_001, true, cpu), 565);
            assert_eq!(audio_context(480_000, true, cpu), 1500);
        }
    }

    #[test]
    fn qwen_accepts_language_names_and_can_autodetect() {
        assert_eq!(qwen_language("pt"), Some("Portuguese"));
        assert_eq!(qwen_language(""), None);
    }

    #[cfg(any(feature = "stt-cuda", feature = "stt-openvino"))]
    #[test]
    fn probe_the_linked_runtime_without_weights() {
        // A CPU-only build of ONNX Runtime must also accept the capability query.
        #[cfg(feature = "stt-cuda")]
        let _ = provider_ready(SpeechDevice::Gpu);
        #[cfg(feature = "stt-openvino")]
        let _ = provider_ready(SpeechDevice::Npu);
    }
}
