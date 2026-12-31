//! A connection that stays open, and asks its pass before each write.

use std::io::{Error, ErrorKind, Result};
use std::pin::Pin;
use std::task::{Context, Poll};

use lettre::transport::smtp::client::AsyncTokioStream;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;

use super::Pass;
use crate::chat::error::ChatError;

/// What does not speak HTTP (a WebSocket, email, what an agent's machine sends) goes out through
/// this, under its TLS if it has one. Once a write is refused no other goes: what was prepared
/// before Private does not leave after it, not even when Private is off again.
pub(crate) struct Guarded<S = TcpStream> {
    pub(super) stream: S,
    pub(super) pass: Pass,
    pub(super) url: String,
    pub(super) refused: Option<String>,
}

impl<S> Guarded<S> {
    fn ask(&mut self) -> Result<()> {
        if self.refused.is_none() {
            self.refused = self.pass.check(&self.url).err().map(|why| why.to_string());
        }
        match &self.refused {
            Some(why) => Err(Error::new(
                ErrorKind::PermissionDenied,
                ChatError::Invalid(why.clone()),
            )),
            None => Ok(()),
        }
    }
}

impl<S> std::fmt::Debug for Guarded<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Guarded")
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Guarded<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<Result<()>> {
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Guarded<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<Result<usize>> {
        self.ask()?;
        Pin::new(&mut self.stream).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

/// lettre sends an email over it.
impl<S: AsyncRead + AsyncWrite + Send + Sync + Unpin> AsyncTokioStream for Guarded<S> {
    fn peer_addr(&self) -> Result<std::net::SocketAddr> {
        Err(ErrorKind::Unsupported.into())
    }
}
