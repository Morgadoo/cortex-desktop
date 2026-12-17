//! Images, audio, video and animation: generation, speech, recording, and the dictation app connection.
//!
//! Each module is re-exported from `chat`, so it is also reachable as `crate::chat::<module>`.
//! Video generation and animations are compiled only with the `media-extra` feature.

#[cfg(feature = "media-extra")]
pub mod animation;
pub mod audio;
pub mod hex;
pub mod media;
pub mod realtime_speech;
pub mod recorder;
pub mod successors;
pub mod video;
#[cfg(feature = "media-extra")]
pub mod videogen;
