//! Reranking (Open WebUI's and Onyx's step): a model reads the question beside each candidate
//! passage and orders them by how well they answer it. The built-in Qwen3-Reranker-0.6B runs on
//! its own `llama-server` (R5.6); a server the user set (Cohere, Jina, Voyage, llama.cpp, vLLM,
//! Infinity, TEI) works as before. Its key is `rerank` in the keychain.

use crate::chat::error::ChatError;
use crate::chat::libraries::Passage;

use super::local::{on_this_computer, LocalServer};
use super::{EmbeddingSettings, BUILTIN, RERANK_SECRET};

/// A reranker ready to be called.
#[derive(Debug, Clone)]
pub(in crate::chat::grounding) struct Reranker {
    url: String,
    model: String,
    /// The built-in server's key; a server the user set has its key read from the keychain
    /// only when it is called.
    key: Option<String>,
    /// The built-in one, on the app's `llama-server`.
    built_in: bool,
}

impl Reranker {
    /// Whether it runs on this computer, so what it reads stays here.
    pub(in crate::chat::grounding) fn here(&self) -> bool {
        self.built_in || on_this_computer(&self.url)
    }
}

/// The reranker set up, when one can run now. The built-in one counts only once it is
/// downloaded and this computer has `llama-server`; until then there is none, and the ranking
/// before reranking stands. An error is one that was there and could not start.
pub(in crate::chat::grounding) async fn resolve(
    local: &dyn LocalServer,
    settings: &EmbeddingSettings,
) -> Result<Option<Reranker>, ChatError> {
    if settings.rerank_url.is_empty() || settings.rerank_model.is_empty() {
        return Ok(None);
    }
    if settings.rerank_url == BUILTIN {
        return Ok(local
            .endpoint(&settings.rerank_model)
            .await?
            .map(|served| Reranker {
                url: served.base_url,
                model: settings.rerank_model.clone(),
                key: Some(served.key),
                built_in: true,
            }));
    }
    Ok(Some(Reranker {
        url: settings.rerank_url.clone(),
        model: settings.rerank_model.clone(),
        key: None,
        built_in: false,
    }))
}

async fn rerank_key() -> Result<String, ChatError> {
    Ok(crate::chat::secrets::local()?
        .load(RERANK_SECRET)
        .await
        .map_err(ChatError::Invalid)?
        .unwrap_or_default())
}

/// The candidates' order by the reranker at the settings' URL: `(index, relevance)`, best
/// first, at most `k`.
#[cfg(test)]
pub(in crate::chat::grounding) async fn rerank(
    settings: &EmbeddingSettings,
    key: &str,
    query: &str,
    candidates: &[Passage],
    k: usize,
) -> Result<Vec<(usize, f64)>, ChatError> {
    let reranker = Reranker {
        url: settings.rerank_url.clone(),
        model: settings.rerank_model.clone(),
        key: Some(key.to_string()),
        built_in: false,
    };
    let texts: Vec<&str> = candidates.iter().map(|p| p.text.as_str()).collect();
    order(None, &reranker, query, &texts, k).await
}

