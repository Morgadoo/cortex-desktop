//! The local tier: a probability per option from one forward pass of a model on this computer.
//!
//! Two readers (R5.11): a native decision model, Laya, on `/v1/systemone` (`systemone.rs`), and,
//! as its fallback, the first token's log probabilities of the chat model `llama-server` already
//! serves (report 05 §4.5, the path without `/v1/systemone`; R5.7). "Modelo do Decisor" picks
//! (`pick`). With "Rápido (vetores)" (R5.13) a source's fast first pass (`vectors.rs`) answers
//! the routing questions when it is clearly sure, and the generative reader the rest. Whatever the reader, the tier only talks to this computer (`on_this_computer`), so
//! Privado holds through it.
//!
//! The generative reader's steps each avoids a way such reads go silently wrong (privatemode-decisions `AGENTS.md`):
//! options are numbered and the question comes before the state; the answer is prefilled with
//! `answer=`; each number's token id comes from the serving model's own tokenizer; a grammar
//! allows only those numbers; probabilities are matched by token id, never by text, and
//! renormalised over the options; and a read where the options hold little of the probability
//! is refused rather than trusted.
//!
//! Adapted from privatemode-decisions (https://github.com/edgelesssys/privatemode-decisions),
//! MIT License, Copyright (c) 2026 Edgeless Systems GmbH; the full notice is in
//! THIRD-PARTY-NOTICES.md. Its vLLM-only fields are replaced by llama.cpp's `/tokenize`,
//! `grammar` and `logprobs` with token ids.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde_json::{json, Value};

use super::{prompt_body, systemone, vectors, Guess, Question, State, PREAMBLE};
use crate::chat::error::ChatError;
use crate::chat::local_models::device::DecisorModel;

/// The prefill the option number follows; `=` is followed by a digit, unlike `: `.
const PREFILL: &str = "answer=";
/// How many alternatives the server lists for the first token. Options are read from this list,
/// so it is generous: llama.cpp has no cap and the cost is small.
const TOP: usize = 64;
/// Below this share of the probability on the options, formatting won the position.
const MIN_OPTION_MASS: f64 = 0.5;
/// Token ids are probed again after this: a restarted server may serve another model.
const IDS_MAX_AGE: Duration = Duration::from_secs(600);
const TIMEOUT: Duration = Duration::from_secs(10);

/// How to reach a local OpenAI-compatible server.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LocalEndpoint {
    /// With or without `/v1`.
    pub base_url: String,
    /// Sent as a bearer token when set (the sidecar makes one per start).
    pub key: Option<String>,
    pub model: String,
    pub api: Api,
}

/// How a local server is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Api {
    /// A generative model: grammar, prefill and first-token log probabilities (R5.7).
    Grammar,
    /// A native decision model on llama.cpp's `/v1/systemone` (Laya; R5.11).
    SystemOne,
}

/// Where the local tier finds its server when it needs one; `None` when there is none now.
#[async_trait]
pub(crate) trait LocalSource: Send + Sync {
    async fn endpoint(&self) -> Option<LocalEndpoint>;

    fn chat_reader(&self) -> Option<LocalEndpoint> {
        None
    }

    /// A fast first answer before any server is read ("Rápido (vetores)", R5.13); `None` to go
    /// on to the endpoint's reader.
    async fn fast(&self, _state: &State, _question: &Question) -> Option<Guess> {
        None
    }
}

/// A fixed address: a server the user runs, or a test's.
#[async_trait]
impl LocalSource for LocalEndpoint {
    async fn endpoint(&self) -> Option<LocalEndpoint> {
        Some(self.clone())
    }
}

/// The app's local models, as "Modelo do Decisor" says: the chat model the app's `llama-server`
/// is serving right now (the default), or the selected decision server when ready (asking for it
/// starts it in the background, on the processor), else that chat model. It never starts, stops or swaps the chat's server: the
/// Decisor must not take the graphics card from the chat (R5.5 decides who owns it), so with
/// neither running the tier is simply unavailable.
pub(crate) struct SidecarSource;

#[async_trait]
impl LocalSource for SidecarSource {
    async fn endpoint(&self) -> Option<LocalEndpoint> {
        use crate::chat::local_models as models;
        pick(
            models::decisor_model(),
            |id| {
                let (model, base_url, key) = models::decisor_server(id)?;
                Some(LocalEndpoint {
                    base_url,
                    key: Some(key),
                    model,
                    api: Api::SystemOne,
                })
            },
            || self.chat_reader(),
        )
    }

