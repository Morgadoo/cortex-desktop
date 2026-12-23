//! How the last call to each provider ended, of a turn or of the Test button, since Cortex
//! started, so that Settings can say what is known of a service without asking it (change
//! `long-outage`). Kept in memory only:
//! yesterday's failure says nothing about today.

use std::collections::HashMap;
use std::sync::Mutex;

use cortex_kernel::provider_error::{standing, Standing};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum CallEnd {
    Answered,
    /// Nothing answered, or the service was busy or in trouble.
    Silent,
    /// The key, the credit, or what the account may use: the person can put it right.
    Refused,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct LastCall {
    pub ended: CallEnd,
    // Of an answer, when it came; of a failure, the first of an unbroken row of them. In epoch
    // milliseconds.
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub since: i64,
    // What the failure means, as one of the provider sentences.
    pub why: Option<String>,
}

impl LastCall {
    /// After `last`, a call that ended at `now` with `error`, or with an answer.
    fn after(last: Option<&Self>, error: Option<&str>, now: i64) -> Self {
        let (ended, why) = match error.map(standing) {
            // A service that refuses one request as such is there.
            None | Some((Standing::Request, _)) => (CallEnd::Answered, None),
            Some((Standing::MayPass, why)) => (CallEnd::Silent, why),
            Some((Standing::NeedsPerson, why)) => (CallEnd::Refused, why),
        };
        let since = last
            .filter(|last| last.ended == ended && ended != CallEnd::Answered)
            .map_or(now, |last| last.since);
        Self {
            ended,
            since,
            why: why.map(Into::into),
        }
    }
}

/// The last call to each provider, by its vendor. The app's state keeps it.
#[derive(Default)]
pub struct LastCalls(Mutex<HashMap<String, LastCall>>);

impl LastCalls {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, LastCall>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// A call to the model `reference` (`vendor/model`) ended, with `error` when it failed.
    pub(in crate::chat) fn ended<E: std::fmt::Display>(&self, reference: &str, error: Option<&E>) {
        let vendor = reference.split('/').next().unwrap_or_default();
        let error = error.map(|e| e.to_string());
        let mut all = self.lock();
        let now = chrono::Utc::now().timestamp_millis();
        let last = LastCall::after(all.get(vendor), error.as_deref(), now);
        all.insert(vendor.into(), last);
    }

    /// The key or the address of `vendor` changed: what was known was of the old one.
    pub(in crate::chat) fn forget(&self, vendor: &str) {
        self.lock().remove(vendor);
    }

    pub(in crate::chat) fn of(&self, vendor: &str) -> Option<LastCall> {
        self.lock().get(vendor).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_is_dated_from_the_first_of_its_row() {
        const DROPPED: Option<&str> = Some("connection reset by peer");
        const BUSY: Option<&str> = Some("ProviderResponseError: status 529: {}");
        const REFUSED: Option<&str> = Some("ProviderResponseError: status 401: {}");
        const TOO_LONG: Option<&str> =
            Some("ProviderResponseError: status 400: {\"message\":\"maximum context length\"}");
        let mut last: Option<LastCall> = None;
        for (now, error, ended, since) in [
            (1, None, CallEnd::Answered, 1),
            (2, None, CallEnd::Answered, 2),
            (3, DROPPED, CallEnd::Silent, 3),
            (4, BUSY, CallEnd::Silent, 3),
            (5, REFUSED, CallEnd::Refused, 5),
            (6, REFUSED, CallEnd::Refused, 5),
            (7, TOO_LONG, CallEnd::Answered, 7),
            (8, DROPPED, CallEnd::Silent, 8),
        ] {
            let next = LastCall::after(last.as_ref(), error, now);
            assert_eq!((next.ended, next.since), (ended, since), "at {now}");
            assert_eq!(next.why.is_some(), error == BUSY || error == REFUSED);
            last = Some(next);
        }
    }

    #[test]
    fn it_is_kept_by_provider_and_forgotten_with_its_key() {
        let calls = LastCalls::default();
        calls.ended("mistral/one", Some(&"connection refused"));
        calls.ended::<&str>("openai/one", None);
        assert_eq!(calls.of("mistral").unwrap().ended, CallEnd::Silent);
        calls.ended::<&str>("mistral/two", None);
        assert_eq!(calls.of("mistral").unwrap().ended, CallEnd::Answered);
        calls.forget("mistral");
        assert_eq!(calls.of("mistral"), None);
        assert!(calls.of("openai").is_some());
    }
}
