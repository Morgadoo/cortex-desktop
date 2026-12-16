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
