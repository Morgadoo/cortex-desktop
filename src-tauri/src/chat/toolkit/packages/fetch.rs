//! What the package store asks the registries of npm, PyPI and crates.io, and how (design D4 and
//! D16 of `trusted-packages`): each request with a command's pass, only over HTTPS, with headers
//! that are always the same, and for a limited time.

use std::io::{self, Write as _};
use std::time::Duration;

use async_trait::async_trait;
use axum::body::Bytes;
use cortex_packages::request::Fetch;
use flate2::write::GzDecoder;
use futures::{stream, StreamExt as _};
use reqwest::{header, Response, StatusCode};
use tokio::time::{timeout_at, Instant};

use super::choice::AWAY;
use super::serve::{Got, No, Registry, Visit};
use crate::chat::egress::{Client, Failed, Pass, Purpose};
use crate::chat::error::ChatError;

/// For the first bytes of an answer, and then for each next one.
const SILENCE: Duration = Duration::from_secs(30);
/// For all of an answer about a package, and for all of a file.
const ANSWER: Duration = Duration::from_secs(5 * 60);
const FILE: Duration = Duration::from_secs(30 * 60);
/// What is unpacked at a time: this can become a thousand times more.
const PACKED: usize = 4 << 10;

pub(super) struct Registries(pub(super) Client);

impl Registries {
    pub(super) fn new() -> Result<Self, ChatError> {
        // Each request then asks the pass of the command that it is for.
        Ok(Self(
            Pass::app(Purpose::Packages).client("", None)?.direct(),
        ))
    }
}

const SLOW: No = No::Failed("its registry took too long");

#[async_trait]
impl Registry for Registries {
    async fn get(&self, fetch: &Fetch, visit: &Visit) -> Result<Got, No> {
        let packed = if fetch.is_file() { "identity" } else { "gzip" };
        let request = self.0.under(visit.pass.clone()).get(&fetch.address);
        let request = request.header("accept", fetch.accept);
        let request = request.header("accept-encoding", packed);
        let end = Instant::now() + if fetch.is_file() { FILE } else { ANSWER };
        let first = timeout_at(Instant::now() + SILENCE, request.send());
        let answer = first.await.map_err(|_| SLOW)?.map_err(|why| match &why {
            Failed::Refused(why) => No::CannotAsk(Visit::stays(why)),
            why if why.is_connect() => No::CannotAsk(AWAY),
            _ => No::Failed("the connection to its registry failed"),
        })?;
        let says = |name| {
            answer
                .headers()
                .get(name)
                .and_then(|value| value.to_str().ok())
        };
        match answer.status() {
            StatusCode::OK => {}
            StatusCode::NOT_FOUND | StatusCode::GONE => return Err(No::NotThere),
            status if status.is_redirection() => {
                let to = says(header::LOCATION).and_then(|to| answer.url().join(to).ok());
                let to = to.ok_or(No::Failed("its registry sent on to nowhere"))?;
                return Ok(Got::GoOn(to.into()));
            }
            status => {
                log::warn!("a package registry answered with {status}");
                return Err(No::Failed("its registry answered with an error"));
            }
        }
        // Only the checksum says what a file is.
        let (mut unpacks, mut is_right) = (None, fetch.is_file());
        if !is_right {
            let kind = says(header::CONTENT_TYPE).and_then(|kind| kind.split(';').next());
            is_right = kind.is_some_and(|kind| kind.trim().eq_ignore_ascii_case(fetch.accept));
            match says(header::CONTENT_ENCODING) {
                None => {}
                Some("gzip") => unpacks = Some(GzDecoder::new(Vec::new())),
                Some(_) => is_right = false,
            }
        }
        is_right
            .then(|| Got::Parts(parts(answer, (end, SILENCE), unpacks)))
            .ok_or(No::Failed("its registry's answer is of another kind"))
    }
}

/// The parts of an answer as they come, until `end` or until there is nothing new for `silence`.
fn parts(
    answer: Response,
    (end, silence): (Instant, Duration),
    unpacks: Option<GzDecoder<Vec<u8>>>,
) -> super::serve::Parts {
    let parts = stream::try_unfold(answer, move |mut answer| async move {
        let silent = end.min(Instant::now() + silence);
        loop {
            // Parts that are always there never wait, and only a wait looks at the time or lets
            // others go on.
            tokio::task::consume_budget().await;
            if Instant::now() >= silent {
                return Err(io::ErrorKind::TimedOut.into());
            }
            let next = timeout_at(silent, answer.chunk()).await;
            let next = next.map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?;
            match next.map_err(|why| io::Error::other(why.without_url()))? {
                // It says nothing, so the time goes on.
                Some(part) if part.is_empty() => {}
                part => return Ok::<_, io::Error>(part.map(|part| (part, answer))),
            }
        }
    });
    let Some(unpacks) = unpacks else {
        return parts.boxed();
    };
    let pieces = parts.flat_map(|part| match part {
        Ok(part) => {
            let at = (0..part.len()).step_by(PACKED);
            let piece = move |at| Ok(part.slice(at..part.len().min(at + PACKED)));
            stream::iter(at.map(piece)).boxed()
        }
        Err(why) => stream::iter([Err(why)]).boxed(),
    });
    let unpacked = stream::try_unfold(
        (pieces.boxed(), Some(unpacks)),
        |(mut pieces, unpacks)| async move {
            let Some(mut unpacks) = unpacks else {
                return Ok(None);
            };
            let piece: Option<Bytes> = pieces.next().await.transpose()?;
            match &piece {
                Some(piece) => unpacks.write_all(piece)?,
                // Also says whether all of it came.
                None => unpacks.try_finish()?,
            }
            let part = Bytes::from(std::mem::take(unpacks.get_mut()));
            Ok(Some((part, (pieces, piece.map(|_| unpacks)))))
        },
    );
    unpacked.boxed()
}

#[cfg(test)]
pub(super) mod tests;
