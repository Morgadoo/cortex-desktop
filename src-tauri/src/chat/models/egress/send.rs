//! The one way to send a request over HTTP.
//!
//! A [`Pass`] says when a request may leave: what it is for, by the settings in the person's folder,
//! with the key it carries, and under any other condition of its sender. It is asked right before
//! each request starts, after whatever was waited for (the keychain, another answer), and again
//! before a redirect is followed. The clients made from it ([`Pass::client`], [`Pass::rig`]) have no
//! other way to send. A connection that stays open ([`Pass::connect`]) asks before each write.
//!
//! A redirect leaves its origin only for a plain read: a GET or HEAD with no body, no query, no
//! user name in the address and no headers of the sender's.

use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use cortex_machines::egress::check_addresses;
use hyper_util::client::proxy::matcher::Matcher;
use reqwest::header::{HeaderMap, RANGE};
use reqwest::Method;
use rig_core::http_client::{self, Bytes, DynHttpClient, HttpClientExt, LazyBody};
use rig_core::wasm_compat::WasmCompatSend;
use rig_core::ProviderError;
use url::{Host, Url};

use super::{check, decide, on_this_computer, watching, Key, Purpose};
use crate::chat::error::ChatError;
use crate::support::http;

mod guarded;
pub(crate) use guarded::Guarded;

type Socket = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<Guarded>>;
type Ask = Arc<dyn Fn(&str) -> Result<(), ChatError> + Send + Sync>;
type MayLeave = Arc<dyn Fn() -> bool + Send + Sync>;

tokio::task_local! {
    /// Whether what the work under way carries may leave this computer ([`only_while`]).
    static CONTENT: MayLeave;
}

/// Said when what a request carries became confidential before it was sent.
pub(crate) const CONTENT_STAYS: &str =
    "Not sent: what this would send is confidential now, and stays on this computer.";

const UNCHECKED: &str = "Not sent: the address is local, or where it leads is not known.";

/// Does `work`, in which a request elsewhere starts only while `may_leave`: asked before each one, so
/// that what becomes confidential during a wait or between two tries is not sent.
pub(crate) async fn only_while<F: Future>(
    may_leave: impl Fn() -> bool + Send + Sync + 'static,
    work: F,
) -> F::Output {
    let around = CONTENT.try_with(Clone::clone).ok();
    let both = move || around.as_ref().is_none_or(|around| around()) && may_leave();
    CONTENT.scope(Arc::new(both), work).await
}

/// `work` for another thread, with what holds for the work under way here ([`only_while`]).
pub(crate) fn on_another_thread<T>(work: impl FnOnce() -> T) -> impl FnOnce() -> T {
    let around = CONTENT.try_with(Clone::clone).ok();
    move || match around {
        Some(around) => CONTENT.sync_scope(around, work),
        None => work(),
    }
}

/// When a request may start.
#[derive(Clone)]
pub(crate) struct Pass {
    asks: Vec<Ask>,
    /// Counts as another machine even at an address on this computer.
    elsewhere: bool,
    /// What holds for the work it was made in, besides the work that asks.
    made_in: Option<MayLeave>,
    /// The addresses that the names its clients ask may lead to; any, with none.
    reach: Option<http::Reach>,
}

impl Pass {
    fn of(ask: impl Fn(&str) -> Result<(), ChatError> + Send + Sync + 'static) -> Self {
        Pass {
            asks: vec![Arc::new(ask)],
            elsewhere: false,
            made_in: None,
            reach: None,
        }
    }

    /// For `purpose`, by the settings in `config_dir`.
    pub(crate) fn new(config_dir: &Path, purpose: Purpose) -> Self {
        let check = watching(config_dir, purpose);
        Self::of(move |url| Ok(check(url)?))
    }

    /// [`Self::new`] for code that has no folder at hand ([`check`]).
    pub(crate) fn app(purpose: Purpose) -> Self {
        Self::of(move |url| Ok(check(purpose, url)?))
    }

