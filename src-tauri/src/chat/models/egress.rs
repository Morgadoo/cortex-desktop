//! The egress gate: the one place that decides whether a connection may leave this computer.
//!
//! Privado promises that nothing leaves the computer. Every file that opens connections asks
//! this gate first, for the destination it is about to reach and what the connection is for
//! ([`Purpose`]); `scripts/check-network.py` fails when a listed client file never does. With
//! Privado off everything the person set up goes through. With Privado on, only this computer
//! (loopback) is reachable, with two exceptions the person can see:
//!
//! - web search through the chosen engine, when the advanced setting "In Private, allow internet
//!   search" is on (off by default; the composer's Private mark says so while it is on);
//! - downloading a built-in model, which sends nothing of the person's and is how Privado gets a
//!   model to run.
//!
//! A refusal is never silent: its text starts with a code the window turns into one calm
//! sentence with a link to the setting ([`Blocked`]), and the English sentence after it is what
//! a model reads when a tool was refused.

use std::path::Path;

use rig_core::http_client::middleware::{Exchange, HttpMiddleware};
use rig_core::http_client::{self, DynHttpClient, HeaderMap};
use rig_core::wasm_compat::WasmBoxedFuture;
use rig_core::ProviderError;

use crate::chat::error::ChatError;

pub(crate) mod receipt;

/// What a connection is for. Closed: a new kind of connection is a new variant, with its sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// A web search engine (`web_search`).
    WebSearch,
    /// Reading a web page: a source in the reader, a page saved to a library, a feed.
    WebPage,
    /// A site's icon next to a source.
    SiteIcon,
    /// The preview card of a link.
    LinkPreview,
    /// Dictation or reading aloud.
    Speech,
    /// Making images or videos.
    Media,
    /// Embeddings or reranking for library search.
    Embeddings,
    /// A model server set up by address (Ollama, an OpenAI-compatible server, the Decisor's
    /// local tier): listing its models or asking it. Chat turns have their own Privado rule
    /// (`connect.rs`).
    Model,
    /// A connector: an MCP or OpenAPI server, email, a calendar link, a document extraction server.
    Connector,
    /// Telegram, Slack or Discord.
    Messaging,
    /// Posting a task's result to a webhook.
    Webhook,
    /// Installing a skill from an address.
    SkillDownload,
    /// Downloading a program a tool runs (the animation renderer).
    ProgramDownload,
    /// Downloading a container image, or building one from what it downloads (Podman does it).
    ContainerImage,
    /// Downloading a built-in model or its runtime: allowed in Privado (it sends nothing of the
    /// person's, and Privado needs a model here).
    ModelDownload,
    /// The update check the app makes by itself at start (a check the person asks for is not gated).
    AutomaticUpdate,
}

impl Purpose {
    /// The name in a refusal's code (`[privado-blocked:web-search]`), which the window maps to its
    /// sentence (`core/privado.ts`).
    pub fn code(self) -> &'static str {
        match self {
            Purpose::WebSearch => "web-search",
            Purpose::WebPage => "web-page",
            Purpose::SiteIcon => "site-icon",
            Purpose::LinkPreview => "link-preview",
            Purpose::Speech => "speech",
            Purpose::Media => "media",
            Purpose::Embeddings => "embeddings",
            Purpose::Model => "model",
            Purpose::Connector => "connector",
            Purpose::Messaging => "messaging",
            Purpose::Webhook => "webhook",
            Purpose::SkillDownload => "skill-download",
            Purpose::ProgramDownload => "program-download",
            Purpose::ContainerImage => "container-image",
            Purpose::ModelDownload => "model-download",
            Purpose::AutomaticUpdate => "update",
        }
    }

    /// What would have left, for the model and the log.
    fn what(self) -> &'static str {
        match self {
            Purpose::WebSearch => {
                "a web search would send your words to a search engine outside this computer"
            }
            Purpose::WebPage => "reading this page would contact a site outside this computer",
            Purpose::SiteIcon => "a site icon would be fetched from the site",
            Purpose::LinkPreview => "a link preview would be fetched from the site",
            Purpose::Speech => "speech would go to a service outside this computer",
            Purpose::Media => "the image or video would be made by a service outside this computer",
            Purpose::Embeddings => {
                "library search would send passages to a service outside this computer"
            }
            Purpose::Model => "this model server is outside this computer",
            Purpose::Connector => "this connector is a server outside this computer",
            Purpose::Messaging => "the chat platform is outside this computer",
            Purpose::Webhook => "the webhook is outside this computer",
            Purpose::SkillDownload => {
                "installing the skill would download it from outside this computer"
            }
            Purpose::ProgramDownload => {
                "the program this tool needs would be downloaded from outside this computer"
            }
            Purpose::ContainerImage => {
                "the container image would be downloaded from outside this computer"
            }
            Purpose::ModelDownload => "the download is outside this computer",
            Purpose::AutomaticUpdate => "the update check would ask GitHub",
        }
    }
}

