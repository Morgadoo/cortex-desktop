//! whisper-rs has no safe wrapper for the OpenVINO encoder. Keep its context private here.
use super::Engine;
use std::{
    ffi::{CStr, CString},
    path::Path,
    ptr::{null, NonNull},
};
use whisper_rs::whisper_rs_sys::*;

#[link(name = "openvino")]
unsafe extern "C" {}

struct Encoder(NonNull<whisper_context>);
// SAFETY: as for WhisperState, this owns the context exclusively. Worker serializes every use.
unsafe impl Send for Encoder {}
impl Drop for Encoder {
    fn drop(&mut self) {
        // SAFETY: the unique context returned by whisper_init is freed exactly once.
        unsafe { whisper_free(self.0.as_ptr()) }
    }
}
pub fn load(path: &Path) -> Option<Box<dyn Engine>> {
    let path = CString::new(path.to_str()?).ok()?;
    // SAFETY: path lives through initialization; null selects the sibling IR and cache paths.
    unsafe {
        let mut p = whisper_context_default_params();
        p.use_gpu = false;
        let ctx = Encoder(NonNull::new(whisper_init_from_file_with_params(
            path.as_ptr(),
            p,
        ))?);
        if whisper_ctx_init_openvino_encoder(ctx.0.as_ptr(), null(), c"NPU".as_ptr(), null()) != 0 {
            return None;
        }
        Some(Box::new(ctx))
    }
}
impl Engine for Encoder {
    fn decode(&mut self, audio: &[f32], language: &str, _: bool) -> Option<String> {
        let lang = CString::new(if language.is_empty() {
            "auto"
        } else {
            language
        })
        .ok()?;
        let ctx = self.0.as_ptr();
        // SAFETY: inputs live through the synchronous call. Copy segment text before the next decode.
        unsafe {
            let mut p =
                whisper_full_default_params(whisper_sampling_strategy_WHISPER_SAMPLING_GREEDY);
            p.language = lang.as_ptr();
            p.no_context = true;
            p.print_progress = false;
            p.print_realtime = false;
            if whisper_full(ctx, p, audio.as_ptr(), audio.len().try_into().ok()?) != 0 {
                return None;
            }
            let mut text = String::new();
            for i in 0..whisper_full_n_segments(ctx) {
                let part = whisper_full_get_segment_text(ctx, i);
                if part.is_null() {
                    return None;
                }
                text.push_str(&CStr::from_ptr(part).to_string_lossy());
            }
            Some(text.trim().to_owned())
        }
    }
}
