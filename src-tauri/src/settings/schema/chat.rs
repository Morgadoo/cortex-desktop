//! The Chat section's settings: one switch and one sentence each, all of them basic (R8.49, change
//! `settings-in-order`). They were spread over Profile, Privacy and Appearance.

use super::types::{setting, SettingDef, SettingLevel, SettingValue, SettingsSection};
use SettingLevel::Basic;
use SettingValue::Switch;

const CHAT: Option<SettingsSection> = Some(SettingsSection::Chat);

pub(super) const SUGGEST_FOLLOW_UPS: SettingDef = setting(
    "suggest-follow-ups",
    CHAT,
    Basic,
    "Suggest follow-ups",
    "follow up questions suggestions",
    Switch { default: true },
);

/// Change `answer-widgets-core`: a chart, a timer or key figures in an answer, when they help more
/// than text. On for everyone; turning it off takes the tool out of every request.
pub(super) const ANSWER_WIDGETS: SettingDef = setting(
    "answer-widgets",
    CHAT,
    Basic,
    "Widgets in answers",
    "charts graphs timer clock countdown figures stats cards visual",
    Switch { default: true },
);

pub(super) const AUTOCOMPLETE: SettingDef = setting(
    "autocomplete-as-you-type",
    CHAT,
    Basic,
    "Autocomplete as you type",
    "autocomplete suggest complete typing tab continuation",
    Switch { default: false },
);

pub(super) const TEMPORARY: SettingDef = setting(
    "new-chats-are-temporary",
    CHAT,
    Basic,
    "New chats are temporary",
    "temporary incognito history",
    Switch { default: false },
);

/// The note under the message box. Off by default (the owner, 20/12/2026).
pub(super) const MISTAKES_NOTE: SettingDef = setting(
    "mistakes-note",
    CHAT,
    Basic,
    "Show the “AI can make mistakes” note",
    "disclaimer reminder warning check answers wrong",
    Switch { default: false },
);