/// A connection Privado refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Blocked(pub Purpose);

impl Blocked {
    /// Just the code, for commands that return only machine-readable errors.
    pub(super) fn code(self) -> String {
        format!("[privado-blocked:{}]", self.0.code())
    }

    /// The refusal as one line: a code for the window, then a sentence for a model.
    pub fn message(self) -> String {
        format!(
            "{} Blocked by Privado: {}. Nothing was sent. Web search can be \
             allowed in Settings → Model → \"In Private, allow internet search\"; anything \
             else needs Privado off.",
            self.code(),
            self.0.what()
        )
    }
}

impl std::fmt::Display for Blocked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for Blocked {}

impl From<Blocked> for ChatError {
    fn from(b: Blocked) -> Self {
        ChatError::Invalid(b.message())
    }
}

impl From<Blocked> for String {
    fn from(b: Blocked) -> Self {
        b.message()
    }
}

/// The decision, from Privado's state, the web search setting, the purpose and the address.
pub fn decide(private: bool, web_search: bool, purpose: Purpose, url: &str) -> Result<(), Blocked> {
    if !private
        || purpose == Purpose::ModelDownload
        || (purpose == Purpose::WebSearch && web_search)
        || on_this_computer(url)
    {
        return Ok(());
    }
    Err(Blocked(purpose))
}

/// Whether `url` (an address, or a bare `host[:port]`) is this computer: loopback or
/// `localhost`. A LAN address is another machine.
pub fn on_this_computer(url: &str) -> bool {
    let url = url.trim();
    if url.contains("://") {
        return crate::chat::models::decisor::local::on_this_computer(url);
    }
    crate::chat::models::decisor::local::on_this_computer(&format!("http://{url}"))
}

/// Said when a saved key would go to another machine without encryption.
pub(crate) const NO_ENCRYPTION: &str = "Enter an HTTPS address, or use HTTP on this computer.";

/// Refuses to send a saved key to `url` unless the connection is encrypted or stays on this
/// computer.
pub(crate) fn check_key(url: &str) -> Result<(), ChatError> {
    let encrypted =
        url::Url::parse(url.trim()).is_ok_and(|u| matches!(u.scheme(), "https" | "wss"));
    if encrypted || on_this_computer(url) {
        return Ok(());
    }
    Err(ChatError::Invalid(NO_ENCRYPTION.into()))
}

/// Asks the gate for a connection to `url` for `purpose`, with the settings in `config_dir`. Ones
/// that cannot be read count as Privado on (`providers::load`).
pub fn check_in(config_dir: &Path, purpose: Purpose, url: &str) -> Result<(), Blocked> {
    let profiles = crate::chat::providers::load(config_dir).profiles;
    let result = decide(profiles.private, profiles.private_web_search, purpose, url);
    if result.is_err() {
        log::info!(
            "Privado kept a {} connection on this computer",
            purpose.code()
        );
    }
    result
}

/// Whether Privado is on, for code that hands the connection to another program.
pub(crate) fn private_in(config_dir: &Path) -> bool {
    crate::chat::providers::load(config_dir).profiles.private
}

/// [`check_in`] for code that has no config folder at hand: the app's own, found as Tauri finds
/// it. Without one (no home folder) nothing is set up, so Privado is off. Tests never read the
/// real one: they ask with a folder of their own ([`private_folder`], [`in_folder`]).
pub fn check(purpose: Purpose, url: &str) -> Result<(), Blocked> {
    match folder() {
        Some(dir) => check_in(&dir, purpose, url),
        None => Ok(()),
    }
}

