//! The HTTP clients of an MCP server: each asks the egress gate before every request, so that
//! turning Privado on also ends what an open session, its reconnections and its token refresh
//! would send.

use super::{HeaderName, HeaderValue, McpConnector, McpTransport, ToolError};
use crate::chat::egress::{self, Pass, Purpose};
use crate::tools::connectors;
use crate::tools::registry::Switch;
use reqwest::header::USER_AGENT;
use rmcp::model::ClientJsonRpcMessage;
use rmcp::transport::auth::{
    OAuthHttpClient, OAuthHttpClientError, OAuthHttpClientFuture, OAuthHttpRedirectPolicy,
    OAuthHttpRequest,
};
use rmcp::transport::common::client_side_sse::BoxedSseResponse;
use rmcp::transport::streamable_http_client::{
    StreamableHttpClient, StreamableHttpError, StreamableHttpPostResponse,
    StreamableHttpResponseLimits,
};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

/// Some authorization servers (Brandfetch behind Vercel) answer 403 to requests without one,
/// which discovery reports as no metadata.
const OAUTH_USER_AGENT: &str = concat!("Cortex-Desktop/", env!("CARGO_PKG_VERSION"));
const OAUTH_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_OAUTH_BODY: usize = 1024 * 1024;

type Headers = HashMap<HeaderName, HeaderValue>;
type Failed = StreamableHttpError<reqwest::Error>;

/// Whether a server at `url` may be reached now; the refusal's text otherwise.
pub(super) fn allowed(url: &str) -> Result<(), String> {
    let may = Pass::app(Purpose::Connector).check(url);
    may.map_err(|why| why.to_string())
}

impl McpConnector {
    /// Whether the server may be asked now, for the task that asks: the session sends from a task of
    /// its own, which does not know whether what it sends became confidential.
    pub(super) fn may_ask(&self) -> Result<(), ToolError> {
        self.switch.check()?;
        let McpTransport::Http { url, .. } = &self.config.transport else {
            return Ok(());
        };
        let may = connectors::pass(&self.switch).check(url);
        may.map_err(|why| ToolError::AccessDenied(why.to_string()))
    }
}

/// The client of a session. A redirect is followed on the same origin only: the session's id and
/// the server's own headers go with every request.
#[derive(Clone)]
pub(super) struct GatedClient(reqwest::Client, Pass);

impl GatedClient {
    /// For the server at `url`. `keyed`: a key goes with its requests, which then need HTTPS or a
    /// server on this computer. Nothing is sent for a connector whose `switch` is off.
    pub(super) fn new(url: &str, keyed: bool, switch: &Switch) -> Result<Self, ToolError> {
        // As rmcp's own: a kept connection stalls its next request on Linux.
        let builder = reqwest::Client::builder().pool_max_idle_per_host(0);
        let client = crate::support::http::build(url, builder);
        let pass = pass(keyed, Some(switch.clone()));
        // Said before anything starts.
        pass.check(url)
            .map_err(|why| ToolError::AccessDenied(why.to_string()))?;
        client
            .map(|client| Self(client, pass))
            .map_err(ToolError::ExecutionFailed)
    }

    async fn ask<T>(
        &self,
        uri: &str,
        sending: impl std::future::Future<Output = Result<T, Failed>>,
    ) -> Result<T, Failed> {
        let sent = self.1.through(uri, false, sending).await;
        sent.map_err(|why| {
            StreamableHttpError::Io(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                why.to_string(),
            ))
        })?
    }
}

/// The pass of a connector's requests.
fn pass(keyed: bool, switch: Option<Switch>) -> Pass {
    let pass = connectors::pass(&switch.unwrap_or_default());
    match keyed {
        true => pass.when(egress::check_key),
        false => pass,
    }
}

impl StreamableHttpClient for GatedClient {
    type Error = reqwest::Error;