    /// [`Self::new`], or with no folder only to this computer.
    pub(crate) fn here_or(config_dir: Option<&Path>, purpose: Purpose) -> Self {
        match config_dir {
            Some(dir) => Self::new(dir, purpose),
            None => Self::of(move |url| Ok(decide(true, false, purpose, url)?)),
        }
    }

    /// By `ask` alone: the models of chats have a rule of their own (`connect.rs`).
    pub(in crate::chat::models) fn by(
        ask: impl Fn(&str) -> Result<(), ChatError> + Send + Sync + 'static,
    ) -> Self {
        Self::of(ask)
    }

    /// Also under `ask`, which is asked with the others.
    pub(crate) fn when(
        mut self,
        ask: impl Fn(&str) -> Result<(), ChatError> + Send + Sync + 'static,
    ) -> Self {
        self.asks.push(Arc::new(ask));
        self
    }

    /// Only to addresses that are neither this computer's nor of its network, also after a redirect,
    /// for the clients of [`Self::named`]. Not through a proxy of the system, which looks names up
    /// itself: where they lead would not be known.
    pub(crate) fn outside(self) -> Self {
        let own = crate::chat::machines::proxy::own_addresses();
        let proxies = Matcher::from_system();
        let pass = self.reaching(Arc::new(move |found| check_addresses(found, &own).is_ok()));
        pass.when(move |url| {
            let direct = url.parse().is_ok_and(|to| proxies.intercept(&to).is_none());
            direct
                .then_some(())
                .ok_or_else(|| ChatError::Invalid(UNCHECKED.into()))
        })
    }

    /// Only to the addresses that `reach` lets through.
    pub(crate) fn reaching(mut self, reach: http::Reach) -> Self {
        self.reach = Some(reach.clone());
        self.when(move |url| match Url::parse(url).as_ref().map(Url::host) {
            Ok(Some(Host::Domain(name))) if name != "localhost" => Ok(()),
            Ok(Some(Host::Ipv4(ip))) if reach(&[ip.into()]) => Ok(()),
            Ok(Some(Host::Ipv6(ip))) if reach(&[ip.into()]) => Ok(()),
            _ => Err(ChatError::Invalid(UNCHECKED.into())),
        })
    }

    /// What it sends counts as leaving this computer wherever the address is.
    pub(crate) fn elsewhere(mut self) -> Self {
        self.elsewhere = true;
        self
    }

