//! What a model call costs when its provider does not say (change `agent-computer-ux`).
//!
//! rig prices a call from its catalog only under the vendor the request went to, so a gateway
//! that serves `claude-sonnet-5-5` as `openai/claude-sonnet-5-5` reports no cost and an agent's
//! budget counted nothing. After each call the engine asks [`settle`]: the person's own price for
//! the model (Settings → Models, advanced), else the catalog's price of the same model at its
//! maker ([`providers::catalog_spec`]), else nothing for a model on this computer. A cloud model
//! nobody prices is counted apart at [`ESTIMATE`], a deliberately high price, so a budget still
//! stops it and the page can say the figure is an estimate.

use std::path::Path;

use rig_core::catalog::Pricing;
use rig_core::completion::Usage;
use serde::{Deserialize, Serialize};

use crate::chat::providers::{self, ProvidersFile};

/// The price of a model as the person enters it: US dollars per million tokens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ModelPrice {
    pub input: f64,
    pub output: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub cache_read: Option<f64>,
}

impl ModelPrice {
    fn pricing(self) -> Pricing {
        Pricing::new(self.input, self.output)
            .with_cache_read(self.cache_read.unwrap_or(self.input * 0.1))
            .with_cache_write(self.input)
    }
}

/// What a model with no known price, nor one of the version before it, is counted at, per million input and output tokens: above
/// every model rig's catalog lists but a few "pro" reasoning ones, so a budget errs on stopping
/// early rather than late.
pub(crate) const ESTIMATE: ModelPrice = ModelPrice {
    input: 15.0,
    output: 75.0,
    cache_read: None,
};

/// Where a model's price comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum PriceSource {
    /// The person entered it.
    Own,
    /// The catalog lists it, under the model's vendor or its maker.
    Catalog,
    /// The model runs on this computer.
    Here,
    /// Nobody prices it: budgets count it at [`ESTIMATE`].
    Unknown,
}

/// A model's price as the settings list it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, rename = "ModelPriceView")
)]
pub struct PriceView {
    pub reference: String,
    pub source: PriceSource,
    /// Per million tokens; `None` for a model here or one nobody prices.
    pub price: Option<ModelPrice>,
}

/// The price `reference` is counted at, and where it comes from.
fn lookup(file: &ProvidersFile, reference: &str) -> (PriceSource, Option<Pricing>) {
    if let Some(p) = file.model_prices.get(reference).filter(|p| valid(p)) {
        return (PriceSource::Own, Some(p.pricing()));
    }
    if crate::chat::profiles::runs_here(file, reference) {
        return (PriceSource::Here, None);
    }
    // A reseller's id may carry its maker (`openrouter/anthropic/claude-sonnet-4.5`).
    let nested = providers::split_reference(reference).map(|(_, id)| id);
    let listed = providers::catalog_spec(reference)
        .or_else(|| nested.and_then(providers::catalog_spec))
        .and_then(|spec| spec.pricing);
    match listed {
        Some(pricing) => (PriceSource::Catalog, Some(pricing)),
        None => (PriceSource::Unknown, None),
    }
}

fn valid(p: &ModelPrice) -> bool {
    p.input.is_finite()
        && p.output.is_finite()
        && p.input >= 0.0
        && p.output >= 0.0
        && p.cache_read.is_none_or(|r| (0.0..=10_000.0).contains(&r))
}

/// Prices `usage` of a call to `reference` when nobody did, and gives the estimate to count apart
/// when nobody can (0 otherwise). A usage that already has a cost is left as it is.
pub(crate) fn settle(config_dir: &Path, reference: &str, usage: &mut Usage) -> f64 {
    if usage.cost.is_some() {
        return 0.0;
    }
    // The settings file is read only for a call nobody priced.
    settle_with(&providers::load(config_dir), reference, usage)
}

fn settle_with(file: &ProvidersFile, reference: &str, usage: &mut Usage) -> f64 {
    if usage.cost.is_some() {
        return 0.0;
    }
    match lookup(file, reference) {
        (_, Some(pricing)) => {
            usage.cost = pricing.cost(usage);
            0.0
        }
        (PriceSource::Unknown, None) => providers::price_before(reference)
            .unwrap_or_else(|| ESTIMATE.pricing())
            .cost(usage)
            .map_or(0.0, |c| c.total),
        _ => 0.0,
    }
}

/// How each of `references` is priced, for the settings' list.
pub(crate) fn views(config_dir: &Path, references: &[String]) -> Vec<PriceView> {
    let file = providers::load(config_dir);
    references
        .iter()
        .map(|reference| {
            let (source, pricing) = lookup(&file, reference);
            PriceView {
                reference: reference.clone(),
                source,
                price: pricing.map(|p| ModelPrice {
                    input: p.input,
                    output: p.output,
                    cache_read: if source == PriceSource::Own {
                        file.model_prices[reference].cache_read
                    } else {
                        p.cache_read
                    },
                }),
            }
        })
        .collect()
}

