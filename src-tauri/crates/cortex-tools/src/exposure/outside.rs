//! What a chat read from outside, against what the person let it do before (change
//! `automatic-scope`). A yes to work on this computer, or to act on a website, was given knowing
//! what the chat had read by then: once it reads more, the next step asks once more. What a
//! website itself shows does not count against the yes to act on it, or every page would.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The yes to run commands on this computer, among the keys of the others.
pub const COMPUTER: &str = "computer";

/// The yes to go on sending after what a run read, where the person let it send by itself. That was
/// said before the run read anything, so it starts knowing of nothing.
pub const SEND: &str = "send";

/// How many texts of other chats a chat remembers having counted.
const MOST_PASSED_ON: usize = 500;

/// The website of an address, as a yes names it: its host, and its port where it is not the usual
/// one. `www.` is the same website. `None` for anything but a web address.
pub fn site(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    Some(match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    })
}

/// The key of the yes to act on `site`.
pub fn site_key(site: &str) -> String {
    format!("site:{site}")
}

/// The key of the website a page tool's result came from: where redirects ended, if it says.
pub(crate) fn page_key(page: Option<&Value>) -> Option<String> {
    let page = page?;
    let address = page.get("final_url").or_else(|| page.get("url"))?;
    site(address.as_str()?).map(|site| site_key(&site))
}

/// The number of a reading, counted from one, and the key of the place it came from, if it was one
/// that a yes can name.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Reading {
    number: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    place: Option<String>,
}

/// The readings of a chat and its workers. Two are enough to know the latest one that did not come
/// from a given place.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outside {
    #[serde(default)]
    latest: Reading,
    /// The latest from anywhere but `latest`'s place.
    #[serde(default)]
    other: Reading,
    /// The texts of other chats counted here already, by hash and oldest first: a card that is in
    /// every message is one reading for each version of it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    passed_on: Vec<String>,
    /// By the key of each yes, how many readings the person knew of when they gave it.
    #[serde(default)]
    allowed: BTreeMap<String, u32>,
}

impl Outside {
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// How many readings there are: what a card shown now is answered knowing.
    pub fn seen(&self) -> u32 {
        self.latest.number
    }

    /// Whether the chat read anything, other than in the place `key` names, that the person did not
    /// know of when they said yes to it.
    pub fn since(&self, key: &str) -> bool {
        let reading = match self.latest.place.as_deref() == Some(key) {
            true => &self.other,
            false => &self.latest,
        };
        reading.number > self.allowed.get(key).copied().unwrap_or(0)
    }

    /// Counts a reading from `place`. Returns whether an answer changed, which has to be kept.
    pub(crate) fn read(&mut self, place: Option<&str>) -> bool {
        let before = self.answers();
        if self.latest.place.as_deref() != place {
            self.other = std::mem::take(&mut self.latest);
            self.latest.number = self.other.number;
            self.latest.place = place.map(str::to_string);
        }
        self.latest.number = self.latest.number.saturating_add(1);
        before != self.answers()
    }

    /// Counts the texts `versions` of chats that read from outside, as one reading, unless each was
    /// counted before. Returns whether there is something to keep.
    pub(crate) fn pass_on(&mut self, versions: Vec<String>) -> bool {
        let mut new = false;
        for version in versions {
            if !self.passed_on.contains(&version) {
                self.passed_on.push(version);
                new = true;
            }
        }
        if !new {
            return false;
        }
        let over = self.passed_on.len().saturating_sub(MOST_PASSED_ON);
        self.passed_on.drain(..over);
        self.read(None);
        true
    }

    /// The person said yes to `key` knowing of the first `seen` readings.
    pub(crate) fn allow(&mut self, key: &str, seen: u32) {
        let known = self.allowed.entry(key.to_string()).or_default();
        *known = (*known).max(seen);
    }

    fn answers(&self) -> Vec<bool> {
        let keys = self.allowed.keys().map(String::as_str);
        [COMPUTER, SEND]
            .into_iter()
            .chain(keys)
            .map(|key| self.since(key))
            // A website nobody was asked about counts from the first reading that is not its own.
            .chain([self.other.number > 0])
            .collect()
    }
}
