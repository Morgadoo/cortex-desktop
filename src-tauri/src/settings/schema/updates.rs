//! The Updates section's settings: the version and the automatic check for everyone, the channel,
//! diagnostics and the reset for who asks (R8.49, change `settings-plain-words`).

use super::types::{setting, SettingDef, SettingLevel, SettingValue, SettingsSection};
use SettingLevel::{Advanced, Basic};
use SettingValue::{Action, Choice, Group, Switch};

const UPDATES: Option<SettingsSection> = Some(SettingsSection::Updates);

/// The version of this copy, with "Check now".
pub(super) const VERSION: SettingDef = setting(
    "app-version",
    UPDATES,
    Basic,
    "Version",
    "version number about cortex check for updates now newer upgrade",
    Action,
);

pub(super) const CHECK_AT_START: SettingDef = setting(
    "check-for-updates-at-start",
    UPDATES,
    Basic,
    "Check for updates automatically",
    "update upgrade new version startup automatic check now",
    Switch { default: false },
);

pub(super) const CHANNEL: SettingDef = setting(
    "update-channel",
    UPDATES,
    Advanced,
    "Update channel",
    "updates stable preview beta pre-release releases upgrade version",
    Choice {
        options: &["stable", "preview"],
        default: None,
    },
);

/// Called "Updates and diagnostics" while the updates were in its card.
pub(super) const DIAGNOSTICS: SettingDef = setting(
    "updates-and-diagnostics",
    UPDATES,
    Advanced,
    "Diagnostics",
    "updates and diagnostics privacy telemetry error reports crash bug report file",
    Group,
);

pub(super) const RESET: SettingDef = setting(
    "reset",
    UPDATES,
    Advanced,
    "Reset",
    "reset start over connectors tools configuration danger",
    Action,
);