/// Saves the person's price for `reference`, or removes it with `None`.
pub(crate) fn set(
    config_dir: &Path,
    reference: &str,
    price: Option<ModelPrice>,
) -> Result<(), crate::chat::error::ChatError> {
    if let Some(p) = &price {
        if !valid(p) || p.input > 10_000.0 || p.output > 10_000.0 {
            return Err(crate::chat::error::ChatError::Invalid(
                "A price is a number of dollars per million tokens, from 0 to 10000.".into(),
            ));
        }
    }
    let mut file = providers::load(config_dir);
    match price {
        Some(p) => file.model_prices.insert(reference.to_string(), p),
        None => file.model_prices.remove(reference),
    };
    providers::save(config_dir, &file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// [`super::settle_with`] for a person who entered only these prices.
    fn settle_with(own: &BTreeMap<String, ModelPrice>, reference: &str, usage: &mut Usage) -> f64 {
        let file = ProvidersFile {
            model_prices: own.clone(),
            ..Default::default()
        };
        super::settle_with(&file, reference, usage)
    }

    #[test]
    fn a_model_newer_than_the_catalog_is_estimated_at_the_version_before() {
        let none = BTreeMap::new();
        let mut listed = usage(1_000_000, 100_000);
        assert_eq!(
            settle_with(&none, "openai/claude-opus-5-5", &mut listed),
            0.0
        );
        let mut newer = usage(1_000_000, 100_000);
        let estimate = settle_with(&none, "openai/claude-opus-5-99", &mut newer);
        assert_eq!(Some(estimate), listed.cost.map(|c| c.total));
        // It stays an estimate: nobody said this model's price.
        assert!(newer.cost.is_none());
    }

    #[test]
    fn cached_input_is_discounted_but_still_charged() {
        let mut cached = usage(1_000_000, 0);
        cached.cached_input_tokens = Some(1_000_000);
        let own = ModelPrice {
            input: 10.0,
            ..Default::default()
        };
        assert_eq!(own.pricing().cost(&cached).unwrap().total, 1.0);
        assert_eq!(
            ModelPrice {
                cache_read: Some(0.5),
                ..own
            }
            .pricing()
            .cost(&cached)
            .unwrap()
            .total,
            0.5
        );
        let guess = settle_with(&BTreeMap::new(), "mock/unlisted", &mut cached);
        assert!(
            guess > 0.0
                && guess < settle_with(&BTreeMap::new(), "mock/unlisted", &mut usage(1_000_000, 0))
        );
    }

    fn usage(input: u64, output: u64) -> Usage {
        let mut u = Usage::new();
        u.input_tokens = Some(input);
        u.output_tokens = Some(output);
        u
    }

    #[test]
    fn a_gateway_model_takes_its_makers_price() {
        let none = BTreeMap::new();
        let mut gateway = usage(1_000_000, 100_000);
        assert_eq!(
            settle_with(&none, "openai/claude-sonnet-5-5", &mut gateway),
            0.0
        );
        let mut maker = usage(1_000_000, 100_000);
        settle_with(&none, "anthropic/claude-sonnet-5-5", &mut maker);
        let cost = gateway.cost.expect("priced").total;
        assert!(cost > 0.0);
        assert!((cost - maker.cost.expect("priced").total).abs() < 1e-9);
        // A reseller's id that carries its maker.
        let mut nested = usage(1_000_000, 0);
        settle_with(&none, "openrouter/anthropic/claude-sonnet-5-5", &mut nested);
        assert!(nested.cost.is_some());
    }

    #[test]
    fn the_persons_price_wins() {
        let own = BTreeMap::from([(
            "openai/claude-sonnet-5-5".to_string(),
            ModelPrice {
                input: 1.0,
                output: 10.0,
                cache_read: None,
            },
        )]);
        let mut u = usage(2_000_000, 100_000);
        settle_with(&own, "openai/claude-sonnet-5-5", &mut u);
        assert!((u.cost.expect("priced").total - 3.0).abs() < 1e-9);
    }

    #[test]
    fn a_model_here_is_free_and_an_unknown_one_is_estimated() {
        let none = BTreeMap::new();
        let mut here = usage(1_000_000, 1_000_000);
        let local = format!("{}/qwen3-4b", crate::chat::local_models::VENDOR);
        assert_eq!(settle_with(&none, &local, &mut here), 0.0);
        assert!(here.cost.is_none());
        let mut unknown = usage(1_000_000, 100_000);
        let estimate = settle_with(&none, "openai/no-such-model-anywhere", &mut unknown);
        assert!(unknown.cost.is_none(), "an estimate is never a cost");
        assert!((estimate - 22.5).abs() < 1e-9, "15 + 0.1 × 75");
    }

    #[test]
    fn a_reported_cost_is_kept() {
        let mut u = usage(1_000, 1_000).cost(rig_core::completion::Cost::from_total(0.5));
        assert_eq!(
            settle_with(&BTreeMap::new(), "openai/unknown-x", &mut u),
            0.0
        );
        assert!((u.cost.expect("kept").total - 0.5).abs() < 1e-9);
    }
}
