use super::*;
use crate::chat::providers::ProviderSettings;

fn model(vendor: &str, id: &str) -> ModelView {
    ModelView {
        reference: format!("{vendor}/{id}"),
        vendor: vendor.into(),
        provider_label: vendor.into(),
        id: id.into(),
        name: id.into(),
        reasoning: false,
        tools: true,
        context_window: None,
    }
}

/// A file with `vendor` set up (enabled, with a key) and these extra model ids.
fn file_with(vendor: &str, custom: &[&str]) -> ProvidersFile {
    let mut file = ProvidersFile::default();
    file.providers.insert(
        vendor.into(),
        ProviderSettings {
            enabled: true,
            has_key: true,
            custom_models: custom.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        },
    );
    file
}

/// [`super::pick_local`] for a person with these profile settings and no address of their own.
fn pick_local(p: Profile, settings: &ProfileSettings, models: &[ModelView]) -> Option<String> {
    super::pick_local(p, &with_profiles(settings), models)
}

fn pick_private(
    p: Profile,
    settings: &ProfileSettings,
    models: &[ModelView],
    here: Here,
) -> Option<String> {
    super::pick_private(p, &with_profiles(settings), models, here)
}

fn with_profiles(settings: &ProfileSettings) -> ProvidersFile {
    ProvidersFile {
        profiles: settings.clone(),
        ..Default::default()
    }
}

fn picks(file: &ProvidersFile, vendor: &str, models: &[ModelView]) -> [Option<String>; 3] {
    Profile::ALL.map(|p| pick_cloud(p, file, vendor, models))
}

#[test]
fn gateway_ids_map_to_haiku_sonnet_and_sonnet() {
    // An OpenAI-compatible gateway with ids the catalogue does not know.
    let ids = ["claude-sonnet-5-5", "claude-haiku-5-5", "qwen3.8"];
    let file = file_with("openai", &ids);
    let mut models: Vec<ModelView> = ids.iter().map(|id| model("openai", id)).collect();
    // The catalogue's own models are left out when the user listed the gateway's.
    models.push(model("openai", "gpt-5.5-mini"));
    models.push(model("openai", "gpt-5.5-pro"));
    assert_eq!(
        picks(&file, "openai", &models),
        [
            Some("openai/claude-haiku-5-5".into()),
            Some("openai/claude-sonnet-5-5".into()),
            Some("openai/claude-sonnet-5-5".into()),
        ]
    );
}

#[test]
fn catalogue_models_pick_the_newest_of_each_tier() {
    let file = file_with("anthropic", &[]);
    let models: Vec<ModelView> = [
        "claude-3-5-haiku-20241022",
        "claude-haiku-5-5",
        "claude-sonnet-4-5",
        "claude-sonnet-5-5",
        "claude-opus-5-5",
        "claude-opus-4-1",
    ]
    .iter()
    .map(|id| model("anthropic", id))
    .collect();
    assert_eq!(
        picks(&file, "anthropic", &models),
        [
            Some("anthropic/claude-haiku-5-5".into()),
            Some("anthropic/claude-sonnet-5-5".into()),
            Some("anthropic/claude-opus-5-5".into()),
        ]
    );
    // The real catalogue gives every profile a model too.
    let file = file_with("openai", &[]);
    let models = providers::cloud_provider_models(&file, "openai");
    assert!(picks(&file, "openai", &models).iter().all(Option::is_some));
}

#[test]
fn names_are_read_as_words() {
    assert_eq!(classify("gemini-2.5-flash"), Some(Profile::Fast));
    // "gemini" holds "mini" but is not the word.
    assert_eq!(classify("gemini-2.5"), None);
    assert_eq!(classify("gpt-5.5-pro"), Some(Profile::Smart));
    assert_eq!(classify("mistral-medium-latest"), Some(Profile::Balanced));
    assert_eq!(version("claude-3-5-haiku-20241022"), [3, 5]);
}

#[test]
fn a_missing_tier_falls_back_to_the_nearest() {
    // One model: every profile uses it.
    let file = file_with("openai", &["only-one"]);
    let models = [model("openai", "only-one")];
    assert_eq!(
        picks(&file, "openai", &models),
        [
            Some("openai/only-one".into()),
            Some("openai/only-one".into()),
            Some("openai/only-one".into()),
        ]
    );
    // A fast and a smart model, nothing in between: Equilibrado takes the smart one.
    let file = file_with("x", &["m-mini", "m-pro"]);
    let models = [model("x", "m-mini"), model("x", "m-pro")];
    assert_eq!(
        pick_cloud(Profile::Balanced, &file, "x", &models),
        Some("x/m-pro".into())
    );
    // Nothing at all: no model.
    assert_eq!(
        pick_cloud(Profile::Fast, &file_with("x", &[]), "x", &[]),
        None
    );
}

