//! The settings schema: every section of the settings dialog and every setting its search finds,
//! declared once, with a section, a level (basic or advanced), a label, a type with its default,
//! and search keywords. The window's copy (`webview/pages/app/core/generated/settings.ts`) is
//! written from this by `scripts/generate-types.sh`, which also fails CI when the copy is stale;
//! the dialog's navigation and search index are built from that copy.
//!
//! Levels follow report 04 (§1.5, §3.5): what everyone needs is basic, the rest advanced. Nothing
//! acts on a level yet; R2.2 splits the dialog by it.
//!
//! Only tests read this in Rust today (the export and the checks below), hence `#[cfg(test)]` on
//! the module; whatever first reads it in the app (R2.2, `cortex-desktop config`) lifts that.

use serde::Serialize;

use super::DEFAULT_SEARCH_SHORTCUT;

/// A section of the settings dialog, in the navigation's order.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum SettingsSection {
    Profile,
    Providers,
    Audio,
    Permissions,
    General,
    Appearance,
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
    /// The heading above a run of sections.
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
    pub section: SettingsSection,
    pub level: SettingLevel,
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

use SettingLevel::{Advanced, Basic};
use SettingValue::{Action, Choice, Group, Switch, Text};
use SettingsSection::{Appearance, Audio, General, Permissions, Profile, Providers};

const fn section(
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
        level: Basic,
    }
}

const fn setting(
    id: &'static str,
    section: SettingsSection,
    level: SettingLevel,
    label: &'static str,
    keywords: &'static str,
    value: SettingValue,
) -> SettingDef {
    SettingDef {
        id,
        section,
        level,
        label,
        keywords,
        value,
    }
}

pub const SCHEMA: SettingsSchema = SettingsSchema {
    sections: SECTIONS,
    settings: SETTINGS,
};

const SECTIONS: &[SectionDef] = &[
    section(Profile, "Profile", "user", "General settings"),
    section(Providers, "Providers & models", "key", "General settings"),
    section(Audio, "Audio", "mic", "General settings"),
    section(Permissions, "Permissions", "shield", "App settings"),
    section(General, "General", "monitor", "App settings"),
    section(Appearance, "Appearance", "palette", "App settings"),
];

