//! Images, audio, video and animation: generation, speech and recording.
//!
//! Each module is re-exported from `chat`, so it is also reachable as `crate::chat::<module>`.
//! Video generation and animations are compiled only with the `media-extra` feature.

#[cfg(feature = "media-extra")]
pub mod animation;
pub mod audio;
pub mod media;
pub mod realtime_speech;
pub mod recorder;
pub mod successors;
pub mod video;
pub(crate) mod video_evidence;
#[cfg(feature = "media-extra")]
pub mod videogen;