    fn chat_reader(&self) -> Option<LocalEndpoint> {
        let (model, base_url, key) = crate::chat::local_models::serving()?;
        crate::chat::local_models::give_way();
        Some(LocalEndpoint {
            base_url,
            key: Some(key),
            model,
            api: Api::Grammar,
        })
    }

    /// With "Rápido (vetores)": the centroids on harrier's server when it is ready and the sums
    /// are seeded. The first uses start harrier and seed the sums in the background, so no
    /// decision waits; until then the generative reader answers.
    async fn fast(&self, state: &State, question: &Question) -> Option<Guess> {
        use crate::chat::local_models as models;
        if models::decisor_model() != DecisorModel::Vectors
            || !vectors::QUESTIONS.contains(&question.id.as_str())
        {
            return None;
        }
        let (root, embedder) = vectors_embedder()?;
        if vectors::load(&root, &embedder.model).is_none() {
            if let Ok(lock) = models::decisor_vectors_lock().try_lock() {
                tokio::spawn(async move {
                    let _lock = lock;
                    if let Err(e) = vectors::seed(&root, &embedder).await {
                        log::warn!("the Decisor's vectors could not be seeded: {e}");
                    }
                });
            }
            return None;
        }
        vectors::guess(&root, &embedder, state, question).await
    }
}

/// The models folder and harrier's server, when "Rápido (vetores)" can read now.
fn vectors_embedder() -> Option<(std::path::PathBuf, vectors::Embedder)> {
    use crate::chat::local_models as models;
    let root = models::root().ok()?;
    let (base_url, key) = models::decisor_vectors_server()?;
    Some((
        root,
        vectors::Embedder {
            base_url,
            key: Some(key),
            model: models::HARRIER.to_string(),
        },
    ))
}

/// The person corrected or confirmed Automático's profile for `text`: with "Rápido (vetores)",
/// the message's vector is added to that profile's sum in the background. Only the sum is kept.
pub(crate) fn learn_in_background(question: &'static str, option: String, text: String) {
    use crate::chat::local_models as models;
    if models::decisor_model() != DecisorModel::Vectors
        || tokio::runtime::Handle::try_current().is_err()
    {
        return;
    }
    let Some((root, embedder)) = vectors_embedder() else {
        return;
    };
    tokio::spawn(async move {
        let _lock = models::decisor_vectors_lock().lock().await;
        if let Err(e) = vectors::learn(&root, &embedder, question, &option, &text).await {
            log::warn!("the Decisor's vectors did not learn: {e}");
        }
    });
}