/// The order of `texts` by `reranker`: `(index, relevance)`, best first, at most `k`.
pub(in crate::chat::grounding) async fn order(
    config_dir: Option<&std::path::Path>,
    reranker: &Reranker,
    query: &str,
    texts: &[&str],
    k: usize,
) -> Result<Vec<(usize, f64)>, ChatError> {
    // The built-in reranker reads every candidate on the processor: a busy computer needs
    // longer than a reranking service does.
    let wait = if reranker.built_in { 90 } else { 30 };
    crate::chat::egress::receipt::vector(
        config_dir,
        crate::chat::egress::receipt::Operation::Rerank,
        &reranker.url,
    )?;
    let client = crate::support::http::client(&reranker.url, std::time::Duration::from_secs(wait))
        .map_err(ChatError::Invalid)?;
    let url = format!("{}/rerank", reranker.url.trim_end_matches('/'));
    let body = if reranker.built_in {
        // llama.cpp picks the Jina or the TEI format by the key that carries the documents
        // (its server README), so it gets one: Jina's.
        serde_json::json!({
            "model": reranker.model,
            "query": query,
            "documents": texts,
            "top_n": k,
        })
    } else {
        serde_json::json!({
            "model": reranker.model,
            "query": query,
            "documents": texts,
            // Hugging Face TEI reads `texts`.
            "texts": texts,
            "top_n": k,
        })
    };
    let key = match &reranker.key {
        Some(key) => key.clone(),
        None => rerank_key().await.unwrap_or_default(),
    };
    let mut request = client.post(&url).json(&body);
    if !key.is_empty() {
        request = request.bearer_auth(&key);
    }
    let response = request.send().await.map_err(ChatError::internal)?;
    let status = response.status();
    let body: serde_json::Value = response.json().await.map_err(|e| {
        ChatError::Invalid(format!("the reranker answered {status} without JSON: {e}"))
    })?;
    if !status.is_success() {
        return Err(ChatError::Invalid(format!(
            "the reranker answered {status}: {}",
            body.get("error")
                .or_else(|| body.get("message"))
                .map_or_else(|| body.to_string(), |e| e.to_string())
                .chars()
                .take(200)
                .collect::<String>()
        )));
    }
    parse_rerank(&body, texts.len(), k)
}

/// The candidates in the reranker's order, each with its relevance as its score.
pub(in crate::chat::grounding) fn apply(
    candidates: &[Passage],
    order: Vec<(usize, f64)>,
) -> Vec<Passage> {
    order
        .into_iter()
        .filter_map(|(i, score)| {
            candidates.get(i).cloned().map(|p| Passage {
                score: (score * 1000.0).round() / 1000.0,
                ..p
            })
        })
        .collect()
}

/// [`apply`] when only the candidates at `open` were read: the others keep their places, and the
/// open ones share the rest in the reranker's order, those it left out after the ones it ranked.
pub(in crate::chat::grounding) fn apply_around(
    candidates: Vec<Passage>,
    open: &[usize],
    order: Vec<(usize, f64)>,
    k: usize,
) -> Vec<Passage> {
    let read: Vec<Passage> = open.iter().map(|&i| candidates[i].clone()).collect();
    let ranked: Vec<usize> = order.iter().map(|(i, _)| *i).collect();
    let left = (0..read.len()).filter(|i| !ranked.contains(i));
    let left: Vec<Passage> = left.map(|i| read[i].clone()).collect();
    let mut next = apply(&read, order).into_iter().chain(left);
    let place = |(i, p)| match open.contains(&i) {
        true => next.next(),
        false => Some(p),
    };
    let placed = candidates.into_iter().enumerate().filter_map(place);
    placed.take(k).collect()
}

/// Reads `{"results": [{"index", "relevance_score"}]}` (Cohere, Jina, llama.cpp, vLLM) or
/// `[{"index", "score"}]` (TEI).
pub(in crate::chat::grounding) fn parse_rerank(
    body: &serde_json::Value,
    n: usize,
    k: usize,
) -> Result<Vec<(usize, f64)>, ChatError> {
    let items = body
        .get("results")
        .or_else(|| body.get("data"))
        .unwrap_or(body)
        .as_array()
        .ok_or_else(|| ChatError::Invalid("the reranker's answer has no results".into()))?;
    let mut out: Vec<(usize, f64)> = items
        .iter()
        .filter_map(|r| {
            let index = r.get("index")?.as_u64()? as usize;
            let score = r
                .get("relevance_score")
                .or_else(|| r.get("score"))?
                .as_f64()?;
            (index < n).then_some((index, score))
        })
        .collect();
    if out.is_empty() {
        return Err(ChatError::Invalid("the reranker returned no scores".into()));
    }
    out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    out.dedup_by_key(|(i, _)| *i);
    out.truncate(k);
    Ok(out)
}
