//! What the model catalog that comes with the app says of a model: rig's, with a newer copy of
//! models.dev laid over it (`scripts/sync-model-catalog.py`). Nothing is fetched while it runs.

use std::sync::LazyLock;

use rig_core::catalog::{Catalog, ModelSpec};
use rig_core::providers::registry::{Format, ProviderId};

const MODELS_DEV: &str = include_str!("catalog/models-dev.json");

/// The models the app knows. What rig reviewed by hand stays; prices, limits and new models come
/// from the copy of models.dev.
pub fn catalog() -> &'static Catalog {
    static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
        #[allow(clippy::disallowed_methods)]
        let rigs = Catalog::builtin();
        // A test holds the copy to load whole; without it the app would still know rig's models.
        match Catalog::from_models_dev(MODELS_DEV) {
            Ok((newer, _)) => rigs.with_models_dev(&newer),
            Err(_) => rigs.clone(),
        }
    });
    &CATALOG
}

/// The catalog's entry for `reference` (`vendor/model`, or the older `vendor/format:model`), as
/// [`Catalog::resolve`] finds it. For a model that is not listed (a custom one, one of a server on
/// this computer), that function also compares its name with every name in the catalog, to suggest
/// others, which took a tenth of a second and more each time. This only looks for the name.
pub fn listed(reference: &str) -> Option<&'static ModelSpec> {
    let (vendor, id) = reference.split_once('/')?;
    let model = match id.split_once(':') {
        Some((format, model)) if Format::named(format).is_some() => model,
        _ => id,
    };
    let found = catalog().get(ProviderId::catalog(vendor)?, model)?;
    Some(found.spec)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Clippy refuses `resolve` everywhere else (`clippy.toml`), so no lookup compares names.
    #[allow(clippy::disallowed_methods)]
    fn resolved(reference: &str) -> Option<&'static ModelSpec> {
        let found = catalog().resolve(reference);
        found.ok().map(|found| found.spec)
    }

    #[test]
    fn the_copy_of_models_dev_loads_whole() {
        let (newer, skipped) = Catalog::from_models_dev(MODELS_DEV).unwrap();
        assert!(skipped.is_empty(), "{skipped:?}");
        assert!(newer.iter().count() > 300);
        for spec in newer.iter() {
            let reference = format!("{}/{}", spec.provider.vendor(), spec.id);
            assert!(listed(&reference).is_some(), "{reference}");
        }
    }

    #[test]
    fn a_model_newer_than_rigs_catalog_is_known_and_called_as_the_version_before() {
        let opus = listed("anthropic/claude-opus-5-6").unwrap();
        assert_eq!(opus.context_window, Some(1_000_000));
        let price = opus.pricing.unwrap();
        assert_eq!((price.input, price.output), (4.0, 20.0));
        let before = listed("anthropic/claude-opus-5-5").unwrap();
        assert!(before.compat.adaptive_thinking);
        assert_eq!(opus.compat, before.compat);
        assert_eq!(opus.sampling, before.sampling);
    }

    #[test]
    fn a_model_is_found_as_the_catalog_finds_it() {
        for spec in catalog().iter() {
            let reference = format!("{}/{}", spec.provider.vendor(), spec.id);
            assert_eq!(listed(&reference), Some(spec), "{reference}");
            assert_eq!(resolved(&reference), Some(spec), "{reference}");
            let (vendor, id) = (spec.provider.vendor(), &spec.id);
            for written in [
                format!("{vendor}/openai:{id}"),
                format!("{vendor}/{id}-20260601"),
            ] {
                assert_eq!(listed(&written), resolved(&written), "{written}");
            }
        }
        for reference in [
            "anthropic/claude-haiku-5-5-20260601",
            "openai/openai:gpt-5.5",
            "openai/house-model-7",
            "ollama/house:9b",
            "openai/maker/house-model-7",
            "nobody/nothing",
            "openai/openai:",
            "openai/",
            "/gpt-5.5",
            "gpt-5.5",
            "",
        ] {
            assert_eq!(listed(reference), resolved(reference), "{reference}");
        }
        assert!(listed("anthropic/claude-haiku-5-5-20260601").is_some());
        assert!(listed("openai/openai:gpt-5.5").is_some());
        assert!(listed("openai/house-model-7").is_none());
    }
}
