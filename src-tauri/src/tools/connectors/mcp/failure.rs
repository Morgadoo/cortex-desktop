//! What a failed call says about whether the server got it.

use super::*;
use rmcp::transport::streamable_http_client::StreamableHttpError;
use std::io::ErrorKind;

impl McpConnector {
    /// Separates a server that answered with an error from one the session could not reach, and
    /// that from a call that was sent and lost.
    pub(super) fn describe_call_failure(&self, error: ServiceError) -> ToolError {
        let text = format!("{}: {error}", self.id);
        match error {
            ServiceError::TransportSend(error) if never_arrived(error.error.as_ref()) => {
                ToolError::Unreachable(text)
            }
            ServiceError::TransportSend(_)
            | ServiceError::TransportClosed
            | ServiceError::Timeout { .. }
            | ServiceError::Cancelled { .. } => ToolError::Lost(text),
            other => ToolError::ExecutionFailed(format!("MCP tool call failed: {other}")),
        }
    }
}

/// Whether the server cannot have acted on what failed to be sent: no connection was made, Privado
/// kept it here, or the server refused it before reading it. A pipe can break with part of the call
/// on the other side.
fn never_arrived(error: &(dyn std::error::Error + 'static)) -> bool {
    let kept = |error: &std::io::Error| {
        use ErrorKind::{ConnectionRefused, PermissionDenied};
        matches!(error.kind(), ConnectionRefused | PermissionDenied)
    };
    if let Some(error) = error.downcast_ref::<std::io::Error>() {
        return kept(error);
    }
    match error.downcast_ref::<StreamableHttpError<reqwest::Error>>() {
        Some(StreamableHttpError::Client(error)) => error.is_connect(),
        Some(StreamableHttpError::Io(error)) => kept(error),
        Some(
            StreamableHttpError::SessionExpired
            | StreamableHttpError::AuthRequired(_)
            | StreamableHttpError::InsufficientScope(_),
        ) => true,
        _ => false,
    }
}
