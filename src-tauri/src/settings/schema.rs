//! The settings schema: every section of the settings dialog and every setting its search finds,
//! declared once, with a section, a level (basic or advanced), a label, a type with its default,
//! and search keywords. The window's copy (`webview/pages/app/core/generated/settings.ts`) is
//! written from this by `scripts/generate-types.sh`, which also fails CI when the copy is stale;
//! the dialog's navigation and search index are built from that copy.
//!
//! Levels follow report 04 (§1.5, §3.5): what everyone needs is basic, the rest advanced. The
//! dialog shows the four basic sections and their basic settings (fifteen, with the "Show advanced
//! options" switch), and the rest only with that switch on, or when asked for one section or found
//! by the search. Connections (web search, MCP, calendars, messengers…) are not settings: they
//! are set up in Ligações (R2.8, `pages/connections.ts`).
//!
//! Only tests read this in Rust today (the export and the checks below), hence `#[cfg(test)]` on
//! the module; the levels are applied in the window, from its generated copy. Whatever first reads
//! it in the app (`cortex-desktop config`) lifts that.

use super::DEFAULT_SEARCH_SHORTCUT;

mod types;

pub use types::*;
use types::{setting, SECTIONS};

use SettingLevel::{Advanced, Basic};
use SettingValue::{Action, Choice, Group, Number, Switch, Text};
use SettingsSection::{
    Agents, Appearance, Developer, Model, Privacy, Profile, Search, Shortcuts, Tools, Updates,
};

pub const SCHEMA: SettingsSchema = SettingsSchema {
    sections: SECTIONS,
    settings: SETTINGS,
};