#[test]
fn a_users_choice_wins_even_when_unlisted() {
    let mut file = file_with("openai", &["claude-sonnet-5-5"]);
    file.profiles.cloud.insert(
        "openai".into(),
        ProfileModels {
            fast: Some(" claude-haiku-5-5 ".into()),
            ..Default::default()
        },
    );
    let models = [model("openai", "claude-sonnet-5-5")];
    assert_eq!(
        pick_cloud(Profile::Fast, &file, "openai", &models),
        Some("openai/claude-haiku-5-5".into())
    );
    // The other profiles keep the automatic choice.
    assert_eq!(
        pick_cloud(Profile::Smart, &file, "openai", &models),
        Some("openai/claude-sonnet-5-5".into())
    );
    // Another provider's map is its own.
    assert_eq!(pick_cloud(Profile::Fast, &file, "anthropic", &[]), None);
}

#[test]
fn saved_settings_drop_empty_and_looping_choices() {
    let mut settings = ProfileSettings::default();
    settings.cloud.insert(
        "openai".into(),
        ProfileModels {
            fast: Some("  ".into()),
            balanced: Some("profile/smart".into()),
            smart: Some("auto/router".into()),
        },
    );
    settings.local.fast = Some("ollama/qwen3.5:4b".into());
    let cleaned = settings.cleaned();
    assert!(cleaned.cloud.is_empty());
    assert_eq!(cleaned.local.fast.as_deref(), Some("ollama/qwen3.5:4b"));
}

#[test]
fn private_picks_local_models_by_size() {
    let models = [
        model("openai", "claude-haiku-5-5"),
        model("ollama", "gemma-4-26b-a4b"),
        model("ollama", "qwen3.5:9b"),
        model("llamacpp", "qwen3.5-4b-q4_k_m"),
    ];
    let settings = ProfileSettings {
        private: true,
        ..Default::default()
    };
    assert_eq!(
        Profile::ALL.map(|p| pick_local(p, &settings, &models)),
        [
            Some("llamacpp/qwen3.5-4b-q4_k_m".into()),
            Some("ollama/qwen3.5:9b".into()),
            Some("ollama/gemma-4-26b-a4b".into()),
        ]
    );
    // Two models: Equilibrado takes the larger.
    let two = [model("ollama", "qwen3.5:2b"), model("local", "qwen3.5-4b")];
    assert_eq!(
        pick_local(Profile::Balanced, &settings, &two),
        Some("local/qwen3.5-4b".into())
    );
    // The user's choice wins.
    let mut chosen = settings.clone();
    chosen.local.smart = Some("ollama/my-model".into());
    assert_eq!(
        pick_local(Profile::Smart, &chosen, &models),
        Some("ollama/my-model".into())
    );
}

#[test]
fn private_never_falls_back_to_the_cloud() {
    let settings = ProfileSettings {
        private: true,
        ..Default::default()
    };
    let cloud_only = [
        model("openai", "claude-haiku-5-5"),
        model("anthropic", "claude-sonnet-5-5"),
    ];
    for p in Profile::ALL {
        assert_eq!(pick_local(p, &settings, &cloud_only), None);
    }
}

#[tokio::test]
async fn private_without_a_local_model_stops_the_turn() {
    let dir = tempfile::tempdir().unwrap();
    let mut file = file_with("openai", &["claude-haiku-5-5"]);
    file.profiles.private = true;
    providers::save(dir.path(), &file).unwrap();
    let error = resolve(dir.path(), Profile::Fast).await.unwrap_err();
    assert!(error.to_string().contains("on this computer"), "{error}");
}

