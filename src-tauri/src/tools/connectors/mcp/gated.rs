//! The HTTP clients of an MCP server: each asks the egress gate before every request, so that
//! turning Privado on also ends what an open session, its reconnections and its token refresh
//! would send.

use super::{HeaderName, HeaderValue, ToolError};
use crate::chat::egress::{self, Purpose};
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
    egress::check(Purpose::Connector, url).map_err(egress::Blocked::message)
}

/// The client of a session. A redirect is followed on the same origin only: the session's id and
/// the server's own headers go with every request.
#[derive(Clone)]
pub(super) struct GatedClient(reqwest::Client);

impl GatedClient {
    pub(super) fn new() -> Result<Self, ToolError> {
        reqwest::Client::builder()
            // As rmcp's own: a kept connection stalls its next request on Linux.
            .pool_max_idle_per_host(0)
            .redirect(crate::support::http::same_origin())
            .build()
            .map(Self)
            .map_err(|e| ToolError::ExecutionFailed(format!("could not start an HTTP client: {e}")))
    }

    fn ask(&self, uri: &str) -> Result<&reqwest::Client, Failed> {
        allowed(uri).map_err(|message| {
            StreamableHttpError::Io(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                message,
            ))
        })?;
        Ok(&self.0)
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
        self.ask(&uri)?
            .post_message(uri, message, session_id, auth_header, custom_headers)
            .await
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
        self.ask(&uri)?
            .post_message_with_response_limits(
                uri,
                message,
                session_id,
                auth_header,
                custom_headers,
                limits,
            )
            .await
    }

    async fn delete_session(
        &self,
        uri: Arc<str>,
        session_id: Arc<str>,
        auth_header: Option<String>,
        custom_headers: Headers,
    ) -> Result<(), Failed> {
        self.ask(&uri)?
            .delete_session(uri, session_id, auth_header, custom_headers)
            .await
    }

    async fn get_stream(
        &self,
        uri: Arc<str>,
        session_id: Option<Arc<str>>,
        last_event_id: Option<String>,
        auth_header: Option<String>,
        custom_headers: Headers,
    ) -> Result<BoxedSseResponse, Failed> {
        self.ask(&uri)?
            .get_stream(uri, session_id, last_event_id, auth_header, custom_headers)
            .await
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
        self.ask(&uri)?
            .get_stream_with_max_sse_event_size(
                uri,
                session_id,
                last_event_id,
                auth_header,
                custom_headers,
                max_sse_event_size,
            )
            .await
    }
}

/// The client of signing in and of refreshing a token: discovery, registration and the token
/// server, each of which may be another machine than the server itself.
pub(super) struct GatedOAuthClient {
    follow: reqwest::Client,
    stop: reqwest::Client,
}

impl GatedOAuthClient {
    pub(super) fn new() -> Result<Self, reqwest::Error> {
        let client = |redirects| {
            reqwest::Client::builder()
                .timeout(OAUTH_TIMEOUT)
                .redirect(redirects)
                .build()
        };
        Ok(Self {
            follow: client(crate::support::http::same_origin())?,
            stop: client(reqwest::redirect::Policy::none())?,
        })
    }
}

impl OAuthHttpClient for GatedOAuthClient {
    fn execute(&self, request: OAuthHttpRequest) -> OAuthHttpClientFuture<'_> {
        Box::pin(async move {
            let client = match request.redirect_policy {
                OAuthHttpRedirectPolicy::Follow => &self.follow,
                _ => &self.stop,
            };
            let mut request = reqwest::Request::try_from(request.request)?;
            request
                .headers_mut()
                .entry(USER_AGENT)
                .or_insert(HeaderValue::from_static(OAUTH_USER_AGENT));
            allowed(request.url().as_str())?;
            let mut response = client.execute(request).await?;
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
