//! Optional local Silero weights. Never fetch a detector as a side effect of recording.
use super::*;
#[derive(Serialize)]
pub struct Activity {
    speaking: bool,
    paused: bool,
}
#[cfg(feature = "local-models")]
#[derive(Default)]
pub(super) struct Detector {
    streams: std::collections::HashMap<String, sherpa_onnx::VoiceActivityDetector>,
}
#[cfg(feature = "local-models")]
impl Detector {
    fn push(&mut self, stream: String, audio: Option<Vec<f32>>) -> Option<Activity> {
        use sherpa_onnx::{SileroVadModelConfig, VadModelConfig, VoiceActivityDetector};
        let Some(samples) = audio else {
            self.streams.remove(&stream);
            return None;
        };
        if samples.len() > 16000 || stream.len() > 64 {
            return None;
        }
        if !self.streams.contains_key(&stream) {
            let path = root().ok()?.join("silero_vad.onnx");
            if !path.is_file() {
                return None;
            }
            let config = VadModelConfig {
                silero_vad: SileroVadModelConfig {
                    model: Some(path.to_string_lossy().into_owned()),
                    threshold: 0.5,
                    min_silence_duration: 0.5,
                    min_speech_duration: 0.15,
                    window_size: 512,
                    max_speech_duration: 15.,
                },
                sample_rate: 16000,
                num_threads: 1,
                provider: Some("cpu".into()),
                ..Default::default()
            };
            if self.streams.len() >= 4 {
                self.streams.clear();
            }
            self.streams
                .insert(stream.clone(), VoiceActivityDetector::create(&config, 20.)?);
        }
        let detector = self.streams.get(&stream)?;
        detector.accept_waveform(&samples);
        let paused = !detector.is_empty();
        while !detector.is_empty() {
            detector.pop();
        }
        Some(Activity {
            speaking: detector.detected(),
            paused,
        })
    }
}
pub(in crate::chat) async fn activity(stream: String, audio: Option<Vec<f32>>) -> Option<Activity> {
    #[cfg(feature = "local-models")]
    {
        tokio::task::spawn_blocking(move || LOCAL_MODELS.detector.lock().ok()?.push(stream, audio))
            .await
            .ok()
            .flatten()
    }
    #[cfg(not(feature = "local-models"))]
    {
        let _ = (stream, audio);
        None
    }
}