    /// Also under what holds for the work under way now ([`only_while`]), for requests that start in
    /// a task of their own.
    #[cfg_attr(
        not(target_os = "linux"),
        allow(dead_code, reason = "only Linux has the package store")
    )]
    pub(crate) fn for_this_work(mut self) -> Self {
        self.made_in = CONTENT.try_with(Clone::clone).ok();
        self
    }

    /// Carrying `key`: only to the server it is for, encrypted or on this computer.
    pub(crate) fn carrying(self, key: &Key) -> Self {
        let key = key.clone();
        self.when(move |url| key.open(url).map(|_| ()))
    }

    /// Whether a request to `url` may start now.
    pub(crate) fn check(&self, url: &str) -> Result<(), ChatError> {
        self.asks.iter().try_for_each(|ask| ask(url))?;
        let stays = CONTENT.try_with(|may_leave| !may_leave()).unwrap_or(false)
            || self.made_in.as_ref().is_some_and(|may_leave| !may_leave());
        if stays && (self.elsewhere || !on_this_computer(url)) {
            return Err(ChatError::Invalid(CONTENT_STAYS.into()));
        }
        Ok(())
    }

    /// Does `sending`, a request to `url`, when it may start; its redirects are asked too.
    pub(crate) async fn through<F: Future>(
        &self,
        url: &str,
        roams: bool,
        sending: F,
    ) -> Result<F::Output, ChatError> {
        self.check(url)?;
        let pass = self.clone();
        let gate = Arc::new(move |url: &str| pass.check(url).map_err(Into::into));
        Ok(http::asking(http::Redirects { gate, roams }, sending).await)
    }

    /// A client for the service at `url`, giving up on a request after `wait`; with none, only on
    /// connecting.
    pub(crate) fn client(
        &self,
        url: &str,
        wait: impl Into<Option<Duration>>,
    ) -> Result<Client, ChatError> {
        self.named(http::USER_AGENT, url, wait.into())
    }

    /// [`Self::client`], for reading web pages.
    pub(crate) fn browser(&self, url: &str, wait: Duration) -> Result<Client, ChatError> {
        self.named(http::BROWSER_USER_AGENT, url, Some(wait))
    }

    pub(crate) fn named(
        &self,
        agent: &str,
        url: &str,
        wait: Option<Duration>,
    ) -> Result<Client, ChatError> {
        let http = http::client(url, agent, wait, self.reach.clone());
        Ok(Client {
            http: http.map_err(ChatError::Internal)?,
            pass: self.clone(),
            direct: false,
        })
    }

    /// A connection to `host` for the service at `url`, when it may be opened now; it asks again
    /// before each write.
    pub(crate) async fn connect(
        &self,
        url: &str,
        host: &str,
        port: u16,
    ) -> Result<Guarded, std::io::Error> {
        let denied = |why| std::io::Error::new(std::io::ErrorKind::PermissionDenied, why);
        self.check(url).map_err(denied)?;
        Ok(self.over(url, http::connect(host, port).await?))
    }

    /// `stream`, open to the service at `url`, asking before each write.
    pub(crate) fn over<S>(&self, url: &str, stream: S) -> Guarded<S> {
        Guarded {
            stream,
            pass: self.clone(),
            url: url.into(),
            refused: None,
        }
    }

    /// Opens a WebSocket, when it may be opened now. Each of its frames asks again.
    pub(crate) async fn socket(
        &self,
        request: tokio_tungstenite::tungstenite::handshake::client::Request,
    ) -> Result<Socket, ChatError> {
        fn failed(e: &(dyn std::error::Error + 'static)) -> ChatError {
            refused(e).unwrap_or_else(|| ChatError::Invalid(format!("could not connect ({e})")))
        }
        let url = request.uri().to_string();
        let secure = request.uri().scheme_str() == Some("wss");
        let port = request.uri().port_u16();
        let port = port.unwrap_or(if secure { 443 } else { 80 });
        let host = request.uri().host().unwrap_or_default();
        let stream = self.connect(&url, host, port).await;
        let stream = stream.map_err(|e| failed(&e))?;
        let opened = tokio_tungstenite::client_async_tls(request, stream).await;
        opened.map(|(socket, _)| socket).map_err(|e| failed(&e))
    }

    /// The client of rig's requests to the service at `address`.
    pub(crate) fn rig(&self, address: &str) -> Result<DynHttpClient, ChatError> {
        let client = http::model_client(address).map_err(ChatError::Internal)?;
        Ok(DynHttpClient::new(RigClient {
            http: client.into(),
            pass: self.clone(),
        }))
    }
}

/// For the servers of this computer: whatever the settings say, only there.
pub(crate) fn only_here() -> Pass {
    Pass::here_or(None, Purpose::Model)
}

/// Sends requests that ask their pass.
#[derive(Clone)]
pub(crate) struct Client {
    http: reqwest::Client,
    pass: Pass,
    direct: bool,
}

impl Client {
    /// Follows no redirect: the exact address asked answers.
    pub(crate) fn direct(mut self) -> Self {
        self.direct = true;
        self
    }

    /// The same connections, asking `pass`.
    #[cfg_attr(
        not(target_os = "linux"),
        allow(dead_code, reason = "only Linux has the package store")
    )]
    pub(crate) fn under(&self, pass: Pass) -> Self {
        Client {
            pass,
            ..self.clone()
        }
    }

    pub(crate) fn request(&self, method: Method, url: impl AsRef<str>) -> Request {
        Request {
            request: self.http.request(method, url.as_ref()),
            client: self.clone(),
            roams: true,
        }
    }

    pub(crate) fn get(&self, url: impl AsRef<str>) -> Request {
        self.request(Method::GET, url)
    }

    pub(crate) fn post(&self, url: impl AsRef<str>) -> Request {
        self.request(Method::POST, url)
    }
}

