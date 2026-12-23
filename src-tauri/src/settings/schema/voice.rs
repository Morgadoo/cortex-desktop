//! The Voice section's settings (R8.49, change `settings-in-order`). Voice had been inside Model
//! since decision B8, when the simple list had few entries; it had become four screens of it.
//! The presets of R7.9 go here too.

use super::types::{setting, SettingDef, SettingLevel, SettingValue, SettingsSection};
use SettingLevel::{Advanced, Basic};
use SettingValue::Group;

const VOICE: Option<SettingsSection> = Some(SettingsSection::Voice);

pub(super) const SPEECH_TO_TEXT: SettingDef = setting(
    "speech-to-text",
    VOICE,
    Basic,
    "Dictation",
    "speech to text audio microphone voice speak whisper transcription stt model",
    Group,
);

pub(super) const TEXT_TO_SPEECH: SettingDef = setting(
    "text-to-speech",
    VOICE,
    Basic,
    "Reading aloud",
    "text to speech audio read voice sound listen tts elevenlabs model",
    Group,
);

pub(super) const VOICE_CONVERSATION: SettingDef = setting(
    "voice-conversation",
    VOICE,
    Advanced,
    "Voice chat",
    "pause silence turn hands-free call talk",
    Group,
);

pub(super) const DICTATION_ANYWHERE: SettingDef = setting(
    "dictation-anywhere",
    VOICE,
    Advanced,
    "Dictation anywhere",
    "dictation hotkey shortcut system-wide global type speech any app whisper",
    Group,
);

pub(super) const WAKE_WORD: SettingDef = setting(
    "wake-word",
    VOICE,
    Advanced,
    "Wake word",
    "hey cortex wake word hands-free always listening voice activation",
    Group,
);

/// Which model of a chat provider hears and reads aloud: the half of "Images and voice" that is
/// about voice.
pub(super) const VOICE_MODELS: SettingDef = setting(
    "voice-models",
    VOICE,
    Advanced,
    "Voice models",
    "images and voice text to speech model provider transcription read aloud openai groq xai",
    Group,
);

/// R7.0: the realtime voice's accent, pt-PT for a Portuguese interface unless written here.
pub(super) const VOICE_INSTRUCTIONS: SettingDef = setting(
    "voice-instructions",
    VOICE,
    Advanced,
    "Voice instructions",
    "accent read aloud realtime voice style portugal brazil pronunciation tts",
    Group,
);