/// [`check`] before Podman is asked for a container image that is not here, by the rule of
/// [`private_in`].
pub(in crate::chat) fn check_image() -> Result<(), Blocked> {
    match folder() {
        Some(dir) if private_in(&dir) => Err(Blocked(Purpose::ContainerImage)),
        _ => Ok(()),
    }
}

fn folder() -> Option<std::path::PathBuf> {
    #[cfg(test)]
    return FOLDER.with_borrow(Clone::clone);
    #[cfg(not(test))]
    crate::reporting::early_config_dir()
}

/// Follows a request's redirects, asking the gate for each address they lead to. Only for reading
/// something public: a request that carries a key or the person's words keeps to its own origin
/// (`support::http::client`).
pub(crate) fn redirects(purpose: Purpose) -> reqwest::redirect::Policy {
    redirects_by(move |url| check(purpose, url))
}

/// [`redirects`] by the settings in `config_dir`.
pub(crate) fn redirects_in(config_dir: &Path, purpose: Purpose) -> reqwest::redirect::Policy {
    let dir = config_dir.to_path_buf();
    redirects_by(move |url| check_in(&dir, purpose, url))
}

fn redirects_by(
    gate: impl Fn(&str) -> Result<(), Blocked> + Send + Sync + 'static,
) -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(move |attempt| match gate(attempt.url().as_str()) {
        Err(blocked) => attempt.error(blocked),
        Ok(()) if attempt.previous().len() > crate::support::http::MAX_REDIRECTS => {
            attempt.error("too many redirects")
        }
        Ok(()) => attempt.follow(),
    })
}

/// Asks before every request of a client, whoever sends it and however long ago it was made.
struct Each<F>(F);

impl<F> HttpMiddleware for Each<F>
where
    F: Fn(&str) -> Result<(), ChatError> + Send + Sync,
{
    fn before_request_headers<'a>(
        &'a self,
        exchange: Exchange<'a>,
        _: &'a mut HeaderMap,
    ) -> WasmBoxedFuture<'a, http_client::Result<()>> {
        // The kind of failure that rig does not call transient.
        let asked = (self.0)(&exchange.uri.to_string())
            .map_err(|why| http_client::Error::Unbuilt(Box::new(why)));
        Box::pin(async move { asked })
    }
}

/// The client of rig's requests to the service at `address`; `gate` is asked before each one.
pub(crate) fn rig_client(
    address: &str,
    gate: impl Fn(&str) -> Result<(), ChatError> + Send + Sync + 'static,
) -> Result<DynHttpClient, ChatError> {
    let client = crate::support::http::model_client(address).map_err(ChatError::Internal)?;
    let client = DynHttpClient::new(rig_reqwest::ReqwestClient::from(client));
    Ok(client.with_middleware(Each(gate)))
}

/// Why [`rig_client`]'s gate refused the request that failed with `error`, when it did.
pub(crate) fn refusal(error: &ProviderError) -> Option<String> {
    let ProviderError::Http(error) = error else {
        return None;
    };
    match &**error {
        http_client::Error::Unbuilt(why) => why.downcast_ref::<ChatError>().map(|e| e.to_string()),
        _ => None,
    }
}

/// What a failed request of rig's says: the refusal alone, when it was the gate's.
pub(crate) fn rig_reason(error: &ProviderError) -> String {
    refusal(error).unwrap_or_else(|| error.to_string())
}

/// What a failed request says: the refusal, when it was the gate that refused a redirect.
pub(crate) fn reason(error: &reqwest::Error) -> String {
    let mut cause = std::error::Error::source(error);
    while let Some(inner) = cause {
        if let Some(blocked) = inner.downcast_ref::<Blocked>() {
            return blocked.message();
        }
        cause = inner.source();
    }
    error.to_string()
}

