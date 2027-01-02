//! What the welcome offers from a compatible server's model list: only models that can hold a
//! chat, the ones worth choosing first, and the one to choose when that is clear.

use cortex_kernel::catalog::catalog;
use rig_core::catalog::{Catalog, ModelSpec};
use serde::{Deserialize, Serialize};

/// One entry of a `/models` listing. Services add fields of their own; only these are read.
#[derive(Debug, Default, Deserialize)]
pub(super) struct Entry {
    pub(super) id: String,
    #[serde(default)]
    created: Option<serde_json::Value>,
    /// Mistral says of each model whether it answers chats.
    #[serde(default)]
    capabilities: Option<serde_json::Value>,
    /// OpenRouter says what each model writes.
    #[serde(default)]
    architecture: Option<serde_json::Value>,
}

/// The chat models of a server, best first, and the one to have already chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct CompatibleModels {
    pub models: Vec<String>,
    pub suggested: Option<String>,
    /// Why that one, for the person to read.
    pub why: Option<SuggestedWhy>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum SuggestedWhy {
    Only,
    Known,
    Newest,
    MiddlePrice,
}

/// Words in a model's name that say it does something other than chat.
const OTHER_WORK: &[&str] = &[
    "audio",
    "dall",
    "diffusion",
    "flux",
    "guard",
    "image",
    "imagen",
    "moderation",
    "ocr",
    "realtime",
    "rerank",
    "reranker",
    "sdxl",
    "sora",
    "speech",
    "transcribe",
    "transcription",
    "tts",
    "veo",
    "voxtral",
    "whisper",
    "bge",
];

/// A gateway lists a model under its own name and again under "maker/name": keep the first.
fn once_each(entries: &mut Vec<Entry>) {
    let plain: std::collections::HashSet<String> = entries
        .iter()
        .filter(|e| !e.id.contains('/'))
        .map(|e| e.id.to_ascii_lowercase())
        .collect();
    let mut seen = std::collections::HashSet::new();
    entries.retain(|e| {
        let id = e.id.to_ascii_lowercase();
        let repeated = id
            .rsplit_once('/')
            .is_some_and(|(_, name)| plain.contains(name));
        !repeated && seen.insert(id)
    });
}

fn holds_a_chat(entry: &Entry) -> bool {
    if let Some(chat) = entry
        .capabilities
        .as_ref()
        .and_then(|c| c.get("completion_chat"))
        .and_then(serde_json::Value::as_bool)
    {
        return chat;
    }
    if let Some(writes) = entry
        .architecture
        .as_ref()
        .and_then(|a| a.get("output_modalities"))
        .and_then(serde_json::Value::as_array)
    {
        if !writes.iter().any(|w| w == "text") {
            return false;
        }
    }
    let name = entry.id.to_ascii_lowercase();
    !name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| OTHER_WORK.contains(&word) || word.starts_with("embed"))
}

/// Whether the name says the model is for writing code. It can chat, so it stays in the list, but
/// it is not what a person should start with.
fn for_code(id: &str) -> bool {
    let name = id.rsplit('/').next().unwrap_or(id).to_ascii_lowercase();
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| {
            matches!(
                word,
                "codestral" | "devstral" | "codex" | "code" | "coder" | "fim"
            )
        })
}

/// A maker prefix can be part of the catalog ID or just an alias added by a gateway.
fn eligible_models<'a>(catalog: &'a Catalog, id: &'a str) -> impl Iterator<Item = &'a ModelSpec> {
    // Resolve before filtering: even an ineligible exact ID rules out a gateway alias.
    let name = match id.rsplit_once('/') {
        Some((_, bare)) if !catalog.iter().any(|s| s.id == id) => bare,
        _ => id,
    };
    catalog
        .iter()
        .filter(move |s| s.id == name && !s.deprecated && s.tools)
}

fn well_known(id: &str) -> bool {
    eligible_models(catalog(), id).next().is_some()
}

fn output_price(catalog: &Catalog, id: &str) -> Option<f64> {
    eligible_models(catalog, id).find_map(|s| s.pricing.as_ref().map(|p| p.output))
}

/// Of the chat models the bundled catalog prices, the middle one (the cheaper of two).
fn middle_price(entries: &[Entry]) -> Option<String> {
    let mut priced: Vec<(f64, &str)> = entries
        .iter()
        .filter(|e| !for_code(&e.id))
        .filter_map(|e| {
            let price = output_price(catalog(), &e.id)?;
            Some((price, e.id.as_str()))
        })
        .collect();
    priced.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(b.1)));
    let middle = priced.len().checked_sub(1)? / 2;
    Some(priced[middle].1.to_string())
}

