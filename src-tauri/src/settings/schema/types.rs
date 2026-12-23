//! The settings schema's vocabulary: what a section and a setting are, their levels and value
//! types, the constructors `schema.rs` lists them with, and the short list of sections. Kept apart
//! from the list of settings, which is one constant slice (the window's copy is generated from it)
//! and so cannot be split.

use serde::Serialize;
use SettingsSection::{
    Agents, Appearance, Chat, Code, Developer, Model, Privacy, Profile, Search, Shortcuts, Updates,
    Voice,
};

/// A section of the settings dialog, in the navigation's order: the basic ones of the
/// canonical vision, then the advanced ones.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum SettingsSection {
    Profile,
    Chat,
    Appearance,
    /// Models and providers.
    Model,
    /// Dictation, reading aloud and voice chat. It replaces decision B8, which kept voice inside
    /// "Modelo" (change `settings-in-order`).
    Voice,
    Privacy,
    /// The version, and whether Cortex looks for a newer one.
    Updates,
    /// How code tasks run. What Cortex may do on this computer is in Privacy.
    Code,
    Search,
    Agents,
    Shortcuts,
    Developer,
}

/// Who a setting is for: everyone (basic), or only with "Show advanced options" on (advanced).
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum SettingLevel {
    Basic,
    Advanced,
}

/// A section's entry in the dialog's navigation.
#[derive(Serialize, Clone, Copy, Debug)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct SectionDef {
    pub id: SettingsSection,
    /// The English text, which is also its key in the translation catalogue.
    pub label: &'static str,
    /// An icon name from `ui/icons.ts`.
    pub icon: &'static str,
    /// The heading above a run of sections; empty for the basic ones, which have none.
    pub group: &'static str,
    pub level: SettingLevel,
}

/// What kind of value a setting is, and its value when nothing is stored.
#[derive(Serialize, Clone, Copy, Debug)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum SettingValue {
    Switch {
        default: bool,
    },
    /// One of a fixed set; `None` when the default is decided at run time.
    Choice {
        options: &'static [&'static str],
        default: Option<&'static str>,
    },
    Text {
        default: &'static str,
    },
    /// A whole number between `min` and `max`.
    Number {
        default: u32,
        min: u32,
        max: u32,
    },
    /// A card of several values (the provider list, readability): no single default.
    Group,
    /// Something to do rather than a value kept (export, import).
    Action,
}

/// One setting, or one card of settings, as the search finds it.
#[derive(Serialize, Clone, Copy, Debug)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct SettingDef {
    /// Stable and unique across sections, so a setting can be named without its label.
    pub id: &'static str,
    /// `None` for a control of the dialog itself rather than of a section (the switch at the foot
    /// of the navigation).
    pub section: Option<SettingsSection>,
    pub level: SettingLevel,
    /// Only for people who know how Cortex works inside: drawn in a closed group, "For
    /// specialists", at the end of its section.
    pub specialist: bool,
    /// The English text of its card heading or row, which is also its key in the translation
    /// catalogue; the search opens the section at the heading that starts with it.
    pub label: &'static str,
    /// Other words for it, lower case, separated by spaces.
    pub keywords: &'static str,
    pub value: SettingValue,
}

/// The whole schema: sections in navigation order, settings in the order the search lists them.
#[derive(Serialize, Clone, Copy, Debug)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct SettingsSchema {
    pub sections: &'static [SectionDef],
    pub settings: &'static [SettingDef],
}

/// A basic section: always in the navigation, under no heading.
const fn basic(id: SettingsSection, label: &'static str, icon: &'static str) -> SectionDef {
    SectionDef {
        id,
        label,
        icon,
        group: "",
        level: SettingLevel::Basic,
    }
}

/// An advanced section: in the navigation only with "Show advanced options" on.
const fn advanced(
    id: SettingsSection,
    label: &'static str,
    icon: &'static str,
    group: &'static str,
) -> SectionDef {
    SectionDef {
        id,
        label,
        icon,
        group,
        level: SettingLevel::Advanced,
    }
}

/// The dialog's sections, in the navigation's order: the basic ones, then the advanced ones
/// under their heading.
pub(super) const SECTIONS: &[SectionDef] = &[
    basic(Profile, "Profile", "user"),
    basic(Chat, "Chat", "chat"),
    basic(Appearance, "Appearance", "palette"),
    basic(Model, "Model", "sparkle"),
    basic(Voice, "Voice", "mic"),
    basic(Privacy, "Privacy & permissions", "shield"),
    basic(Updates, "Updates", "download"),
    advanced(Code, "Code tasks", "terminal", "Advanced"),
    advanced(Search, "Search and documents", "search", "Advanced"),
    advanced(Agents, "Agents and automation", "workflow", "Advanced"),
    advanced(Shortcuts, "Shortcuts and keyboard", "bolt", "Advanced"),
    advanced(Developer, "Developer", "code", "Advanced"),
];

/// One setting's definition.
pub(super) const fn setting(
    id: &'static str,
    section: Option<SettingsSection>,
    level: SettingLevel,
    label: &'static str,
    keywords: &'static str,
    value: SettingValue,
) -> SettingDef {
    SettingDef {
        id,
        section,
        level,
        specialist: false,
        label,
        keywords,
        value,
    }
}

/// `def`, folded away: choosing it well needs knowledge of how Cortex works inside, and its
/// default suits everyone else (change `settings-plain-words`, D6).
pub(super) const fn specialist(def: SettingDef) -> SettingDef {
    SettingDef {
        specialist: true,
        ..def
    }
}

pub(super) const APPROVE_OUTSIDE_RUNS: SettingDef = setting(
    "approve-outside-runs",
    Some(SettingsSection::Agents),
    SettingLevel::Advanced,
    "Answer terminal approvals in the app",
    "activity terminal approvals notifications outside runs",
    SettingValue::Switch { default: true },
);

pub(super) const ASK_MORE_OFTEN: SettingDef = setting(
    "code-ask-more",
    Some(SettingsSection::Code),
    SettingLevel::Advanced,
    "Ask more often",
    "code automatic approvals sandbox strict",
    SettingValue::Switch { default: false },
);

/// The owner's default is one question for each chat (change `automatic-scope`).
pub(super) const WITHOUT_ISOLATION: SettingDef = setting(
    "code-without-isolation",
    Some(SettingsSection::Code),
    SettingLevel::Advanced,
    "When work cannot be isolated",
    "sandbox isolation container bubblewrap ask once chat never approved folders automatic commands files computer",
    SettingValue::Choice {
        options: &["chat", "never"],
        default: Some("chat"),
    },
);

pub(super) const SUGGEST_ACTIONS: SettingDef = setting(
    "suggest-actions",
    Some(Chat),
    SettingLevel::Basic,
    "Suggest actions while typing",
    "chat composer cards local",
    SettingValue::Switch { default: true },
);