const SETTINGS: &[SettingDef] = &[
    setting(
        "your-profile",
        Profile,
        Basic,
        "Your profile",
        "name about instructions tone personality",
        Group,
    ),
    setting(
        "your-data",
        Profile,
        Basic,
        "Your data",
        "export import backup delete history",
        Action,
    ),
    setting(
        "uploaded-files",
        Profile,
        Advanced,
        "Uploaded files",
        "files attachments images uploads remove search full library",
        Group,
    ),
    setting(
        "shared-links",
        Profile,
        Advanced,
        "Shared links",
        "share link network url stop sharing public page",
        Group,
    ),
    setting(
        "encrypt-data",
        Profile,
        Advanced,
        "Encrypt data",
        "encryption at rest encrypt security privacy keychain disk",
        Group,
    ),
    setting(
        "sync-between-devices",
        Profile,
        Advanced,
        "Sync between devices",
        "sync devices encrypted syncthing dropbox icloud nextcloud onedrive passphrase other computer",
        Group,
    ),
    setting(
        "import-coding-sessions",
        Profile,
        Advanced,
        "Import coding sessions",
        "claude code codex import sessions coding agents",
        Action,
    ),
    setting(
        "storage-and-backups",
        Profile,
        Advanced,
        "Storage and backups",
        "backup restore damaged files recently deleted trash",
        Group,
    ),
    setting(
        "backup-model",
        Providers,
        Advanced,
        "Backup model",
        "fallback failover failure credit down",
        Group,
    ),
    setting(
        "model-profiles",
        Providers,
        Advanced,
        "Model profiles",
        "fast balanced smart private profile tier gateway local model map",
        Group,
    ),
    setting(
        "providers-and-api-keys",
        Providers,
        Basic,
        "Providers and API keys",
        "key openai anthropic mistral xai ollama llama.cpp lm studio model default base url",
        Group,
    ),
    setting(
        "web-search",
        Providers,
        Advanced,
        "Web search",
        "searxng brave tavily engine internet",
        Group,
    ),
    setting(
        "semantic-search",
        Providers,
        Advanced,
        "Semantic search",
        "embeddings libraries vector rag rerank reranker reranking vector database store qdrant minilm built-in",
        Group,
    ),
    setting(
        "acp-agents",
        Providers,
        Advanced,
        "ACP agents",
        "acp agent client protocol zed claude code codex gemini goose coding agents",
        Group,
    ),
    setting(
        "activity-log",
        Profile,
        Advanced,
        "Activity log",
        "audit log export tool calls approvals history csv",
        Group,
    ),
    setting(
        "built-in-models",
        Providers,
        Basic,
        "Built-in models",
        "local offline download qwen llama whisper on device runtime",
        Group,
    ),
    setting(
        "document-extraction",
        Providers,
        Advanced,
        "Document extraction",
        "tika docling extraction ocr pdf documents parser engine",
        Group,
    ),
    setting(
        "images-and-voice",
        Providers,
        Advanced,
        "Images and voice",
        "image generation dall-e text to speech voice model local image server stable diffusion automatic1111 forge draw things",
        Group,
    ),
    setting(
        "speech-to-text",
        Audio,
        Basic,
        "Speech to text",
        "dictation microphone whisper transcription stt",
        Group,
    ),
    setting(
        "text-to-speech",
        Audio,
        Basic,
        "Text to speech",
        "read aloud voice tts elevenlabs",
        Group,
    ),
    setting(
        "voice-conversation",
        Audio,
        Advanced,
        "Voice conversation",
        "pause silence turn hands-free call talk",
        Group,
    ),
    setting(
        "vault",
        Permissions,
        Advanced,
        "Vault",
        "secrets tokens api keys passwords agents environment variables keychain",
        Group,
    ),
    setting(
        "wake-word",
        Audio,
        Advanced,
        "Wake word",
        "hey cortex wake word hands-free always listening voice activation",
        Group,
    ),
    setting(
        "dictation-anywhere",
        Audio,
        Advanced,
        "Dictation anywhere",
        "dictation hotkey shortcut system-wide global type speech any app whisper",
        Group,
    ),
    setting(
        "files",
        Permissions,
        Basic,
        "Files",
        "edit files folders allow",
        Group,
    ),
    setting(
        "terminal",
        Permissions,
        Advanced,
        "Terminal",
        "shell commands run bash",
        Group,
    ),
    setting(
        "your-tools",
        Permissions,
        Advanced,
        "Your tools",
        "custom tools python javascript script",
        Group,
    ),
    setting(
        "functions",
        Permissions,
        Advanced,
        "Functions",
        "functions filters pipes inlet outlet redact block pii model from code",
        Group,
    ),
    setting(
        "computer-use",
        Permissions,
        Advanced,
        "Computer use",
        "screen mouse keyboard screenshot click",
        Group,
    ),
    setting(
        "openapi-servers",
        Permissions,
        Advanced,
        "API tool servers (OpenAPI)",
        "openapi swagger rest tools",
        Group,
    ),
    setting(
        "privacy-filter",
        Permissions,
        Basic,
        "Privacy filter",
        "redact personal data pii",
        Group,
    ),
    setting(
        "mcp-servers",
        Permissions,
        Advanced,
        "MCP servers",
        "mcp connectors model context protocol",
        Group,
    ),
    setting(
        "calendars-and-contacts",
        Permissions,
        Advanced,
        "Calendars and contacts",
        "calendar ics ical contacts vcard vcf google proton outlook icloud schedule agenda",
        Group,
    ),
    setting(
        "hooks",
        Permissions,
        Advanced,
        "Hooks",
        "hooks before after tool call command script block turn end",
        Group,
    ),
    setting(
        "quick-ask-shortcut",
        General,
        Advanced,
        "Quick ask shortcut",
        "global hotkey quick ask bar",
        Text { default: DEFAULT_SEARCH_SHORTCUT },
    ),
    setting(
        "launch-at-startup",
        General,
        Basic,
        "Launch at startup",
        "autostart login",
        Switch { default: false },
    ),
    setting(
        "notify-when-a-reply-is-ready",
        General,
        Basic,
        "Notify when a reply is ready",
        "notification background alert",
        Switch { default: true },
    ),
    setting(
        "suggest-follow-ups",
        General,
        Advanced,
        "Suggest follow-ups",
        "follow up questions suggestions",
        Switch { default: true },
    ),
    setting(
        "open-links-in-app",
        General,
        Advanced,
        "Open links in Cortex’s browser",
        "browser links integrated external open in app web page",
        Switch { default: false },
    ),
    setting(
        "autocomplete-as-you-type",
        General,
        Advanced,
        "Autocomplete as you type",
        "autocomplete suggest complete typing tab continuation",
        Switch { default: false },
    ),
    setting(
        "new-chats-are-temporary",
        General,
        Advanced,
        "New chats are temporary",
        "temporary incognito history",
        Switch { default: false },
    ),
    setting(
        "update-channel",
        General,
        Advanced,
        "Update channel",
        "updates stable preview beta pre-release releases upgrade version",
        Choice { options: &["stable", "preview"], default: None },
    ),
    setting(
        "check-for-updates-at-start",
        General,
        Advanced,
        "Check for updates at start",
        "update upgrade new version startup",
        Switch { default: true },
    ),
    setting(
        "keyboard-shortcuts",
        General,
        Advanced,
        "Keyboard shortcuts",
        "hotkeys keys rebind",
        Group,
    ),
    setting(
        "slack",
        General,
        Advanced,
        "Slack",
        "slack bot socket mode workspace channel message agent",
        Group,
    ),
    setting(
        "discord",
        General,
        Advanced,
        "Discord",
        "discord bot server gateway channel direct message agent",
        Group,
    ),
    setting(
        "voice-orb-colour",
        Audio,
        Advanced,
        "Voice orb colour",
        "voice orb colour color ember accent glow shader",
        Group,
    ),
    setting(
        "telegram",
        General,
        Advanced,
        "Telegram",
        "telegram phone mobile bot channel message agent away remote",
        Group,
    ),
    setting(
        "local-api",
        General,
        Advanced,
        "Local API",
        "openai compatible server port token curl mcp anthropic website widget embed page chat bubble intranet snippet",
        Group,
    ),
    setting(
        "defaults-for-every-chat",
        General,
        Advanced,
        "Defaults for every chat",
        "temperature top-p top_p max tokens reply length model parameters",
        Group,
    ),
    setting(
        "updates-and-diagnostics",
        General,
        Advanced,
        "Updates and diagnostics",
        "privacy telemetry error reports crash updates diagnostics",
        Group,
    ),
    setting(
        "language",
        Appearance,
        Basic,
        "Language",
        "language translate português español français deutsch interface locale",
        Group,
    ),
    setting(
        "vim-keys",
        General,
        Advanced,
        "Vim keys",
        "vim keybindings normal mode editor hjkl modal",
        Switch { default: false },
    ),
    setting(
        "clock",
        General,
        Advanced,
        "Clock",
        "12-hour 24-hour time format am pm",
        Choice { options: &["auto", "24", "12"], default: Some("auto") },
    ),
    setting(
        "theme",
        Appearance,
        Basic,
        "Theme",
        "dark light system mode",
        Choice { options: &["light", "dark", "system"], default: Some("system") },
    ),
    setting(
        "accent-colour",
        Appearance,
        Basic,
        "Accent colour",
        "color colour highlight",
        Group,
    ),
    setting(
        "background-and-palette",
        Appearance,
        Advanced,
        "Background and palette",
        "background colours palette",
        Group,
    ),
    setting(
        "readability",
        Appearance,
        Basic,
        "Readability",
        "text size font zoom scale contrast motion animation accessibility",
        Group,
    ),
    setting(
        "material",
        Appearance,
        Advanced,
        "Material",
        "liquid glass apple translucent blur frosted material solid",
        Choice { options: &["glass", "solid"], default: Some("glass") },
    ),
    setting(
        "emoji",
        Appearance,
        Advanced,
        "Emoji",
        "emoji style microsoft fluent teams 3d flat system",
        Group,
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn find(id: &str) -> &'static SettingDef {
        SCHEMA
            .settings
            .iter()
            .find(|s| s.id == id)
            .unwrap_or_else(|| panic!("no setting {id}"))
    }

    #[test]
    fn every_setting_has_a_declared_section() {
        let sections: Vec<_> = SCHEMA.sections.iter().map(|s| s.id).collect();
        for s in SCHEMA.settings {
            assert!(
                sections.contains(&s.section),
                "{} has an undeclared section",
                s.id
            );
        }
        // And every section shows something.
        for section in &sections {
            assert!(
                SCHEMA.settings.iter().any(|s| s.section == *section),
                "{section:?} has no settings"
            );
        }
        let unique: HashSet<_> = sections.iter().map(|s| format!("{s:?}")).collect();
        assert_eq!(unique.len(), sections.len(), "a section is declared twice");
    }

    #[test]
    fn ids_and_labels_are_unique_and_well_formed() {
        let mut ids = HashSet::new();
        let mut labels = HashSet::new();
        for s in SCHEMA.settings {
            assert!(ids.insert(s.id), "id {} is used twice", s.id);
            assert!(labels.insert(s.label), "label {} is used twice", s.label);
            assert!(
                !s.id.is_empty()
                    && s.id
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "id {} is not kebab-case",
                s.id
            );
            assert!(!s.label.trim().is_empty(), "{} has no label", s.id);
            assert!(!s.keywords.trim().is_empty(), "{} has no keywords", s.id);
            assert_eq!(
                s.keywords,
                s.keywords.to_lowercase(),
                "{}'s keywords are not lower case",
                s.id
            );
        }
    }

    #[test]
    fn a_choice_default_is_one_of_its_options() {
        for s in SCHEMA.settings {
            if let Choice { options, default } = s.value {
                assert!(!options.is_empty(), "{} offers nothing", s.id);
                if let Some(d) = default {
                    assert!(
                        options.contains(&d),
                        "{}'s default {d} is not an option",
                        s.id
                    );
                }
            }
        }
    }

    #[test]
    fn defaults_kept_in_rust_match_the_code() {
        let device = crate::settings::DeviceSettings::default();
        assert!(
            matches!(find("launch-at-startup").value, Switch { default } if default == device.launch_at_startup)
        );
        assert!(
            matches!(find("quick-ask-shortcut").value, Text { default } if default == device.search_shortcut)
        );
        let browser = crate::inapp_browser::Prefs::default();
        assert!(
            matches!(find("open-links-in-app").value, Switch { default } if default == browser.in_app)
        );
        let diagnostics = crate::reporting::DiagnosticsPrefs::default();
        assert!(
            matches!(find("check-for-updates-at-start").value, Switch { default } if default == diagnostics.update_checks)
        );
        // The channel's options are the stored names; its default depends on the build.
        let Choice {
            options,
            default: None,
        } = find("update-channel").value
        else {
            panic!("the update channel is a choice decided at run time");
        };
        let names: Vec<String> = [
            crate::updater::UpdateChannel::Stable,
            crate::updater::UpdateChannel::Preview,
        ]
        .iter()
        .map(|c| {
            serde_json::to_value(c)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
        assert_eq!(options, names);
    }

    /// Report 04 §3.5: Básico holds about fifteen settings. A change to the split is deliberate.
    #[test]
    fn the_basic_level_holds_fourteen_settings() {
        let basic: Vec<_> = SCHEMA
            .settings
            .iter()
            .filter(|s| s.level == Basic)
            .map(|s| s.id)
            .collect();
        assert_eq!(basic.len(), 14, "{basic:?}");
        assert_eq!(find("model-profiles").level, Advanced);
    }

    /// Writes the window's copy of the schema for `scripts/generate-types.sh`, beside the ts-rs
    /// types but in a folder of its own, so it is not joined into `ipc.ts`. Named like ts-rs's
    /// own export tests, which the script runs; without `TS_RS_EXPORT_DIR` it writes nothing.
    #[cfg(feature = "typescript")]
    #[test]
    fn export_bindings_settings_schema() {
        let Some(dir) = std::env::var_os("TS_RS_EXPORT_DIR") else {
            return;
        };
        let dir = std::path::Path::new(&dir).join("schema");
        std::fs::create_dir_all(&dir).unwrap();
        let json = serde_json::to_string_pretty(&SCHEMA).unwrap();
        let ts = format!(
            "// Generated by scripts/generate-types.sh from src-tauri/src/settings/schema.rs; do not edit.\n\n\
             import type {{ SettingsSchema }} from './ipc';\n\n\
             export const SETTINGS_SCHEMA: SettingsSchema = {};\n",
            unquote_keys(&json)
        );
        std::fs::write(dir.join("settings.ts"), ts).unwrap();
    }

    /// `"label": "Profile"` → `label: "Profile"`: the strings scanner (`scripts/ui-strings.mjs`)
    /// sees a property name only when it is not a string itself.
    #[cfg(feature = "typescript")]
    fn unquote_keys(json: &str) -> String {
        let mut out = String::new();
        for line in json.lines() {
            let body = line.trim_start();
            let indent = &line[..line.len() - body.len()];
            let key = body
                .strip_prefix('"')
                .and_then(|rest| rest.split_once("\": "))
                .filter(|(key, _)| key.chars().all(|c| c.is_ascii_alphanumeric()));
            match key {
                Some((key, rest)) => out.push_str(&format!("{indent}{key}: {rest}\n")),
                None => out.push_str(&format!("{line}\n")),
            }
        }
        out.trim_end().to_string()
    }

    #[cfg(feature = "typescript")]
    #[test]
    fn keys_lose_their_quotes_and_values_keep_theirs() {
        let json = "{\n  \"label\": \"A \\\"b\\\": c\",\n  \"options\": [\n    \"x\"\n  ]\n}";
        assert_eq!(
            unquote_keys(json),
            "{\n  label: \"A \\\"b\\\": c\",\n  options: [\n    \"x\"\n  ]\n}"
        );
    }
}
