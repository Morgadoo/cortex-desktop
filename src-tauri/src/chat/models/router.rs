//! Automático (Onyx's auto model router, now the Decisor's; R5.8): each message goes to the
//! profile that suits it, so quick questions stay quick and cheap and demanding ones get the
//! stronger model. [`route`] is the keyword heuristic the Decisor starts from
//! (`decisor/routing.rs`); the advanced "Auto model" pins, when set, stand in for Rápido and
//! Inteligente.

use crate::chat::providers::{self, ModelView};
use crate::chat::store::RouteReason;

/// The reference the model picker uses for Automático.
pub const AUTO: &str = "auto/router";

/// Which model a message goes to, and why, in a few words and as the window names it.
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub strong: bool,
    pub reason: &'static str,
    pub(crate) signal: RouteReason,
}

/// Words that mark work worth the stronger model, in a few languages.
const DEMANDING: &[&str] = &[
    "analy",
    "analis",
    "anális",
    "análise",
    "compare",
    "compar",
    "plan ",
    "design",
    "architect",
    "debug",
    "refactor",
    "prove",
    "proof",
    "derive",
    "step by step",
    "in detail",
    "thorough",
    "strategy",
    "estratég",
    "evaluate",
    "trade-off",
    "tradeoff",
    "review",
    "optimi",
    "write a report",
    "write an essay",
    "business plan",
    "research",
    "investig",
    "explain why",
    "porquê",
    "por qué",
];

/// Picks the model for a message: the strong one for code, long or attached input, images,
/// several questions at once, and words that ask for analysis or design; the fast one otherwise.
pub(crate) fn route(text: &str, images: usize) -> Route {
    let lower = text.to_lowercase();
    if text.contains("```") || text.contains("<attachment") {
        return Route {
            strong: true,
            reason: if text.contains("```") {
                "code in the message"
            } else {
                "attached content"
            },
            signal: if text.contains("```") {
                RouteReason::Code
            } else {
                RouteReason::Attachment
            },
        };
    }
    if images > 0 {
        return Route {
            strong: true,
            reason: "an image to look at",
            signal: RouteReason::Image,
        };
    }
    if text.chars().count() > 1_200 {
        return Route {
            strong: true,
            reason: "a long message",
            signal: RouteReason::Long,
        };
    }
    if text.matches('?').count() >= 3 {
        return Route {
            strong: true,
            reason: "several questions at once",
            signal: RouteReason::Questions,
        };
    }
    let code_words = [
        "fn ",
        "def ",
        "class ",
        "function ",
        "select ",
        "import ",
        "=>",
        "();",
        "#include",
    ];
    if code_words.iter().any(|w| lower.contains(w)) {
        return Route {
            strong: true,
            reason: "code in the message",
            signal: RouteReason::Code,
        };
    }
    if DEMANDING.iter().any(|w| lower.contains(w)) {
        return Route {
            strong: true,
            reason: "it asks for analysis or design",
            signal: RouteReason::Analysis,
        };
    }
    Route {
        strong: false,
        reason: "a quick message",
        signal: RouteReason::Simple,
    }
}

/// The fast and strong pins, when both are set.
pub(in crate::chat) fn models(file: &providers::ProvidersFile) -> Option<(String, String)> {
    Some((
        file.router_fast.clone().filter(|m| !m.is_empty())?,
        file.router_strong.clone().filter(|m| !m.is_empty())?,
    ))
}

/// The model an errand on Automático uses: the fast pin, else Rápido.
pub(in crate::chat) fn errand_model(file: &providers::ProvidersFile) -> String {
    file.router_fast
        .clone()
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| crate::chat::profiles::Profile::Fast.reference())
}

/// The Automático entry for the model list: always there, since the profiles are its rungs.
pub(in crate::chat::models) fn model_view() -> ModelView {
    ModelView {
        reference: AUTO.into(),
        vendor: "auto".into(),
        provider_label: "Auto".into(),
        id: "router".into(),
        name: "Automatic".into(),
        reasoning: false,
        tools: true,
        context_window: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_messages_go_fast_and_demanding_ones_strong() {
        assert!(!route("What's the capital of Portugal?", 0).strong);
        assert!(!route("Thanks! And tomorrow's date?", 0).strong);
        assert_eq!(
            route("Fix this:\n```rust\nfn main() {}\n```", 0).reason,
            "code in the message"
        );
        assert!(route("Why does `def foo(x):` fail in Python?", 0).strong);
        assert_eq!(
            route("What is in this picture?", 1).reason,
            "an image to look at"
        );
        assert_eq!(
            route("Compare Postgres and SQLite for a desktop app", 0).reason,
            "it asks for analysis or design"
        );
        assert_eq!(
            route("Summarize it\n<attachment name=\"a.txt\">x</attachment>", 0).reason,
            "attached content"
        );
        assert_eq!(route(&"word ".repeat(300), 0).reason, "a long message");
        assert_eq!(
            route("Who? What? When?", 0).reason,
            "several questions at once"
        );
        assert!(route("Faz uma análise do mercado", 0).strong);
    }
}