#[test]
fn the_provider_follows_the_setting_then_the_default_model() {
    let mut file = file_with("openai", &[]);
    file.providers.insert(
        "anthropic".into(),
        ProviderSettings {
            enabled: true,
            has_key: true,
            ..Default::default()
        },
    );
    // First set up, in the providers' order.
    assert_eq!(cloud_provider(&file).as_deref(), Some("openai"));
    file.default_model = Some("anthropic/claude-sonnet-5-5".into());
    assert_eq!(cloud_provider(&file).as_deref(), Some("anthropic"));
    file.profiles.provider = Some("openai".into());
    assert_eq!(cloud_provider(&file).as_deref(), Some("openai"));
    // A provider no longer set up is passed over.
    file.profiles.provider = Some("mistral".into());
    assert_eq!(cloud_provider(&file).as_deref(), Some("anthropic"));
    // Local providers are not cloud providers.
    let local = file_with("ollama", &[]);
    assert_eq!(cloud_provider(&local), None);
}

#[test]
fn profile_references_round_trip() {
    for p in Profile::ALL {
        assert_eq!(Profile::parse(&p.reference()), Some(p));
    }
    assert_eq!(Profile::parse("profile/other"), None);
    assert_eq!(Profile::parse("openai/gpt-5.5"), None);
    assert_eq!(
        model_views()
            .iter()
            .map(|m| m.reference.as_str())
            .collect::<Vec<_>>(),
        ["profile/fast", "profile/balanced", "profile/smart"]
    );
}

#[tokio::test]
async fn changing_profile_changes_the_resolved_model() {
    let dir = tempfile::tempdir().unwrap();
    let file = file_with("openai", &["claude-haiku-5-5", "claude-sonnet-5-5"]);
    providers::save(dir.path(), &file).unwrap();
    assert_eq!(
        resolve_reference(dir.path(), "profile/fast").await.unwrap(),
        "openai/claude-haiku-5-5"
    );
    assert_eq!(
        resolve_reference(dir.path(), "profile/balanced")
            .await
            .unwrap(),
        "openai/claude-sonnet-5-5"
    );
    // Any other reference is left as it is.
    assert_eq!(
        resolve_reference(dir.path(), "openai/gpt-5.5")
            .await
            .unwrap(),
        "openai/gpt-5.5"
    );
}

#[test]
fn private_prefers_the_profile_defaults_over_size() {
    let settings = ProfileSettings {
        private: true,
        ..Default::default()
    };
    // By size alone Rápido would take the 2B, Equilibrado the 14B and Inteligente the
    // 32B; the defaults (Qwen3.5-4B, Gemma 4 12B, Gemma 4 26B-A4B) win however a server names them.
    let models = [
        model("ollama", "qwen3.5:2b"),
        model("llamacpp", "Qwen3.5-4B-Q4_K_M.gguf"),
        model("ollama", "qwen3.5:9b"),
        model("local", "gemma-4-12b-it-Q4_K_M"),
        model("ollama", "qwen3.5:14b"),
        model("ollama", "gemma4:26b"),
        model("ollama", "qwen3.5:27b"),
        model("ollama", "qwen3.6:32b"),
    ];
    assert_eq!(
        Profile::ALL.map(|p| pick_local(p, &settings, &models)),
        [
            Some("llamacpp/Qwen3.5-4B-Q4_K_M.gguf".into()),
            Some("local/gemma-4-12b-it-Q4_K_M".into()),
            Some("ollama/gemma4:26b".into()),
        ]
    );
    // The user's choice still wins over the default.
    let mut chosen = settings.clone();
    chosen.local.fast = Some("ollama/qwen3.5:2b".into());
    assert_eq!(
        pick_local(Profile::Fast, &chosen, &models),
        Some("ollama/qwen3.5:2b".into())
    );
}

#[test]
fn profile_defaults_match_only_their_family_and_size() {
    for id in [
        "qwen3.5-4b",
        "qwen3.5:4b",
        "Qwen3.5-4B-Q4_K_M",
        "unsloth/Qwen3.5-4B-GGUF",
    ] {
        assert!(is_default(Profile::Fast, id), "{id}");
    }
    for id in ["gemma-4-12b", "gemma4:12b", "gemma-4-12b-it-Q4_K_M"] {
        assert!(is_default(Profile::Balanced, id), "{id}");
    }
    // Qwen3.5-9B is Equilibrado's alternative, not its default (decision C4).
    assert!(!is_default(Profile::Balanced, "qwen3.5:9b"));
    for id in [
        "gemma-4-26b-a4b",
        "gemma4:26b",
        "gemma-4-26B-A4B-it-UD-Q4_K_M",
    ] {
        assert!(is_default(Profile::Smart, id), "{id}");
    }
    for id in [
        "qwen3.5:2b",
        "qwen3.5-14b",
        "qwen3-4b",
        "qwen2.5-4b",
        "gemma4:12b",
    ] {
        assert!(!is_default(Profile::Fast, id), "{id}");
        assert!(!is_default(Profile::Smart, id), "{id}");
    }
}

