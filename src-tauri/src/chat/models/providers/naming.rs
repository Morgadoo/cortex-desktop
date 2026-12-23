//! The name a model's service goes by in the model lists and where the person is asked to send
//! to it: the same rule as the privacy summary's (`core/remote-services.ts`).

use super::{ModelView, ProviderSettings};

/// `models` of `vendor`, named by the server's host when the OpenAI setting points at somebody
/// else's server: naming OpenAI would say the data goes there.
pub(super) fn by_server(
    mut models: Vec<ModelView>,
    vendor: &str,
    settings: &ProviderSettings,
) -> Vec<ModelView> {
    let other = (vendor == "openai")
        .then(|| url::Url::parse(settings.base_url.as_deref()?.trim()).ok())
        .flatten()
        .and_then(|url| url.host_str().map(str::to_string))
        .filter(|host| host != "openai.com" && !host.ends_with(".openai.com"));
    if let Some(host) = other {
        for model in &mut models {
            model.provider_label.clone_from(&host);
        }
    }
    models
}

#[cfg(test)]
mod tests {
    use super::super::{cloud_provider_models, ProvidersFile};

    #[test]
    fn a_compatible_server_is_named_by_its_address() {
        let mut file = ProvidersFile::default();
        let label = |file: &ProvidersFile| {
            let mut file = file.clone();
            file.providers
                .entry("openai".into())
                .or_default()
                .custom_models = vec!["some-model".into()];
            cloud_provider_models(&file, "openai")
                .pop()
                .map(|m| m.provider_label)
        };
        assert_eq!(label(&file).as_deref(), Some("OpenAI"));
        file.set_provider_address("openai", Some("https://models.example.org/v1".into()));
        assert_eq!(label(&file).as_deref(), Some("models.example.org"));
        file.set_provider_address("openai", Some("https://eu.api.openai.com/v1".into()));
        assert_eq!(label(&file).as_deref(), Some("OpenAI"));
    }

    #[test]
    fn a_server_at_another_address_is_logged_by_its_host() {
        use rig_core::completion::{CompletionRequest, Message};
        let dir = tempfile::tempdir().unwrap();
        let mut file = ProvidersFile::default();
        file.set_provider_address("openai", Some("https://models.example.test/v1".into()));
        super::super::save(dir.path(), &file).unwrap();
        for reference in ["openai/some-model", "anthropic/claude-haiku"] {
            crate::chat::connect::record_egress(
                dir.path(),
                "turn",
                "c1",
                Some("r"),
                reference,
                &CompletionRequest::new(Message::user("Hello")),
                Vec::new(),
            );
        }
        let hosts: Vec<Option<String>> = crate::chat::audit::entries(dir.path(), None)
            .into_iter()
            .map(|e| e.model.unwrap().host)
            .collect();
        assert!(hosts.contains(&Some("models.example.test".into())));
        assert!(hosts.contains(&None));
    }
}
