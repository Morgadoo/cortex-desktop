//! What the model catalog that comes with the app says of a model.

use rig_core::catalog::{Catalog, ModelSpec};
use rig_core::providers::registry::{Format, ProviderId};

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
    let found = Catalog::builtin().get(ProviderId::catalog(vendor)?, model)?;
    Some(found.spec)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Clippy refuses `resolve` everywhere else (`clippy.toml`), so no lookup compares names.
    #[allow(clippy::disallowed_methods)]
    fn resolved(reference: &str) -> Option<&'static ModelSpec> {
        let found = Catalog::builtin().resolve(reference);
        found.ok().map(|found| found.spec)
    }

    #[test]
    fn a_model_is_found_as_the_catalog_finds_it() {
        for spec in Catalog::builtin().iter() {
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