/// A request that has not been sent.
pub(crate) struct Request {
    request: reqwest::RequestBuilder,
    client: Client,
    /// May go on to another server when it is a plain read.
    roams: bool,
}

impl Request {
    fn with(
        mut self,
        change: impl FnOnce(reqwest::RequestBuilder) -> reqwest::RequestBuilder,
    ) -> Self {
        self.request = change(self.request);
        self
    }

    pub(crate) fn header(self, name: &'static str, value: impl AsRef<str>) -> Self {
        self.with(|r| r.header(name, value.as_ref()))
    }

    pub(crate) fn headers(self, headers: HeaderMap) -> Self {
        self.with(|r| r.headers(headers))
    }

    /// With `key` after `prefix` in the header `name`: it then goes only where the key may.
    pub(crate) fn key(mut self, name: &'static str, prefix: &str, key: &Key) -> Self {
        self.client.pass = self.client.pass.carrying(key);
        self.header(name, format!("{prefix}{}", key.text()))
    }

    pub(crate) fn bearer(self, key: &Key) -> Self {
        self.key("authorization", "Bearer ", key)
    }

    /// Follows no redirect to another server: its path says something of the person's.
    pub(crate) fn keeps_to_its_server(mut self) -> Self {
        self.roams = false;
        self
    }

    /// The part of the file from byte `have` on. It says nothing of the person's.
    pub(crate) fn resumed_at(self, have: u64) -> Self {
        self.with(|r| r.header(RANGE, format!("bytes={have}-")))
    }

    pub(crate) fn query(self, query: &(impl serde::Serialize + ?Sized)) -> Self {
        self.with(|r| r.query(query))
    }

    pub(crate) fn json(self, body: &(impl serde::Serialize + ?Sized)) -> Self {
        self.with(|r| r.json(body))
    }

    pub(crate) fn form(self, body: &(impl serde::Serialize + ?Sized)) -> Self {
        self.with(|r| r.form(body))
    }

    pub(crate) fn body(self, body: Vec<u8>) -> Self {
        self.with(|r| r.body(body))
    }

    pub(crate) fn multipart(self, form: reqwest::multipart::Form) -> Self {
        self.with(|r| r.multipart(form))
    }

    /// Sends it, when its pass allows it now.
    pub(crate) async fn send(self) -> Result<reqwest::Response, Failed> {
        let request = self.request.build().map_err(Failed::Http)?;
        let url = request.url().clone();
        let reads = matches!(*request.method(), Method::GET | Method::HEAD);
        // A user name in the address is a header by now.
        let bare = url.query().is_none() && request.headers().keys().all(|name| name == RANGE);
        let roams = self.roams && reads && bare && request.body().is_none();
        let Client { http, pass, direct } = self.client;
        if direct {
            pass.check(url.as_str()).map_err(Failed::Refused)?;
            return http.execute(request).await.map_err(Failed::of);
        }
        let sent = pass.through(url.as_str(), roams, http.execute(request));
        sent.await.map_err(Failed::Refused)?.map_err(Failed::of)
    }
}

/// Why a request got no answer.
#[derive(Debug)]
pub(crate) enum Failed {
    /// Its pass did not let it start, or follow a redirect.
    Refused(ChatError),
    Http(reqwest::Error),
}

impl Failed {
    fn of(error: reqwest::Error) -> Self {
        match refused(&error) {
            Some(why) => Failed::Refused(why),
            None => Failed::Http(error),
        }
    }

    /// The refusal as it is, or what `say` makes of another failure.
    pub(crate) fn said(self, say: impl FnOnce(reqwest::Error) -> String) -> ChatError {
        match self {
            Failed::Refused(why) => why,
            Failed::Http(e) => ChatError::Invalid(say(e)),
        }
    }

    pub(crate) fn is_connect(&self) -> bool {
        matches!(self, Failed::Http(e) if e.is_connect())
    }

    /// Whether the service was not reached or did not answer in time.
    pub(crate) fn is_unreached(&self) -> bool {
        matches!(self, Failed::Http(e) if e.is_timeout() || e.is_connect() || e.is_request())
    }