/// Only ask for a decision server when explicitly selected. Until it is ready, use chat.
pub(crate) fn pick(
    choice: DecisorModel,
    decision: impl FnOnce(&'static str) -> Option<LocalEndpoint>,
    generative: impl FnOnce() -> Option<LocalEndpoint>,
) -> Option<LocalEndpoint> {
    match choice {
        DecisorModel::Flash => decision(crate::chat::local_models::FLASH).or_else(generative),
        DecisorModel::Laya => decision(crate::chat::local_models::LAYA).or_else(generative),
        DecisorModel::Generative | DecisorModel::Vectors => generative(),
        DecisorModel::Off => None,
    }
}

/// Whether `base_url` is on this computer: a loopback address or `localhost`. The local tier
/// asks nothing else, so no state leaves through it, with Privado on or off (#135).
pub(crate) fn on_this_computer(base_url: &str) -> bool {
    use std::net::IpAddr;
    let Ok(url) = url::Url::parse(base_url.trim()) else {
        return false;
    };
    match url.host() {
        Some(url::Host::Domain(name)) => name.eq_ignore_ascii_case("localhost"),
        Some(url::Host::Ipv4(ip)) => IpAddr::V4(ip).is_loopback(),
        Some(url::Host::Ipv6(ip)) => IpAddr::V6(ip).is_loopback(),
        None => false,
    }
}

/// Token ids per server root, model and option count, with when they were probed.
type IdCache = HashMap<(String, String, usize), (Instant, Vec<u32>)>;

/// The tier: its source, the token ids it probed, and how long a request may take.
pub(crate) struct LocalTier {
    source: Arc<dyn LocalSource>,
    ids: Mutex<IdCache>,
    timeout: Duration,
}

impl LocalTier {
    pub(crate) fn new(source: Arc<dyn LocalSource>) -> Self {
        LocalTier {
            source,
            ids: Mutex::new(HashMap::new()),
            timeout: TIMEOUT,
        }
    }

    /// The same tier with another request timeout: the measurement uses a long one, so a busy
    /// computer changes the latency it reports, not the answers.
    #[cfg(test)]
    pub(crate) fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// The model's answer, or `None` when there is no server, it fails, or its read is not
    /// reliable. Why is logged at debug level: falling through is normal.
    pub(crate) async fn guess(&self, state: &State, question: &Question) -> Option<Guess> {
        if let Some(guess) = self.source.fast(state, question).await {
            return Some(guess);
        }
        let endpoint = self.source.endpoint().await?;
        if !on_this_computer(&endpoint.base_url) {
            log::warn!("the local Decisor tier refused an address off this computer");
            return None;
        }
        let read = match endpoint.api {
            Api::SystemOne => self.read_systemone(&endpoint, state, question).await,
            Api::Grammar => self.read(&endpoint, state, question).await,
        };
        match read {
            Ok(guess) => Some(guess),
            Err(why) => {
                log::debug!("the local Decisor tier gave no answer: {why}");
                if endpoint.api == Api::SystemOne
                    && endpoint.model == crate::chat::local_models::FLASH
                {
                    let chat = self
                        .source
                        .chat_reader()
                        .filter(|e| on_this_computer(&e.base_url))?;
                    return self.read(&chat, state, question).await.ok();
                }
                None
            }
        }
    }

    async fn read(
        &self,
        endpoint: &LocalEndpoint,
        state: &State,
        question: &Question,
    ) -> Result<Guess, ChatError> {
        crate::chat::egress::check(crate::chat::egress::Purpose::Model, &endpoint.base_url)?;
        let client = crate::support::http::client(self.timeout).map_err(ChatError::internal)?;
        let root = root_url(&endpoint.base_url);
        let ids = self
            .option_ids(&client, endpoint, &root, question.options.len())
            .await?;
        let body = request(&endpoint.model, state, question);
        let reply: Value = send(
            &client,
            endpoint,
            &format!("{root}/v1/chat/completions"),
            &body,
        )
        .await?;
        let probabilities = read_options(&reply, &ids)?;
        let top = probabilities.iter().copied().fold(0.0, f64::max);
        Ok(Guess {
            probabilities,
            reason: format!(
                "the local model ({}) is {:.0}% sure",
                endpoint.model,
                top * 100.0
            ),
        })
    }

    /// Laya's answer on `/v1/systemone`: one `choice` question, read by option name.
    async fn read_systemone(
        &self,
        endpoint: &LocalEndpoint,
        state: &State,
        question: &Question,
    ) -> Result<Guess, ChatError> {
        crate::chat::egress::check(crate::chat::egress::Purpose::Model, &endpoint.base_url)?;
        let client = crate::support::http::client(self.timeout).map_err(ChatError::internal)?;
        let url = format!("{}/v1/systemone", root_url(&endpoint.base_url));
        let reply = send(
            &client,
            endpoint,
            &url,
            &systemone::request(state, question),
        )
        .await?;
        let probabilities = systemone::read(&reply, question)?;
        let top = probabilities.iter().copied().fold(0.0, f64::max);
        Ok(Guess {
            probabilities,
            reason: format!(
                "the decision model ({}) is {:.0}% sure",
                endpoint.model,
                top * 100.0
            ),
        })
    }

    /// The token id of each option number `0..n` on the serving model: `i` qualifies when
    /// `answer=<i>` tokenizes as `answer=` plus exactly one more token. Cached for a while.
    async fn option_ids(
        &self,
        client: &reqwest::Client,
        endpoint: &LocalEndpoint,
        root: &str,
        n: usize,
    ) -> Result<Vec<u32>, ChatError> {
        let key = (root.to_string(), endpoint.model.clone(), n);
        if let Some((at, ids)) = self.ids.lock().ok().and_then(|c| c.get(&key).cloned()) {
            if at.elapsed() < IDS_MAX_AGE {
                return Ok(ids);
            }
        }
        let url = format!("{root}/tokenize");
        let prefix = tokenize(client, endpoint, &url, PREFILL).await?;
        let mut ids = Vec::with_capacity(n);
        for i in 0..n {
            let tokens = tokenize(client, endpoint, &url, &format!("{PREFILL}{i}")).await?;
            match tokens.split_last() {
                Some((last, head)) if head == prefix.as_slice() => ids.push(*last),
                _ => {
                    return Err(unreliable(format!(
                        "option {i} is not a single token on this model"
                    )))
                }
            }
        }
        if let Ok(mut cache) = self.ids.lock() {
            cache.insert(key, (Instant::now(), ids.clone()));
        }
        Ok(ids)
    }
}

/// The server's address without a trailing `/` or `/v1`: `/tokenize` lives at the root.
fn root_url(base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    trimmed.strip_suffix("/v1").unwrap_or(trimmed).to_string()
}

async fn send(
    client: &reqwest::Client,
    endpoint: &LocalEndpoint,
    url: &str,
    body: &Value,
) -> Result<Value, ChatError> {
    let mut request = client.post(url).json(body);
    if let Some(key) = endpoint.key.as_deref().filter(|k| !k.is_empty()) {
        request = request.bearer_auth(key);
    }
    let response = request.send().await.map_err(ChatError::internal)?;
    if !response.status().is_success() {
        return Err(unreliable(format!("{url} answered {}", response.status())));
    }
    response.json().await.map_err(ChatError::internal)
}

async fn tokenize(
    client: &reqwest::Client,
    endpoint: &LocalEndpoint,
    url: &str,
    text: &str,
) -> Result<Vec<u32>, ChatError> {
    let body = json!({ "content": text, "add_special": false, "parse_special": false });
    let reply = send(client, endpoint, url, &body).await?;
    reply["tokens"]
        .as_array()
        .ok_or_else(|| unreliable("no tokens in the tokenizer's reply"))?
        .iter()
        .map(|t| {
            t.as_u64()
                .or_else(|| t["id"].as_u64())
                .and_then(|id| u32::try_from(id).ok())
                .ok_or_else(|| unreliable("a token without an id"))
        })
        .collect()
}

/// The chat request: preamble, question then state, the prefilled answer, one token held to
/// the option numbers by a grammar, and the first token's alternatives with their ids.
pub(crate) fn request(model: &str, state: &State, question: &Question) -> Value {
    json!({
        "model": model,
        "messages": [
            { "role": "system", "content": format!("{PREAMBLE} Reply with {PREFILL} and the number of the chosen option, nothing else.") },
            { "role": "user", "content": prompt_body(state, question) },
            // llama-server continues a trailing assistant message (prefill is on by default).
            { "role": "assistant", "content": PREFILL },
        ],
        "max_tokens": 1,
        "temperature": 0,
        "grammar": grammar(question.options.len()),
        "logprobs": true,
        "top_logprobs": TOP,
        "n_probs": TOP,
        // A thinking template would otherwise open a `<think>` block at the answer's position.
        "chat_template_kwargs": { "enable_thinking": false },
        "stream": false,
    })
}

/// GBNF allowing exactly one option number.
pub(crate) fn grammar(n: usize) -> String {
    let numbers: Vec<String> = (0..n).map(|i| format!("\"{i}\"")).collect();
    format!("root ::= {}", numbers.join(" | "))
}

/// The options' probabilities from the first token's alternatives, matched by token id and
/// renormalised over the options. An option not listed counts as 0. Refused when the server
/// lists no ids or the options hold less than `MIN_OPTION_MASS`.
pub(crate) fn read_options(reply: &Value, ids: &[u32]) -> Result<Vec<f64>, ChatError> {
    let first = &reply["choices"][0]["logprobs"]["content"][0];
    let mut by_id: HashMap<u64, f64> = HashMap::new();
    let listed = first["top_logprobs"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(std::iter::once(first));
    for entry in listed {
        if let (Some(id), Some(logprob)) = (entry["id"].as_u64(), entry["logprob"].as_f64()) {
            by_id.insert(id, logprob);
        }
    }
    if by_id.is_empty() {
        return Err(unreliable(
            "the server lists no token ids with its probabilities",
        ));
    }
    let raw: Vec<f64> = ids
        .iter()
        .map(|id| by_id.get(&u64::from(*id)).map_or(0.0, |l| l.exp()))
        .collect();
    let mass: f64 = raw.iter().sum();
    if mass < MIN_OPTION_MASS {
        return Err(unreliable(format!(
            "the options hold only {:.0}% of the probability",
            mass * 100.0
        )));
    }
    Ok(raw.iter().map(|p| p / mass).collect())
}

/// Why a read is refused: not a fault, the tier just has no trustworthy answer.
fn unreliable(why: impl Into<String>) -> ChatError {
    ChatError::Invalid(why.into())
}