/// Orders `entries` for a person: the well-known models first, then the newest when the service
/// dates its models differently, else by name. A list with nothing that looks like a chat model
/// is offered as it is, so an unusual name never leaves a person with nothing.
pub(super) fn offer(mut entries: Vec<Entry>) -> CompatibleModels {
    if entries.iter().any(holds_a_chat) {
        entries.retain(holds_a_chat);
    }
    once_each(&mut entries);
    let date = |e: &Entry| e.created.as_ref().and_then(serde_json::Value::as_i64);
    // Gateways often give every model one made-up date, which says nothing.
    let dated = entries
        .iter()
        .filter_map(date)
        .any(|d| entries.iter().filter_map(date).any(|other| other != d));
    let name = |e: &Entry| {
        e.id.rsplit('/')
            .next()
            .unwrap_or(&e.id)
            .to_ascii_lowercase()
    };
    entries.sort_by_cached_key(|e| {
        let newest = if dated { date(e).unwrap_or(0) } else { 0 };
        (
            for_code(&e.id),
            !well_known(&e.id),
            std::cmp::Reverse(newest),
            name(e),
        )
    });
    let known = entries
        .iter()
        .filter(|e| well_known(&e.id) && !for_code(&e.id))
        .count();
    let first = entries.first().map(|e| e.id.clone());
    let (suggested, why) = if entries.len() == 1 {
        (first, Some(SuggestedWhy::Only))
    } else if known == 1 {
        (first, Some(SuggestedWhy::Known))
    } else if known > 1 && dated {
        (first, Some(SuggestedWhy::Newest))
    } else {
        // Several that Cortex knows and nothing to tell their age: the one in the middle by
        // price, never whichever comes first by name.
        let middle = middle_price(&entries);
        let why = middle.is_some().then_some(SuggestedWhy::MiddlePrice);
        (middle, why)
    };
    CompatibleModels {
        suggested,
        why,
        models: entries.into_iter().map(|e| e.id).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(list: serde_json::Value) -> Vec<Entry> {
        serde_json::from_value(list).unwrap()
    }

    fn known() -> String {
        catalog()
            .iter()
            .find(|s| !s.deprecated && s.tools)
            .unwrap()
            .id
            .clone()
    }

    #[test]
    fn only_models_that_can_chat_are_offered_and_the_known_one_is_chosen() {
        let known = format!("maker/{}", known());
        let got = offer(entries(serde_json::json!([
            {"id": "zeta-chat", "created": 5},
            {"id": "maker/voxtral-mini"},
            {"id": "whisper-1"},
            {"id": "text-embedding-3-small"},
            {"id": "gpt-image-1"},
            {"id": "tts-1-hd"},
            {"id": "maker/mistral-ocr-latest"},
            {"id": "maker/writes-pictures", "architecture": {"output_modalities": ["image"]}},
            {"id": "maker/no-chat", "capabilities": {"completion_chat": false}},
            {"id": known},
            {"id": "alpha-chat", "created": 5},
        ])));
        assert_eq!(got.models, [known.as_str(), "alpha-chat", "zeta-chat"]);
        assert_eq!(got.suggested.as_deref(), Some(known.as_str()));
    }

    #[test]
    fn a_model_listed_under_its_name_and_under_its_maker_is_offered_once() {
        let got = offer(entries(serde_json::json!([
            {"id": "codestral-2508"},
            {"id": "mistral/codestral-2508"},
            {"id": "plain-chat"},
            {"id": "maker/plain-chat"},
            {"id": "maker/only-here"},
            {"id": "other/only-here"},
        ])));
        // Two makers with no listing under the model's own name may be two different models.
        assert_eq!(
            got.models,
            [
                "maker/only-here",
                "other/only-here",
                "plain-chat",
                "codestral-2508"
            ]
        );
    }

    fn model(provider: &str, id: &str, price: Option<f64>) -> ModelSpec {
        use rig_core::{catalog::Pricing, providers::registry::ProviderId};
        let mut spec = ModelSpec::new(ProviderId::catalog(provider).unwrap(), id);
        spec.tools = true;
        spec.pricing = price.map(|p| Pricing::new(0.0, p));
        spec
    }

    fn test_catalog(specs: impl IntoIterator<Item = ModelSpec>) -> Catalog {
        let mut catalog = Catalog::default();
        for spec in specs {
            catalog.insert(spec);
        }
        catalog
    }

    #[test]
    fn a_qualified_catalog_price_wins_over_the_bare_price_and_aliases_still_work() {
        let specs = test_catalog([
            model("openai", "chat", Some(1.0)),
            model("openai", "maker/chat", Some(3.0)),
            model("openai", "maker/pro", Some(5.0)),
        ]);
        let price = |id| output_price(&specs, id);
        assert_eq!(price("maker/chat"), Some(3.0));
        assert_eq!(price("maker/pro"), Some(5.0));
        assert_eq!(price("gateway/chat"), Some(1.0));
        assert_eq!(price("chat"), Some(1.0));
        assert_eq!(price("other/pro"), None);
    }

    #[test]
    fn exact_entries_never_borrow_eligibility_or_price_from_a_bare_name() {
        let mut deprecated = model("openai", "old/chat", Some(2.0));
        deprecated.deprecated = true;
        let mut no_tools = model("openai", "plain/chat", Some(3.0));
        no_tools.tools = false;
        let specs = test_catalog([
            model("openai", "chat", Some(1.0)),
            model("openai", "new/chat", None),
            deprecated,
            no_tools,
        ]);
        assert!(eligible_models(&specs, "new/chat").next().is_some());
        assert_eq!(output_price(&specs, "new/chat"), None);
        for id in ["old/chat", "plain/chat"] {
            assert!(eligible_models(&specs, id).next().is_none());
            assert_eq!(output_price(&specs, id), None);
        }
    }

    #[test]
    fn every_provider_with_the_exact_id_can_supply_an_eligible_price() {
        let mut old = model("openai", "maker/chat", Some(1.0));
        old.deprecated = true;
        let specs = test_catalog([
            old,
            model("anthropic", "maker/chat", None),
            model("openrouter", "maker/chat", Some(4.0)),
        ]);
        assert_eq!(eligible_models(&specs, "maker/chat").count(), 2);
        assert_eq!(output_price(&specs, "maker/chat"), Some(4.0));
    }

    #[test]
    fn among_several_known_models_without_dates_the_middle_price_is_suggested_and_said() {
        let mut priced: Vec<(f64, &str)> = catalog()
            .iter()
            .filter(|s| !s.deprecated && s.tools && !for_code(&s.id))
            .filter_map(|s| Some((s.pricing.as_ref()?.output, s.id.as_str())))
            .collect();
        priced.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(b.1)));
        priced.dedup_by(|a, b| a.1 == b.1);
        let three = [
            priced[0],
            priced[priced.len() / 2],
            priced[priced.len() - 1],
        ];
        let listed: Vec<_> = three
            .iter()
            .map(|(_, id)| serde_json::json!({"id": id}))
            .collect();
        let got = offer(entries(serde_json::Value::Array(listed)));
        assert_eq!(got.why, Some(SuggestedWhy::MiddlePrice));
        assert_eq!(got.suggested.as_deref(), Some(three[1].1));
    }

    #[test]
    fn dates_that_differ_put_the_newest_first_and_nothing_is_guessed_without_a_reason() {
        let dated = offer(entries(serde_json::json!([
            {"id": "a-old", "created": 1}, {"id": "b-new", "created": 2}
        ])));
        assert_eq!(dated.models, ["b-new", "a-old"]);
        assert_eq!(dated.suggested, None);
        let only = offer(entries(serde_json::json!([{"id": "whisper-1"}])));
        assert_eq!(only.models, ["whisper-1"]);
        assert_eq!(only.suggested.as_deref(), Some("whisper-1"));
    }

    #[test]
    fn a_model_for_writing_code_is_never_the_first_one_offered() {
        let chat = known();
        let got = offer(entries(serde_json::json!([
            {"id": "codestral-2508", "created": 9},
            {"id": "maker/qwen3-coder", "created": 8},
            {"id": "maker/some-codex", "created": 7},
            {"id": chat, "created": 1},
            {"id": "other-chat", "created": 2},
        ])));
        assert_eq!(got.models[..2], [chat.clone(), "other-chat".to_string()]);
        assert_eq!(got.suggested.as_deref(), Some(chat.as_str()));
        let only_code = offer(entries(serde_json::json!([
            {"id": "codestral-2508", "created": 2}, {"id": "maker/qwen3-coder", "created": 1}
        ])));
        assert_eq!(only_code.suggested, None);
    }
}