    async fn post_message(
        &self,
        uri: Arc<str>,
        message: ClientJsonRpcMessage,
        session_id: Option<Arc<str>>,
        auth_header: Option<String>,
        custom_headers: Headers,
    ) -> Result<StreamableHttpPostResponse, Failed> {
        let to = uri.clone();
        let sending = self
            .0
            .post_message(uri, message, session_id, auth_header, custom_headers);
        self.ask(&to, sending).await
    }

    async fn post_message_with_response_limits(
        &self,
        uri: Arc<str>,
        message: ClientJsonRpcMessage,
        session_id: Option<Arc<str>>,
        auth_header: Option<String>,
        custom_headers: Headers,
        limits: StreamableHttpResponseLimits,
    ) -> Result<StreamableHttpPostResponse, Failed> {
        let to = uri.clone();
        let sending = self.0.post_message_with_response_limits(
            uri,
            message,
            session_id,
            auth_header,
            custom_headers,
            limits,
        );
        self.ask(&to, sending).await
    }

    async fn delete_session(
        &self,
        uri: Arc<str>,
        session_id: Arc<str>,
        auth_header: Option<String>,
        custom_headers: Headers,
    ) -> Result<(), Failed> {
        let to = uri.clone();
        let sending = self
            .0
            .delete_session(uri, session_id, auth_header, custom_headers);
        self.ask(&to, sending).await
    }

    async fn get_stream(
        &self,
        uri: Arc<str>,
        session_id: Option<Arc<str>>,
        last_event_id: Option<String>,
        auth_header: Option<String>,
        custom_headers: Headers,
    ) -> Result<BoxedSseResponse, Failed> {
        let to = uri.clone();
        let sending =
            self.0
                .get_stream(uri, session_id, last_event_id, auth_header, custom_headers);
        self.ask(&to, sending).await
    }

    async fn get_stream_with_max_sse_event_size(
        &self,
        uri: Arc<str>,
        session_id: Option<Arc<str>>,
        last_event_id: Option<String>,
        auth_header: Option<String>,
        custom_headers: Headers,
        max_sse_event_size: usize,
    ) -> Result<BoxedSseResponse, Failed> {
        let to = uri.clone();
        let sending = self.0.get_stream_with_max_sse_event_size(
            uri,
            session_id,
            last_event_id,
            auth_header,
            custom_headers,
            max_sse_event_size,
        );
        self.ask(&to, sending).await
    }
}

/// The client of signing in and of refreshing a token: discovery, registration and the token
/// server, each of which may be another machine than the server itself. A session's asks its
/// connector's switch too; the person may sign in to one that is off.
pub(super) struct GatedOAuthClient(pub(super) Option<Switch>);

impl OAuthHttpClient for GatedOAuthClient {
    fn execute(&self, request: OAuthHttpRequest) -> OAuthHttpClientFuture<'_> {
        Box::pin(async move {
            let follows = matches!(request.redirect_policy, OAuthHttpRedirectPolicy::Follow);
            let mut request = reqwest::Request::try_from(request.request)?;
            request
                .headers_mut()
                .entry(USER_AGENT)
                .or_insert(HeaderValue::from_static(OAUTH_USER_AGENT));
            let url = request.url().to_string();
            // What is asked and answered here are keys.
            let pass = pass(true, self.0.clone());
            pass.check(&url).map_err(|why| why.to_string())?;
            let builder = reqwest::Client::builder().timeout(OAUTH_TIMEOUT);
            let client = crate::support::http::build(&url, builder)?;
            // With no pass around it no redirect is followed.
            let mut response = match follows {
                true => (pass.through(&url, false, client.execute(request)).await)
                    .map_err(|why| why.to_string())??,
                false => client.execute(request).await?,
            };
            let mut answer = axum::http::Response::builder()
                .status(response.status())
                .version(response.version());
            for (name, value) in response.headers() {
                answer = answer.header(name, value);
            }
            let mut body = Vec::new();
            while let Some(chunk) = response.chunk().await? {
                body.extend_from_slice(&chunk);
                if body.len() > MAX_OAUTH_BODY {
                    return Err(OAuthHttpClientError::from(
                        "the sign-in server's answer is too large",
                    ));
                }
            }
            Ok(answer.body(body)?)
        })
    }
}