const SETTINGS: &[SettingDef] = &[
    setting(
        "your-profile",
        Some(Profile),
        Basic,
        "Your profile",
        "name about instructions tone personality",
        Group,
    ),
    setting(
        "notify-when-a-reply-is-ready",
        Some(Profile),
        Basic,
        "Notify when a reply is ready",
        "notification background alert",
        Switch { default: true },
    ),
    setting(
        "launch-at-startup",
        Some(Profile),
        Basic,
        "Launch at startup",
        "autostart login",
        Switch { default: false },
    ),
    setting(
        "suggest-follow-ups",
        Some(Profile),
        Advanced,
        "Suggest follow-ups",
        "follow up questions suggestions",
        Switch { default: true },
    ),
    // Change `answer-widgets-core`: a chart, a timer or key figures in an answer, when they help
    // more than text. On for everyone; turning it off takes the tool out of every request.
    setting(
        "answer-widgets",
        Some(Profile),
        Advanced,
        "Widgets in answers",
        "charts graphs timer clock countdown figures stats cards visual",
        Switch { default: true },
    ),
    setting(
        "autocomplete-as-you-type",
        Some(Profile),
        Advanced,
        "Autocomplete as you type",
        "autocomplete suggest complete typing tab continuation",
        Switch { default: false },
    ),
    // Shows the Code entry (R2.7). Advanced to keep the basic level small; the search and
    // Profile's "Show advanced options for this section" reach it, and the welcome asks it.
    setting(
        "i-m-a-programmer",
        Some(Profile),
        Advanced,
        "I’m a programmer",
        "programmer developer coding code repository git sidebar",
        Switch { default: false },
    ),
    setting(
        "sync-between-devices",
        Some(Profile),
        Advanced,
        "Sync between devices",
        "sync devices encrypted syncthing dropbox icloud nextcloud onedrive passphrase other computer",
        Group,
    ),
    // The first-run welcome again (R2.9): where you work, a service, your profile.
    setting(
        "set-up-again",
        Some(Profile),
        Advanced,
        "Welcome",
        "welcome set up again first run onboarding wizard start over",
        Action,
    ),
    setting(
        "language",
        Some(Appearance),
        Basic,
        "Language",
        "language translate português español français deutsch interface locale",
        Group,
    ),
    setting(
        "theme",
        Some(Appearance),
        Basic,
        "Theme",
        "dark light system mode",
        Choice { options: &["light", "dark", "system"], default: Some("system") },
    ),
    setting(
        "readability",
        Some(Appearance),
        Basic,
        "Readability",
        "text size font zoom scale contrast accessibility transparency opaque",
        Group,
    ),
    setting(
        "accent-colour",
        Some(Appearance),
        Basic,
        "Accent colour",
        "color colour highlight",
        Group,
    ),
    setting(
        "background-and-palette",
        Some(Appearance),
        Advanced,
        "Background and palette",
        "background colours palette",
        Group,
    ),
    setting(
        "material",
        Some(Appearance),
        Advanced,
        "Material",
        "liquid glass apple translucent blur frosted material solid transparent intensity",
        Choice { options: &["glass", "solid"], default: Some("glass") },
    ),
    // How much the interface moves (motion-and-streaming): "auto" follows the system's
    // reduce-motion setting; the window applies it (theme/appearance.ts `resolveMotion`).
    setting(
        "animations",
        Some(Appearance),
        Advanced,
        "Animations",
        "animation motion reduce movement transitions fade streaming text accessibility",
        Choice { options: &["auto", "full", "reduced", "off"], default: Some("auto") },
    ),
    // The animation that shows while the app thinks or works (activity-loaders D4), everywhere
    // it waits (ui/activity.ts). Deriva is the owner's choice; the others are there to pick.
    setting(
        "loading-animation",
        Some(Appearance),
        Basic,
        "Loading animation",
        "loading animation loader spinner indicator thinking dots drift orbit sync matrix sigma activity",
        Choice { options: &["drift", "orbit", "sync", "matrix", "sigma"], default: Some("drift") },
    ),
    setting(
        "home-sections",
        Some(Appearance),
        Advanced,
        "Start screen",
        "home start screen today hoje sections projects results calendar scheduled",
        Group,
    ),
    setting(
        "providers-and-api-keys",
        Some(Model),
        Basic,
        "Providers and API keys",
        "key openai anthropic mistral xai ollama llama.cpp lm studio model default base url",
        Group,
    ),
    setting(
        "built-in-models",
        Some(Model),
        Basic,
        "Built-in models",
        "local offline download qwen llama whisper on device runtime this computer can run hardware memory startup test",
        Group,
    ),
    setting(
        "speech-to-text",
        Some(Model),
        Basic,
        "Speech to text",
        "dictation microphone whisper transcription stt",
        Group,
    ),
    setting(
        "text-to-speech",
        Some(Model),
        Basic,
        "Text to speech",
        "read aloud voice tts elevenlabs",
        Group,
    ),
    setting(
        "model-profiles",
        Some(Model),
        Advanced,
        "Model profiles",
        "fast balanced smart private profile tier gateway local model map",
        Group,
    ),
    // Privado blocks every destination outside this computer (`chat/models/egress.rs`); this
    // lets web search through the chosen engine, and nothing else. Off: the doubt→setting rule.
    setting(
        "private-internet-search",
        Some(Model),
        Advanced,
        "In Private, allow internet search",
        "private privado web search internet engine offline local allow block",
        Switch { default: false },
    ),
    // Audit C10: turning Privado off from a "Not sent" card used to send the message at once.
    // Now it only turns it off, and the card offers to send it to the named provider; this puts
    // back the one click. Kept in the window's preferences (`cortex.privateOffSends`), off.
    setting(
        "private-off-sends",
        Some(Model),
        Advanced,
        "Turning off Private in a refused message also sends it",
        "private privado turn off send cloud refused not sent one click",
        Switch { default: false },
    ),
    // R5.3: where the built-in models run; "Automático" unless chosen here.
    setting(
        "device-for-local-models",
        Some(Model),
        Advanced,
        "Device for local models",
        "device gpu graphics card vram cuda vulkan metal processor cpu automatic hardware",
        Group,
    ),
    // R5.4: where the hardware table names two models, the recommended one unless chosen here.
    setting(
        "local-model-per-profile",
        Some(Model),
        Advanced,
        "Local model for each profile",
        "local model fast balanced smart alternative gemma qwen minicpm hardware table private",
        Group,
    ),
    // R5.11: the Decisor's local model, per computer. The local chat model (R5.7's reader) by
    // default, as measured; Laya, faster and less accurate, and "off" one choice away (the
    // owner's rule). R5.13 adds "vectors": harrier centroids first for routing. Saved with
    // `chat_set_decisor_model`.
    setting(
        "decisor-model",
        Some(Model),
        Advanced,
        "Decisor model",
        "decisor laya decision router routing privacy risk approval local model generative off vectors harrier fast",
        Choice {
            options: &["generative", "vectors", "laya", "off"],
            default: Some("generative"),
        },
    ),
    setting(
        "backup-model",
        Some(Model),
        Advanced,
        "Backup model",
        "fallback failover failure credit down",
        Group,
    ),
    // Change `agent-computer-ux`: a price for a model the catalog does not price (a gateway's),
    // so budgets count real money. Saved with `chat_set_model_price`.
    setting(
        "model-prices",
        Some(Model),
        Advanced,
        "Model prices",
        "price cost budget gateway dollars per million tokens unknown estimate",
        Group,
    ),
    setting(
        "images-and-voice",
        Some(Model),
        Advanced,
        "Images and voice",
        "image generation dall-e text to speech voice model local image server stable diffusion automatic1111 forge draw things",
        Group,
    ),
    setting(
        "defaults-for-every-chat",
        Some(Model),
        Advanced,
        "Defaults for every chat",
        "temperature top-p top_p max tokens reply length model parameters",
        Group,
    ),
    setting(
        "voice-conversation",
        Some(Model),
        Advanced,
        "Voice chat",
        "pause silence turn hands-free call talk",
        Group,
    ),
    // R7.0: the realtime voice's accent, pt-PT for a Portuguese interface unless written here.
    setting(
        "voice-instructions",
        Some(Model),
        Advanced,
        "Voice instructions",
        "accent read aloud realtime voice style portugal brazil pronunciation tts",
        Group,
    ),
    setting(
        "wake-word",
        Some(Model),
        Advanced,
        "Wake word",
        "hey cortex wake word hands-free always listening voice activation",
        Group,
    ),
    setting(
        "files",
        Some(Privacy),
        Basic,
        "Files",
        "edit files folders allow",
        Group,
    ),
    setting(
        "privacy-filter",
        Some(Privacy),
        Basic,
        "Privacy filter",
        "redact personal data pii",
        Group,
    ),
    setting(
        "your-data",
        Some(Privacy),
        Basic,
        "Your data",
        "export import backup delete history",
        Action,
    ),
    setting(
        "uploaded-files",
        Some(Privacy),
        Advanced,
        "Uploaded files",
        "files attachments images uploads remove search full library",
        Group,
    ),
    setting(
        "shared-links",
        Some(Privacy),
        Advanced,
        "Shared links",
        "share link network url stop sharing public page",
        Group,
    ),
    setting(
        "encrypt-data",
        Some(Privacy),
        Advanced,
        "Encrypt data",
        "encryption at rest encrypt security privacy keychain disk",
        Group,
    ),
    // R5.10: which models may read a new artifact. Internal (any model) is the envelope's
    // default; a cautious person makes everything confidential (models on this computer only).
    setting(
        "classification-of-new-artifacts",
        Some(Privacy),
        Advanced,
        "Classification of new artifacts",
        "classification confidential internal public restricted artifacts canvas cloud local private model",
        Choice {
            options: &["public", "internal", "confidential", "restricted"],
            default: Some("internal"),
        },
    ),
    // R6.10, decision B13: an app with both the model and a Ligação can pass text a Ligação
    // returned to the model (prompt injection), so the two together are off unless chosen.
    setting(
        "apps-model-with-ligacoes",
        Some(Privacy),
        Advanced,
        "Apps may use the model and tools together",
        "apps mini app model connections ligações mcp prompt injection advanced both together",
        Switch { default: false },
    ),
    // R6.11: the one audit record of what the AI did. Advanced, as report 04 put it (Avançado →
    // Diagnóstico); "Your data" opens it for everyone.
    setting(
        "activity-log",
        Some(Privacy),
        Advanced,
        "Activity log",
        "audit log export tool calls approvals history csv json lines cloud sent egress hash chain verify agent runs",
        Group,
    ),
    // 90 days by default (report 09 §6.6); the owner's rule makes the other answers an option.
    setting(
        "activity-log-retention",
        Some(Privacy),
        Advanced,
        "Keep activity for",
        "audit log retention days keep delete old entries forever year",
        Choice {
            options: &["30", "90", "365", "forever"],
            default: Some("90"),
        },
    ),
    setting(
        "allowed-in-chats",
        Some(Privacy),
        Advanced,
        "Allowed in chats",
        "always allow approve grant revoke permission tool chat without asking",
        Group,
    ),
    // R6.10: a live panel's tool, set to run without asking, still asks after the chat read
    // outside content, as the model's calls do, unless the person extends "Always allow" to it.
    setting(
        "always-allow-live-panels",
        Some(Privacy),
        Advanced,
        "“Always allow” also covers live panels",
        "always allow live panel mini app interface refresh ask approval untrusted advanced",
        Switch { default: false },
    ),
    setting(
        "recently-deleted",
        Some(Privacy),
        Basic,
        "Recently deleted",
        "trash bin restore undo deleted chats conversations",
        Group,
    ),
    setting(
        "storage-and-backups",
        Some(Privacy),
        Advanced,
        "Storage and backups",
        "backup restore damaged files",
        Group,
    ),
    // How a chat outside Code decides about changes (R0.8): the mode pill is Code's only, and a
    // chat asks before acting unless the person chose otherwise. Advanced: the safe default suits
    // everyone; the choice is for someone who wants fewer questions.
    setting(
        "chat-approval",
        Some(Privacy),
        Advanced,
        "Changes in chats",
        "approval mode ask before acting permissions safe act on its own chat",
        Choice {
            options: &["ask", "auto"],
            default: Some("ask"),
        },
    ),
    setting(
        "new-chats-are-temporary",
        Some(Privacy),
        Advanced,
        "New chats are temporary",
        "temporary incognito history",
        Switch { default: false },
    ),
    setting(
        "terminal",
        Some(Tools),
        Advanced,
        "Terminal",
        "shell commands run bash",
        Group,
    ),
    // How many code tasks' turns run at once; more wait in a queue (R3.3). Advanced: the
    // default suits everyone, and only someone running many tasks changes it.
    setting(
        "code-tasks-at-once",
        Some(Tools),
        Advanced,
        "Code tasks running at once",
        "code tasks parallel concurrent limit queue worktrees running at once",
        Number {
            default: 3,
            min: 1,
            max: 10,
        },
    ),
    // Where a code task's commands run (R6.9): their network and their container image.
    // Advanced: the defaults (the agent's network rule; the agent workbench's image, else a
    // Fedora pinned by digest) suit everyone; the owner's rule makes the other answers options.
    setting(
        "task-commands-network",
        Some(Tools),
        Advanced,
        "Network for code task commands",
        "container podman bubblewrap sandbox internet offline network code tasks commands shell",
        Choice {
            options: &["agent", "always"],
            default: Some("agent"),
        },
    ),
    setting(
        "task-commands-image",
        Some(Tools),
        Advanced,
        "Container image for code task commands",
        "container podman image fedora sandbox isolation code tasks commands shell",
        // Empty: the agent workbench's image when it is built, else a plain Fedora.
        Text { default: "" },
    ),
    // With only the plain image, offline commands use this computer's programs under
    // bubblewrap, so the project's tests run (change `code-run-in-worktree`, D2).
    setting(
        "task-commands-programs",
        Some(Tools),
        Advanced,
        "Programs for code task commands",
        "container podman bubblewrap python node tests programs toolchain code tasks commands shell",
        Choice {
            options: &["computer", "image"],
            default: Some("computer"),
        },
    ),
    // Where a code task's background commands run (change `sandboxed-background`, D3): in the
    // task's sandbox by default; on this computer, asking each time, for a dev server to open
    // in the browser.
    setting(
        "task-background-commands",
        Some(Tools),
        Advanced,
        "Background commands in code tasks",
        "background dev server watcher sandbox bubblewrap this computer code tasks commands terminal",
        Choice {
            options: &["sandbox", "computer"],
            default: Some("sandbox"),
        },
    ),
    // How far one turn of a code task may go (change `dogfood-fixes-1`): steps, cost and time.
    setting(
        "task-turn-limits",
        Some(Tools),
        Advanced,
        "Limits of a code task’s turn",
        "steps limit cost budget money time minutes turn code tasks long running stop",
        Group,
    ),
    setting(
        "computer-use",
        Some(Tools),
        Advanced,
        "Computer use",
        "screen mouse keyboard screenshot click agent machine irreversible review pause countdown",
        Group,
    ),
    setting(
        "always-allowed-tools",
        Some(Tools),
        Advanced,
        "Always allowed tools",
        "approve allow trust without asking permission tools",
        Group,
    ),
    // Sending messages and paying ask in every mode, scheduled runs included (R5.9). Advanced:
    // the default (the Decisor asks in Full auto and Edits on its own) suits most people; the
    // owner's rule is that a choice with several valid answers becomes an option.
    setting(
        "always-ask-to-send",
        Some(Tools),
        Advanced,
        "Always ask before sending messages and paying",
        "approve approval email message send pay payment purchase scheduled tasks confirm",
        Switch { default: false },
    ),
    // Audit M4: by default the occasional built-in tools load when the model asks for them, so
    // a plain "Olá" is small; this sends them all with every request, as before.
    setting(
        "send-all-tools",
        Some(Tools),
        Advanced,
        "Send every tool with each request",
        "tools definitions tokens cost request size lean load on demand find tools",
        Switch { default: false },
    ),
    setting(
        "restore-points",
        Some(Tools),
        Advanced,
        "Restore points",
        "checkpoints undo go back revert code tasks worktree keep",
        Group,
    ),
    setting(
        "open-links-in-app",
        Some(Tools),
        Advanced,
        "Open links in Cortex’s browser",
        "browser links integrated external open in app web page",
        Switch { default: false },
    ),
    setting(
        "semantic-search",
        Some(Search),
        Advanced,
        "Semantic search",
        "embeddings libraries vector rag rerank reranker reranking vector database store qdrant minilm built-in",
        Group,
    ),
    setting(
        "document-extraction",
        Some(Search),
        Advanced,
        "Document extraction",
        "tika docling extraction ocr pdf documents parser engine",
        Group,
    ),
    setting(
        "agent-workbench",
        Some(Agents),
        Advanced,
        "Agent workbench",
        "workbench container podman sandbox run code python gpu",
        Group,
    ),
    // The agent wizard may put a description's unclear hints to the local model the app already
    // serves (R6.7); never the cloud. The owner's rule: several valid behaviours, the user picks.
    // Kept in the window's preferences (`cortex.agentNeedsLocalModel`) and sent with each request.
    setting(
        "agent-needs-local-model",
        Some(Agents),
        Advanced,
        "Understand unclear agent descriptions with the local model",
        "agent wizard new agent connections detect local model decisor private",
        Switch { default: true },
    ),
    // The Activity list (R6.18) approves simple steps from its row; off, every approval opens
    // its card. The owner's rule: two valid behaviours, the recommended default and a setting.
    // Kept in the window's preferences (`cortex.approveFromActivity`).
    setting(
        "approve-from-activity",
        Some(Agents),
        Advanced,
        "Approve simple steps from the Activity list",
        "activity needs you approve approval inline list agents runs",
        Switch { default: true },
    ),
    // Kept in the window's preferences (`cortex.showOutsideRuns`), R6.25.
    setting(
        "show-outside-runs",
        Some(Agents),
        Advanced,
        "Show runs started outside the app",
        "activity terminal command line headless running live runs outside routines",
        Switch { default: true },
    ),
    setting(
        "vault",
        Some(Agents),
        Advanced,
        "Vault",
        "secrets tokens api keys passwords agents environment variables keychain",
        Group,
    ),
    setting(
        "quick-ask-shortcut",
        Some(Shortcuts),
        Advanced,
        "Quick ask shortcut",
        "global hotkey quick ask bar",
        Text { default: DEFAULT_SEARCH_SHORTCUT },
    ),
    setting(
        "keyboard-shortcuts",
        Some(Shortcuts),
        Advanced,
        "Keyboard shortcuts",
        "hotkeys keys rebind",
        Group,
    ),
    setting(
        "esc-stops-reply",
        Some(Shortcuts),
        Advanced,
        "Esc stops a reply",
        "escape stop cancel interrupt answer streaming generation",
        Switch { default: true },
    ),
    setting(
        "vim-keys",
        Some(Shortcuts),
        Advanced,
        "Vim keys",
        "vim keybindings normal mode editor hjkl modal",
        Switch { default: false },
    ),
    setting(
        "dictation-anywhere",
        Some(Shortcuts),
        Advanced,
        "Dictation anywhere",
        "dictation hotkey shortcut system-wide global type speech any app whisper",
        Group,
    ),
    setting(
        "updates-and-diagnostics",
        Some(Updates),
        Advanced,
        "Updates and diagnostics",
        "privacy telemetry error reports crash updates diagnostics",
        Group,
    ),
    setting(
        "update-channel",
        Some(Updates),
        Advanced,
        "Update channel",
        "updates stable preview beta pre-release releases upgrade version",
        Choice { options: &["stable", "preview"], default: None },
    ),
    setting(
        "check-for-updates-at-start",
        Some(Updates),
        Advanced,
        "Check for updates automatically",
        "update upgrade new version startup automatic check now",
        Switch { default: false },
    ),
    setting(
        "reset",
        Some(Updates),
        Advanced,
        "Reset",
        "reset start over connectors tools configuration danger",
        Action,
    ),
    setting(
        "your-tools",
        Some(Developer),
        Advanced,
        "Your tools",
        "custom tools script javascript write own tool mcp",
        Group,
    ),
    setting(
        "hooks",
        Some(Developer),
        Advanced,
        "Hooks",
        "hooks before after tool call command script block turn end message answer filter redact pii functions",
        Group,
    ),
    setting(
        "local-api",
        Some(Developer),
        Advanced,
        "Local API",
        "openai compatible server port token curl mcp anthropic ollama confidential libraries",
        Group,
    ),
    setting(
        "acp-agents",
        Some(Developer),
        Advanced,
        "ACP agents",
        "acp agent client protocol zed claude code codex gemini goose coding agents",
        Group,
    ),
    setting(
        "import-coding-sessions",
        Some(Developer),
        Advanced,
        "Import coding sessions",
        "claude code codex import sessions coding agents",
        Action,
    ),
    // A control of the dialog itself, at the foot of its navigation, not of a section.
    setting(
        "show-advanced-options",
        None,
        Basic,
        "Show advanced options",
        "advanced expert more options simple basic mode",
        Switch { default: false },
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
            if let Some(section) = s.section {
                assert!(
                    sections.contains(&section),
                    "{} has an undeclared section",
                    s.id
                );
            }
        }
        // And every section shows something.
        for section in &sections {
            assert!(
                SCHEMA.settings.iter().any(|s| s.section == Some(*section)),
                "{section:?} has no settings"
            );
        }
        let unique: HashSet<_> = sections.iter().collect();
        assert_eq!(unique.len(), sections.len(), "a section is declared twice");
        // Only the switch at the foot of the navigation belongs to no section.
        let loose: Vec<_> = SCHEMA
            .settings
            .iter()
            .filter(|s| s.section.is_none())
            .map(|s| s.id)
            .collect();
        assert_eq!(loose, ["show-advanced-options"]);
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
    fn a_number_default_is_in_its_range() {
        for s in SCHEMA.settings {
            if let Number { default, min, max } = s.value {
                assert!(min <= default && default <= max, "{}'s default", s.id);
            }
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
        let account = crate::settings::AccountSettings::default();
        assert!(
            matches!(find("always-ask-to-send").value, Switch { default } if default == account.always_ask_to_send)
        );
        assert!(
            matches!(find("send-all-tools").value, Switch { default } if default == account.send_all_tools)
        );
        assert!(
            matches!(find("answer-widgets").value, Switch { default } if default == !account.answer_widgets_off)
        );
        let browser = crate::inapp_browser::Prefs::default();
        assert!(
            matches!(find("open-links-in-app").value, Switch { default } if default == browser.in_app)
        );
        let tasks = crate::chat::code::TaskSettings::default();
        let (low, high) = crate::chat::code::MAX_RUNNING_RANGE;
        assert!(
            matches!(find("code-tasks-at-once").value, Number { default, min, max } if default == tasks.max_running && (min, max) == (low, high))
        );
        // R6.10 (B13): the model and tools together stay off for an app until chosen.
        let privacy = crate::chat::privacy::PrivacySettings::default();
        assert!(
            matches!(find("apps-model-with-ligacoes").value, Switch { default } if default == privacy.apps_model_with_connections && !default)
        );
        assert!(
            matches!(find("always-allow-live-panels").value, Switch { default } if default == privacy.always_allow_live_panels && !default)
        );
        assert!(
            matches!(find("task-commands-image").value, Text { default } if default.is_empty() && tasks.configured_image().is_none())
        );
        let network = serde_json::to_value(tasks.shell_network).unwrap();
        assert!(
            matches!(find("task-commands-network").value, Choice { options, default: Some(default) } if network == default && options.iter().all(|o| serde_json::from_value::<crate::chat::code::ShellNetwork>(serde_json::json!(o)).is_ok()))
        );
        let programs = serde_json::to_value(tasks.shell_programs).unwrap();
        assert!(
            matches!(find("task-commands-programs").value, Choice { options, default: Some(default) } if programs == default && options.iter().all(|o| serde_json::from_value::<crate::chat::code::ShellPrograms>(serde_json::json!(o)).is_ok()))
        );
        let background = serde_json::to_value(tasks.background).unwrap();
        assert!(
            matches!(find("task-background-commands").value, Choice { options, default: Some(default) } if background == default && options.iter().all(|o| serde_json::from_value::<crate::chat::code::TaskBackground>(serde_json::json!(o)).is_ok()))
        );
        let diagnostics = crate::reporting::DiagnosticsPrefs::default();
        assert!(
            matches!(find("check-for-updates-at-start").value, Switch { default } if default == diagnostics.update_checks)
        );
        let profiles = crate::chat::profiles::ProfileSettings::default();
        assert!(
            matches!(find("private-internet-search").value, Switch { default } if default == profiles.private_web_search)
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
        // R5.10: the classification of new artifacts, by its stored names.
        use cortex_artifacts::Classification;
        let privacy = crate::chat::privacy::PrivacySettings::default();
        let name = |c: Classification| {
            serde_json::to_value(c)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string()
        };
        let Choice { options, default } = find("classification-of-new-artifacts").value else {
            panic!("the classification of new artifacts is a choice");
        };
        assert_eq!(
            default.map(str::to_string),
            Some(name(privacy.default_classification))
        );
        let levels = [
            Classification::Public,
            Classification::Internal,
            Classification::Confidential,
            Classification::Restricted,
        ];
        assert_eq!(options, levels.map(name));
        // R5.11: "Modelo do Decisor", by its stored names.
        use crate::chat::local_models::device::DecisorModel;
        let Choice { options, default } = find("decisor-model").value else {
            panic!("the Decisor's model is a choice");
        };
        let stored = |m: DecisorModel| serde_json::to_value(m).unwrap();
        assert_eq!(
            default.map(serde_json::Value::from),
            Some(stored(DecisorModel::default()))
        );
        let all = [
            DecisorModel::Generative,
            DecisorModel::Vectors,
            DecisorModel::Laya,
            DecisorModel::Off,
        ];
        assert_eq!(
            options
                .iter()
                .map(|o| serde_json::Value::from(*o))
                .collect::<Vec<_>>(),
            all.map(stored)
        );
    }

    /// The canonical vision: Básico has four sections (Perfil, Aparência, Modelo, Privacidade e
    /// permissões); everything else is advanced.
    #[test]
    fn the_basic_sections_are_the_four_of_the_canonical_vision() {
        let basic: Vec<_> = SCHEMA
            .sections
            .iter()
            .filter(|s| s.level == Basic)
            .map(|s| s.id)
            .collect();
        assert_eq!(basic, [Profile, Appearance, Model, Privacy]);
        // In the navigation's order: the basic sections first, under no heading.
        let first_advanced = SCHEMA
            .sections
            .iter()
            .position(|s| s.level == Advanced)
            .unwrap();
        assert_eq!(first_advanced, basic.len());
        for s in SCHEMA.sections {
            assert_eq!(s.group.is_empty(), s.level == Basic, "{:?}'s heading", s.id);
        }
    }

    /// Report 04 §3.5: Básico holds about fifteen settings. A change to the split is deliberate:
    /// "recently-deleted" joined it, as the delete dialog sends people there (UX audit U1-05);
    /// "loading-animation" too, as the owner wants it in plain sight (activity-loaders D4).
    #[test]
    fn the_basic_level_holds_about_fifteen_settings() {
        let basic: Vec<_> = SCHEMA
            .settings
            .iter()
            .filter(|s| s.level == Basic)
            .map(|s| s.id)
            .collect();
        assert_eq!(
            basic,
            [
                "your-profile",
                "notify-when-a-reply-is-ready",
                "launch-at-startup",
                "language",
                "theme",
                "readability",
                "accent-colour",
                "loading-animation",
                "providers-and-api-keys",
                "built-in-models",
                "speech-to-text",
                "text-to-speech",
                "files",
                "privacy-filter",
                "your-data",
                "recently-deleted",
                "show-advanced-options",
            ]
        );
        assert_eq!(find("model-profiles").level, Advanced);
        // Voice is inside Model (decision B8).
        assert_eq!(find("speech-to-text").section, Some(Model));
        assert_eq!(find("text-to-speech").section, Some(Model));
    }

    /// A basic setting in an advanced section could only be reached through the search.
    #[test]
    fn advanced_sections_hold_only_advanced_settings() {
        for s in SCHEMA.settings {
            let Some(section) = s.section else { continue };
            let def = SCHEMA.sections.iter().find(|d| d.id == section).unwrap();
            if def.level == Advanced {
                assert_eq!(s.level, Advanced, "{} is basic in {section:?}", s.id);
            }
        }
    }

    /// Connections are set up only in Ligações (R2.8): no setting here configures one. Ids and
    /// labels, not keywords: the local API keeps "mcp" as a keyword, being Cortex serving others.
    #[test]
    fn no_setting_configures_a_connection() {
        const CONNECTIONS: &[&str] = &[
            "web search",
            "web-search",
            "mcp",
            "openapi",
            "api tool",
            "calendar",
            "contacts",
            "telegram",
            "slack",
            "discord",
            "connector",
            "connection",
        ];
        for s in SCHEMA.settings {
            let text = format!("{} {}", s.id, s.label).to_lowercase();
            for word in CONNECTIONS {
                assert!(
                    !text.contains(word),
                    "{} configures a connection ({word}): it belongs in Ligações",
                    s.id
                );
            }
        }
        for def in SCHEMA.sections {
            assert!(
                !def.label.to_lowercase().contains("connection"),
                "{:?} is a connections section",
                def.id
            );
        }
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
        // The ids as a type, so the window's maps keyed by setting are checked to be complete.
        let ids: Vec<String> = SCHEMA
            .settings
            .iter()
            .map(|s| format!("\n  | \"{}\"", s.id))
            .collect();
        let ts = format!(
            "// Generated by scripts/generate-types.sh from src-tauri/src/settings/schema.rs; do not edit.\n\n\
             import type {{ SettingsSchema }} from './ipc';\n\n\
             /** Every setting's id. */\n\
             export type SettingId ={};\n\n\
             export const SETTINGS_SCHEMA: SettingsSchema = {};\n",
            ids.concat(),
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