#[cfg(test)]
thread_local! {
    static FOLDER: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Makes `dir` the folder [`check`] reads in this test (one thread, as `#[tokio::test]` runs)
/// until the answer is dropped.
#[cfg(test)]
#[must_use]
pub(crate) fn in_folder(dir: &Path) -> impl Drop {
    struct Until;
    impl Drop for Until {
        fn drop(&mut self) {
            FOLDER.set(None);
        }
    }
    FOLDER.set(Some(dir.to_path_buf()));
    Until
}

/// Turns Privado on or off in `dir`, for tests.
#[cfg(test)]
pub(crate) fn set_private(dir: &Path, private: bool) {
    let mut file = crate::chat::providers::load(dir);
    file.profiles.private = private;
    crate::chat::providers::save(dir, &file).unwrap();
}

/// A config folder with Privado on, and "allow internet search" as given, for tests.
#[cfg(test)]
pub fn private_folder(web_search: bool) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut file = crate::chat::providers::load(dir.path());
    file.profiles.private = true;
    file.profiles.private_web_search = web_search;
    crate::chat::providers::save(dir.path(), &file).unwrap();
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    const REMOTE: &str = "https://example.org/x";
    const LOOPBACK: &str = "http://127.0.0.1:8888/search";

    #[test]
    fn privado_blocks_every_kind_of_remote_destination() {
        for purpose in [
            Purpose::WebSearch,
            Purpose::WebPage,
            Purpose::SiteIcon,
            Purpose::LinkPreview,
            Purpose::Speech,
            Purpose::Media,
            Purpose::Embeddings,
            Purpose::Model,
            Purpose::Connector,
            Purpose::Messaging,
            Purpose::Webhook,
            Purpose::SkillDownload,
            Purpose::ProgramDownload,
            Purpose::ContainerImage,
            Purpose::AutomaticUpdate,
        ] {
            assert_eq!(decide(true, false, purpose, REMOTE), Err(Blocked(purpose)));
            // This computer stays reachable, and Privado off lets everything through.
            assert_eq!(decide(true, false, purpose, LOOPBACK), Ok(()));
            assert_eq!(decide(true, false, purpose, "localhost:9000"), Ok(()));
            assert_eq!(decide(false, false, purpose, REMOTE), Ok(()));
        }
        // A LAN address is another machine.
        assert!(decide(true, false, Purpose::Connector, "http://192.168.1.10:8123").is_err());
    }

    #[test]
    fn the_setting_allows_only_web_search() {
        assert_eq!(decide(true, true, Purpose::WebSearch, REMOTE), Ok(()));
        for purpose in [
            Purpose::WebPage,
            Purpose::SiteIcon,
            Purpose::LinkPreview,
            Purpose::Speech,
            Purpose::Connector,
        ] {
            assert!(decide(true, true, purpose, REMOTE).is_err(), "{purpose:?}");
        }
    }

    #[test]
    fn model_downloads_pass_because_privado_needs_them() {
        assert_eq!(decide(true, false, Purpose::ModelDownload, REMOTE), Ok(()));
    }

    #[test]
    fn a_refusal_carries_its_code_and_a_sentence() {
        let m = Blocked(Purpose::WebSearch).message();
        assert!(
            m.starts_with("[privado-blocked:web-search] Blocked by Privado: "),
            "{m}"
        );
        let e: ChatError = Blocked(Purpose::Speech).into();
        assert!(e.to_string().starts_with("[privado-blocked:speech]"));
    }

    #[test]
    fn the_gate_reads_privado_and_the_setting_from_the_config_folder() {
        let off = tempfile::tempdir().unwrap();
        assert!(check_in(off.path(), Purpose::WebSearch, REMOTE).is_ok());
        let dir = private_folder(false);
        assert!(check_in(dir.path(), Purpose::WebSearch, REMOTE).is_err());
        let dir = private_folder(true);
        assert!(check_in(dir.path(), Purpose::WebSearch, REMOTE).is_ok());
        assert!(check_in(dir.path(), Purpose::WebPage, REMOTE).is_err());
    }

    #[test]
    fn a_settings_file_that_cannot_be_read_counts_as_privado_on() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!private_in(dir.path()));
        assert!(private_in(private_folder(false).path()));
        std::fs::create_dir_all(dir.path().join("chat")).unwrap();
        assert!(check_in(dir.path(), Purpose::Connector, REMOTE).is_ok());
        std::fs::write(dir.path().join("chat/providers.json"), "{ damaged").unwrap();
        assert!(private_in(dir.path()));
        // The gate, the rule of a chat and what the window shows all say the same.
        assert!(check_in(dir.path(), Purpose::Connector, REMOTE).is_err());
        assert!(check_in(dir.path(), Purpose::WebSearch, REMOTE).is_err());
        assert!(check_in(dir.path(), Purpose::Connector, "http://127.0.0.1:1").is_ok());
        assert!(!crate::chat::connect::may_take_over(
            dir.path(),
            "openai/gpt-5-nano"
        ));
    }
}
