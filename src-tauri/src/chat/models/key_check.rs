//! Checks a provider key before it is saved, with the provider's token-free credential check.
//!
//! The welcome's "Check and continue" sends one request to the provider the user picked: rig's
//! `verify()` for that client (a model listing for most, the account or key endpoint for a few),
//! never a completion, so a check costs nothing. The key is neither logged nor stored here; the
//! caller saves it only when the answer is [`KeyCheck::Valid`].

use std::time::Duration;

use rig_core::error::ProviderError;
use rig_core::providers::anthropic::AnthropicConfig;
use rig_core::providers::gemini::GeminiConfig;
use rig_core::providers::openai::wire::{by_name, Dialect};
use rig_core::providers::openai::OpenAIConfig;
use serde::Serialize;

use super::egress::{Key, Pass, Purpose};
use super::providers::normalize_base_url;

/// A check that has not answered in this long counts as unreachable.
const TIMEOUT: Duration = Duration::from_secs(20);

/// What the provider said about a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum KeyCheck {
    /// The provider accepted it.
    Valid,
    /// The provider answered 401 or 403.
    Refused,
    /// No answer: offline, a wrong address, or too slow.
    Unreachable,
    /// The provider answered with another error.
    Failed,
    /// This provider has no credential check that spends no tokens.
    Unsupported,
}

/// How a vendor's key is checked: the client rig verifies it with.
enum Verifier {
    OpenAiShaped(&'static Dialect),
    Anthropic,
    Gemini,
}

fn verifier(vendor: &str) -> Option<Verifier> {
    match vendor {
        "anthropic" => Some(Verifier::Anthropic),
        "gcp.gemini" => Some(Verifier::Gemini),
        // A local server has no key to check; Perplexity has no free endpoint to check it with.
        _ => by_name(vendor)
            .filter(|d| {
                !d.quirks.verify_path.is_empty() && vendor != "llamacpp" && vendor != "ollama"
            })
            .map(Verifier::OpenAiShaped),
    }
}

/// Whether [`check`] can check a key for `vendor` without spending tokens.
pub(crate) fn can_check(vendor: &str) -> bool {
    verifier(vendor).is_some()
}

/// Asks `vendor` whether it accepts `key`, at `base_url` when the user set one.
pub(crate) async fn check(vendor: &str, key: &str, base_url: Option<&str>) -> KeyCheck {
    let Some(verifier) = verifier(vendor) else {
        return KeyCheck::Unsupported;
    };
    let base = base_url
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(|u| normalize_base_url(vendor, u));
    // Privado: a provider elsewhere is not asked; the key is kept unchecked, as for a provider
    // with no free check.
    let own = || crate::chat::providers::default_base_url(vendor);
    let address = base.clone().or_else(own).unwrap_or_default();
    let pass = Pass::app(Purpose::Model);
    if pass.check(&address).is_err() {
        return KeyCheck::Unsupported;
    }
    let Some(key) = Key::new(key, &address) else {
        return KeyCheck::Failed;
    };
    let (Ok(http), Ok(text)) = (pass.carrying(&key).rig(&address), key.open(&address)) else {
        return KeyCheck::Failed;
    };
    let key = text.to_string();
    let verify = async move {
        match verifier {
            Verifier::OpenAiShaped(dialect) => {
                let mut config = OpenAIConfig::with_key(dialect, key);
                if let Some(base) = base {
                    config = config.with_base_url(base);
                }
                config.connect(http).verify().await
            }
            Verifier::Anthropic => {
                let mut config = AnthropicConfig::new(key);
                if let Some(base) = base {
                    config = config.with_base_url(base);
                }
                config.connect(http).verify().await
            }
            Verifier::Gemini => {
                let mut config = GeminiConfig::new(key);
                if let Some(base) = base {
                    config = config.with_base_url(base);
                }
                config.connect(http).verify().await
            }
        }
    };
    match tokio::time::timeout(TIMEOUT, verify).await {
        Ok(result) => classify(result),
        Err(_) => KeyCheck::Unreachable,
    }
}

fn classify(result: Result<(), ProviderError>) -> KeyCheck {
    match result {
        Ok(()) => KeyCheck::Valid,
        Err(ProviderError::InvalidAuthentication(_)) => KeyCheck::Refused,
        // A transport failure: the provider never answered.
        Err(ProviderError::Http(_)) => KeyCheck::Unreachable,
        Err(_) => KeyCheck::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{HeaderMap, StatusCode};

    /// A provider that accepts only `good` (as a bearer token or Anthropic's `x-api-key`) and
    /// answers 500 to `broken`.
    async fn stub() -> String {
        async fn answer(headers: HeaderMap) -> StatusCode {
            let bearer = headers
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default()
                .to_string();
            let anthropic = headers
                .get("x-api-key")
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default()
                .to_string();
            if bearer == "Bearer good" || anthropic == "good" {
                StatusCode::OK
            } else if bearer == "Bearer broken" || anthropic == "broken" {
                StatusCode::INTERNAL_SERVER_ERROR
            } else {
                StatusCode::UNAUTHORIZED
            }
        }
        let app = axum::Router::new()
            .route("/v1/models", axum::routing::get(answer))
            .route("/models", axum::routing::get(answer));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn an_openai_shaped_key_is_checked_against_the_provider() {
        let base = format!("{}/v1", stub().await);
        assert_eq!(check("openai", "good", Some(&base)).await, KeyCheck::Valid);
        assert_eq!(
            check("openai", "wrong", Some(&base)).await,
            KeyCheck::Refused
        );
        assert_eq!(
            check("openai", "broken", Some(&base)).await,
            KeyCheck::Failed
        );
    }

    #[tokio::test]
    async fn an_anthropic_key_is_checked_against_the_provider() {
        let base = stub().await;
        assert_eq!(
            check("anthropic", "good", Some(&base)).await,
            KeyCheck::Valid
        );
        assert_eq!(
            check("anthropic", "wrong", Some(&base)).await,
            KeyCheck::Refused
        );
    }

    #[tokio::test]
    async fn a_provider_that_does_not_answer_is_unreachable() {
        // Nothing listens on the discard port.
        assert_eq!(
            check("openai", "good", Some("http://127.0.0.1:9/v1")).await,
            KeyCheck::Unreachable
        );
    }

    #[tokio::test]
    async fn a_vendor_without_a_free_check_is_not_asked() {
        assert_eq!(
            check("perplexity", "good", None).await,
            KeyCheck::Unsupported
        );
        assert_eq!(check("ollama", "", None).await, KeyCheck::Unsupported);
    }

    #[test]
    fn the_main_cloud_providers_can_be_checked() {
        for vendor in [
            "openai",
            "anthropic",
            "gcp.gemini",
            "mistral",
            "xai",
            "deepseek",
            "openrouter",
            "groq",
            "together",
        ] {
            assert!(can_check(vendor), "{vendor} has a token-free check");
        }
        for vendor in ["ollama", "llamacpp", "perplexity", "nobody"] {
            assert!(!can_check(vendor), "{vendor} is not checked");
        }
    }
}