#[test]
fn without_a_default_size_decides() {
    let settings = ProfileSettings {
        private: true,
        ..Default::default()
    };
    let models = [
        model("ollama", "llama3.2:3b"),
        model("ollama", "mistral-small:24b"),
        model("ollama", "phi4:14b"),
    ];
    assert_eq!(
        Profile::ALL.map(|p| pick_local(p, &settings, &models)),
        [
            Some("ollama/llama3.2:3b".into()),
            Some("ollama/phi4:14b".into()),
            Some("ollama/mistral-small:24b".into()),
        ]
    );
}

/// What the hardware table says about `profile` on a computer with `ram_gb` and no card.
fn here_on(ram_gb: u32, profile: Profile) -> Here {
    use crate::chat::local_models::device::{Hardware, Stored};
    let stored = Stored {
        hardware: Some(Hardware {
            ram_total_mb: Some(ram_gb * 1024),
            ram_free_mb: Some(ram_gb * 512),
            ..Hardware::default()
        }),
        ..Stored::default()
    };
    match stored.model_for(profile) {
        None => Here::Unknown,
        Some(None) => Here::Unavailable,
        Some(Some(id)) => Here::Model(id),
    }
}

#[test]
fn private_picks_the_hardware_tables_model() {
    let settings = ProfileSettings {
        private: true,
        ..Default::default()
    };
    // An 8 GB computer with its two table models downloaded, and other models beside them.
    let models = [
        model("local", "qwen2.5-0.5b"),
        model("local", "qwen3.5-2b"),
        model("local", "qwen3.5-4b"),
        model("ollama", "qwen3.5:9b"),
        model("ollama", "gemma4:12b"),
    ];
    let pick = |p| pick_private(p, &settings, &models, here_on(8, p));
    assert_eq!(pick(Profile::Fast), Some("local/qwen3.5-2b".into()));
    assert_eq!(pick(Profile::Balanced), Some("local/qwen3.5-4b".into()));
    // Inteligente has no model on 8 GB: not available, whatever is installed.
    assert_eq!(pick(Profile::Smart), None);
    // On 32 GB (this PC) the same models give R5.1's row, found on a local server by name.
    let pick32 = |p| pick_private(p, &settings, &models, here_on(32, p));
    assert_eq!(pick32(Profile::Balanced), Some("ollama/gemma4:12b".into()));
    // The person's choice wins over the table, even where the tier has no model.
    let mut chosen = settings.clone();
    chosen.local.smart = Some("ollama/qwen3.5:9b".into());
    assert_eq!(
        pick_private(Profile::Smart, &chosen, &models, here_on(8, Profile::Smart)),
        Some("ollama/qwen3.5:9b".into())
    );
}

#[test]
fn private_without_the_tables_model_keeps_working_and_unknown_hardware_changes_nothing() {
    let settings = ProfileSettings {
        private: true,
        ..Default::default()
    };
    // Only an older model here: Privado still answers with it while the download is offered.
    let old = [model("local", "qwen2.5-1.5b")];
    assert_eq!(
        pick_private(
            Profile::Balanced,
            &settings,
            &old,
            here_on(8, Profile::Balanced)
        ),
        Some("local/qwen2.5-1.5b".into())
    );
    // Nothing here at all: no model, so the turn asks for the download.
    assert_eq!(
        pick_private(Profile::Fast, &settings, &[], here_on(8, Profile::Fast)),
        None
    );
    // No detection: exactly the choice made before the table.
    let models = [
        model("ollama", "qwen3.5:2b"),
        model("ollama", "qwen3.5:4b"),
        model("ollama", "gemma4:26b"),
    ];
    for p in Profile::ALL {
        assert_eq!(
            pick_private(p, &settings, &models, Here::Unknown),
            pick_local(p, &settings, &models),
            "{p:?}"
        );
    }
    // A cloud model is never picked.
    let cloud = [model("openai", "qwen3.5-4b")];
    assert_eq!(
        pick_private(
            Profile::Balanced,
            &settings,
            &cloud,
            here_on(8, Profile::Balanced)
        ),
        None
    );
}

