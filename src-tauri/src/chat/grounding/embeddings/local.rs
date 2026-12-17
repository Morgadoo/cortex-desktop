//! The seam between retrieval and the servers that run its built-in models (R5.6): retrieval asks
//! for the endpoint of a model by id; the app answers with R5.2's managed `llama-server`, one
//! per role, and the tests with a fake. Also what counts as "on this computer" for retrieval.

use futures::future::BoxFuture;

use crate::chat::error::ChatError;

/// A server answering for one model: its OpenAI-style base URL (ending in `/v1`) and key.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Served {
    pub base_url: String,
    pub key: String,
}

/// Who serves built-in retrieval models.
pub(crate) trait LocalServer: Send + Sync {
    /// The server for `model`, started if needed; `None` when this computer cannot serve it
    /// (not downloaded, or no `llama-server`).
    fn endpoint<'a>(&'a self, model: &'a str) -> BoxFuture<'a, Result<Option<Served>, ChatError>>;
}

/// The app's: the managed `llama-server` of each retrieval role.
pub(crate) struct Sidecars;

impl LocalServer for Sidecars {
    fn endpoint<'a>(&'a self, model: &'a str) -> BoxFuture<'a, Result<Option<Served>, ChatError>> {
        Box::pin(async move {
            Ok(crate::chat::local_models::serve_retrieval(model)
                .await?
                .map(|e| Served {
                    base_url: format!("http://127.0.0.1:{}/v1", e.port),
                    key: e.key,
                }))
        })
    }
}

/// Whether built-in `model` runs on `llama-server` (harrier, the reranker), not on candle.
pub(crate) fn served(model: &str) -> bool {
    crate::chat::local_models::entry(model).is_some_and(crate::chat::local_models::served_retrieval)
}

/// harrier's retrieval instruction (its model card): a query carries it, a passage does not.
const HARRIER_QUERY: &str =
    "Instruct: Given a web search query, retrieve relevant passages that answer the query\nQuery: ";

/// The text embedded for a search query with `model`: harrier's (built in, or a server that
/// names it so) get their instruction; other models, the query as it is.
pub(crate) fn query_text(model: &str, query: &str) -> String {
    if model.to_lowercase().contains("harrier") {
        format!("{HARRIER_QUERY}{query}")
    } else {
        query.to_string()
    }
}

/// Whether a model at `base_url` runs on this computer: built in, or a server on this machine.
pub(crate) fn on_this_computer(base_url: &str) -> bool {
    base_url == super::BUILTIN
        || url::Url::parse(base_url).is_ok_and(|u| {
            matches!(
                u.host_str(),
                Some("localhost" | "127.0.0.1" | "[::1]" | "::1")
            )
        })
}