    /// Without the address, which may hold a key or the person's words.
    pub(crate) fn without_url(self) -> Self {
        match self {
            Failed::Http(e) => Failed::Http(e.without_url()),
            refused => refused,
        }
    }
}

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failed::Refused(why) => why.fmt(f),
            Failed::Http(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Failed {}

impl From<Failed> for ChatError {
    fn from(failed: Failed) -> Self {
        match failed {
            Failed::Refused(why) => why,
            Failed::Http(e) => ChatError::internal(e),
        }
    }
}

impl From<Failed> for String {
    fn from(failed: Failed) -> Self {
        ChatError::from(failed).into()
    }
}

/// The refusal among the causes of `error`.
pub(crate) fn refused(error: &(dyn std::error::Error + 'static)) -> Option<ChatError> {
    let mut cause = Some(error);
    while let Some(error) = cause {
        // An I/O error does not name what it holds among its causes.
        let held = error
            .downcast_ref::<std::io::Error>()
            .and_then(|e| e.get_ref());
        let held = held.and_then(|held| held.downcast_ref::<ChatError>());
        if let Some(why) = held.or_else(|| error.downcast_ref()) {
            return Some(match why {
                ChatError::Invalid(why) => ChatError::Invalid(why.clone()),
                why => ChatError::Internal(why.to_string()),
            });
        }
        cause = error.source();
    }
    None
}

/// rig's requests, each with its pass.
#[derive(Clone)]
struct RigClient {
    http: rig_reqwest::ReqwestClient,
    pass: Pass,
}

/// `sending`, when its pass allows it. The refusal is of the kind that rig does not try again.
#[allow(clippy::result_large_err)] // The error is rig's own.
async fn through<T>(
    pass: Pass,
    url: String,
    sending: impl Future<Output = http_client::Result<T>>,
) -> http_client::Result<T> {
    let sent = pass.through(&url, false, sending).await;
    sent.map_err(http_client::Error::unbuilt)?
        .map_err(|e| match refused(&e) {
            Some(why) => http_client::Error::unbuilt(why),
            None => e,
        })
}

impl HttpClientExt for RigClient {
    fn send<T, U>(
        &self,
        req: http_client::Request<T>,
    ) -> impl Future<Output = http_client::Result<http_client::Response<LazyBody<U>>>>
           + WasmCompatSend
           + 'static
    where
        T: Into<Bytes> + WasmCompatSend,
        U: From<Bytes> + WasmCompatSend + 'static,
    {
        let url = req.uri().to_string();
        through(self.pass.clone(), url, self.http.send(req))
    }

    fn send_multipart<U>(
        &self,
        req: http_client::Request<http_client::MultipartForm>,
    ) -> impl Future<Output = http_client::Result<http_client::Response<LazyBody<U>>>>
           + WasmCompatSend
           + 'static
    where
        U: From<Bytes> + WasmCompatSend + 'static,
    {
        let url = req.uri().to_string();
        through(self.pass.clone(), url, self.http.send_multipart(req))
    }

    fn send_streaming<T>(
        &self,
        req: http_client::Request<T>,
    ) -> impl Future<Output = http_client::Result<http_client::StreamingResponse>> + WasmCompatSend
    where
        T: Into<Bytes> + WasmCompatSend,
    {
        let url = req.uri().to_string();
        through(self.pass.clone(), url, self.http.send_streaming(req))
    }
}

/// Why the pass refused the request of rig's that failed with `error`, when it did.
pub(crate) fn refusal(error: &ProviderError) -> Option<String> {
    let ProviderError::Http(error) = error else {
        return None;
    };
    match &**error {
        http_client::Error::Unbuilt(why) => why.downcast_ref::<ChatError>().map(|e| e.to_string()),
        _ => None,
    }
}

/// What a failed request of rig's says: the refusal alone, when it was the pass's.
pub(crate) fn rig_reason(error: &ProviderError) -> String {
    refusal(error).unwrap_or_else(|| error.to_string())
}

#[cfg(test)]
pub(crate) mod tests;