/// U2-03: an installed agent program never becomes the default on its own; the person's choice,
/// then Equilibrado, then a model they set up come first, and with only agent programs there is
/// no default until they pick one.
#[test]
fn an_installed_agent_program_is_never_the_default_on_its_own() {
    let cli = model(crate::chat::agent_cli::VENDOR, "claude-code");
    let acp = model(crate::chat::acp::VENDOR, "goose");
    let haiku = model("openai", "claude-haiku-5-5");
    let balanced = model("profile", "balanced");
    let balanced = ModelView {
        reference: Profile::Balanced.reference(),
        ..balanced
    };
    assert_eq!(default_model(None, &[cli.clone(), acp.clone()]), None);
    assert_eq!(
        default_model(None, &[cli.clone(), haiku.clone()]),
        Some(haiku.reference.clone())
    );
    assert_eq!(
        default_model(None, &[cli.clone(), haiku.clone(), balanced.clone()]),
        Some(Profile::Balanced.reference())
    );
    // Picked by the person: kept.
    assert_eq!(
        default_model(Some(&cli.reference), &[cli.clone(), haiku.clone()]),
        Some(cli.reference.clone())
    );
    // A saved choice that is gone falls back as if there were none.
    assert_eq!(
        default_model(Some("gone/model"), &[cli, haiku.clone()]),
        Some(haiku.reference)
    );
}

/// `file` with `vendor`'s server at `address`.
fn at(vendor: &str, address: &str) -> ProvidersFile {
    let mut file = file_with(vendor, &["m"]);
    file.set_provider_address(vendor, Some(address.into()));
    file
}

#[test]
fn a_model_runs_here_only_while_its_address_is_this_computer() {
    for vendor in ["ollama", "llamacpp"] {
        let model = format!("{vendor}/m");
        assert!(runs_here(&ProvidersFile::default(), &model), "{vendor}");
        for here in ["", "http://127.0.0.1:8080/v1", "http://localhost:11434"] {
            assert!(runs_here(&at(vendor, here), &model), "{vendor} {here:?}");
        }
        for elsewhere in [
            "http://192.168.1.10:11434",
            "http://box.lan:11434/v1",
            "https://localhost.example/v1",
            "box.lan:11434",
        ] {
            let file = at(vendor, elsewhere);
            assert!(!runs_here(&file, &model), "{vendor} {elsewhere}");
        }
    }
    assert!(runs_here(
        &at("ollama", "http://box.lan"),
        "local/qwen3.5-4b"
    ));
    // A service's own address is not this computer.
    for service in ["openai/m", "anthropic/m"] {
        assert!(!runs_here(&ProvidersFile::default(), service), "{service}");
    }
    // A compatible server may be a gateway, whatever its address.
    assert!(!runs_here(
        &at("openai", "http://127.0.0.1:8080/v1"),
        "openai/m"
    ));
    for unresolved in ["profile/fast", "auto/router", "acp/goose", "ollama"] {
        assert!(!runs_here(&ProvidersFile::default(), unresolved));
    }
}

#[test]
fn private_passes_over_a_server_on_another_machine() {
    let mut file = at("ollama", "http://192.168.1.10:11434");
    file.profiles.private = true;
    file.profiles.local.fast = Some("ollama/m".into());
    let models = [model("ollama", "m"), model("local", "qwen3.5-4b")];
    for p in Profile::ALL {
        for here in [Here::Unknown, Here::Model("qwen3.5-2b")] {
            assert_eq!(
                super::pick_private(p, &file, &models, here),
                Some("local/qwen3.5-4b".into()),
                "{p:?}"
            );
        }
        assert_eq!(super::pick_local(p, &file, &models[..1]), None, "{p:?}");
    }
}

/// The window reads this view: a person who never turned Privado on is told why it is on.
#[tokio::test]
async fn settings_that_cannot_be_read_show_privado_on_and_say_why() {
    let dir = tempfile::tempdir().unwrap();
    let shown = async || {
        let settings = view(dir.path()).await;
        (settings.settings.private, settings.unreadable)
    };
    assert_eq!(shown().await, (false, false));
    std::fs::create_dir_all(dir.path().join("chat")).unwrap();
    std::fs::write(dir.path().join("chat/providers.json"), "{ damaged").unwrap();
    assert_eq!(shown().await, (true, true));
    // Choosing again writes a file that can be read.
    crate::chat::egress::set_private(dir.path(), false);
    assert_eq!(shown().await, (false, false));
}
