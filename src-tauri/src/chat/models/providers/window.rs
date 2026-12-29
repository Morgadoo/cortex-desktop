//! How much one request to a model of a service may hold, also when the bundled catalog does not
//! list the model where it is served: a gateway's, or one newer than the catalog.

use cortex_kernel::catalog::catalog;
use rig_core::catalog::{ModelSpec, Pricing};

use super::{catalog_spec, info, split_reference, MAKERS};

/// The tokens a request to `reference` may hold, as its entry, its maker's, or that of the version
/// just before it says; `None` when none does. A server on this computer holds what it was
/// started with, whatever its model could take, so its models are only looked up as listed.
pub(in crate::chat) fn listed_window(reference: &str) -> Option<u64> {
    let (vendor, id) = split_reference(reference)?;
    let spec = if info(vendor).is_some_and(|p| p.local) {
        super::listed(reference)
    } else {
        // A reseller's id may carry its maker (`openrouter/anthropic/claude-sonnet-4.5`).
        let name = id.rsplit('/').next().unwrap_or(id);
        catalog_spec(reference)
            .or_else(|| catalog_spec(id))
            .or_else(|| version_before(name))
    }?;
    spec.max_input_tokens.or(spec.context_window).map(u64::from)
}

/// The price of the version just before `reference`, for a model that nobody prices yet: what it
/// costs is then an estimate, but not one several times too high.
pub(in crate::chat) fn price_before(reference: &str) -> Option<Pricing> {
    let (_, id) = split_reference(reference)?;
    version_before(id.rsplit('/').next().unwrap_or(id))?.pricing
}

/// The newest model a maker lists that differs from `id` only by an earlier minor version:
/// Claude Opus 5.5 for 5.6. Another major version or another variant can hold much less.
fn version_before(id: &str) -> Option<&'static ModelSpec> {
    let (family, minor) = version(id)?;
    catalog()
        .iter()
        .filter(|spec| {
            MAKERS.contains(&spec.provider.vendor()) && spec.provider.vendor() != "ollama"
        })
        .filter_map(|spec| {
            let (of, listed) = version(&spec.id)?;
            (of == family && listed < minor).then_some((listed, spec))
        })
        .max_by_key(|(listed, _)| *listed)
        .map(|(_, spec)| spec)
}

/// `id` without its minor version, and that version (0 when it names none).
/// `claude-opus-5-6` and `gpt-6.3-astra` have one; a date is not one.
fn version(id: &str) -> Option<(String, u32)> {
    let number = |part: &str| {
        (part.len() <= 2)
            .then(|| part.parse::<u32>().ok())
            .flatten()
    };
    let parts: Vec<&str> = id.split(['-', '.']).collect();
    let major = parts.iter().position(|part| number(part).is_some())?;
    let minor = parts.get(major + 1).and_then(|part| number(part));
    let mut family = parts;
    if minor.is_some() {
        family.remove(major + 1);
    }
    Some((family.join("-"), minor.unwrap_or(0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_behind_a_gateway_has_the_window_of_its_maker() {
        for (reference, window) in [
            ("openai/claude-opus-5-5", 1_000_000),
            ("openrouter/anthropic/claude-opus-5-5", 1_000_000),
            ("openai/gpt-6.1-sol", 922_000),
            ("openai/grok-4.7", 500_000),
        ] {
            assert_eq!(listed_window(reference), Some(window), "{reference}");
        }
    }

    #[test]
    fn a_model_newer_than_the_catalog_has_the_window_of_the_version_before() {
        for reference in ["openai/claude-opus-5-99", "anthropic/claude-opus-5-99"] {
            assert_eq!(listed_window(reference), Some(1_000_000), "{reference}");
        }
        assert_eq!(listed_window("openai/gpt-6.99-astra"), Some(922_000));
        // Nothing says what these hold: a new major version, another variant, another name.
        for reference in [
            "openai/claude-opus-99",
            "openai/gpt-6.99-tiny",
            "openai/house-7",
        ] {
            assert_eq!(listed_window(reference), None, "{reference}");
        }
        // The person's own server may hold less than the model could.
        assert_eq!(listed_window("ollama/claude-opus-5-5"), None);
    }

    #[test]
    fn a_version_is_told_from_a_date_and_a_size() {
        let of = |id| version(id).map(|(family, minor)| format!("{family} {minor}"));
        assert_eq!(of("claude-opus-5-6").unwrap(), "claude-opus-5 6");
        assert_eq!(of("claude-opus-5").unwrap(), "claude-opus-5 0");
        assert_eq!(of("gpt-6.3-astra").unwrap(), "gpt-6-astra 3");
        assert_eq!(
            of("claude-opus-4-20250514").unwrap(),
            "claude-opus-4-20250514 0"
        );
        assert_eq!(of("house-model"), None);
    }
}
