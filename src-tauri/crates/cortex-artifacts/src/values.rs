//! Checked values of the envelope: ids, hashes, principals, paths, slugs, language tags and
//! timestamps.
//!
//! Each is a newtype that can only hold a valid value, and that checks it while deserializing,
//! so a manifest from a model, a shared folder or a server is refused as it is read instead of
//! deep inside the code that uses it. The rules are the ones of
//! `docs/schemas/artifact-envelope-v1.schema.json`; `tests/schema.rs` proves both agree.

use std::fmt;

use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

/// A string that breaks the rule of the type it was meant to become.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{value:?} is not {what}")]
pub struct InvalidValue {
    /// What the value should have been ("a UUIDv7", "a path under source/").
    pub what: &'static str,
    pub value: String,
}

fn invalid<T>(what: &'static str, value: impl Into<String>) -> Result<T, InvalidValue> {
    Err(InvalidValue {
        what,
        value: value.into(),
    })
}

/// JSON Schema counts string length in code points, not bytes.
fn chars_within(s: &str, min: usize, max: usize) -> bool {
    let n = s.chars().count();
    (min..=max).contains(&n)
}

/// Declares a newtype over `String` whose values pass `$check`.
macro_rules! checked_string {
    ($(#[$doc:meta])* $name:ident, $what:literal, $check:expr) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        #[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
        pub struct $name(String);

        impl $name {
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = InvalidValue;
            fn try_from(s: String) -> Result<Self, InvalidValue> {
                let check: fn(&str) -> bool = $check;
                if check(&s) {
                    Ok(Self(s))
                } else {
                    invalid($what, s)
                }
            }
        }

        impl TryFrom<&str> for $name {
            type Error = InvalidValue;
            fn try_from(s: &str) -> Result<Self, InvalidValue> {
                Self::try_from(s.to_string())
            }
        }

        impl From<$name> for String {
            fn from(v: $name) -> String {
                v.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

fn is_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

checked_string!(
    /// Lower-case kebab-case, at most 64 characters: subtypes, formats, renderers, channels.
    Slug,
    "a lower-case kebab-case slug of at most 64 characters",
    is_slug
);

checked_string!(
    /// A BCP 47 language tag in the simple form the schema accepts (`pt-PT`, `en`, `zh-Hant-TW`).
    LanguageTag,
    "a BCP 47 language tag",
    |s| {
        let mut parts = s.split('-');
        let primary = parts.next().unwrap_or_default();
        s.len() <= 35
            && (2..=3).contains(&primary.len())
            && primary.bytes().all(|b| b.is_ascii_alphabetic())
            && parts
                .all(|p| (2..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
    }
);

checked_string!(
    /// An IANA media type (`text/markdown`, `image/svg+xml`), optionally with parameters.
    MediaType,
    "an IANA media type",
    |s| {
        fn token(t: &str) -> bool {
            let mut bytes = t.bytes();
            matches!(bytes.next(), Some(b) if b.is_ascii_lowercase() || b.is_ascii_digit())
                && bytes.all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || b"!#$&^_.+-".contains(&b)
                })
        }
        // The schema's `(;.*)?` uses `.`, which does not match line breaks.
        let (essence, params) = match s.split_once(';') {
            Some((e, p)) => (e, Some(p)),
            None => (s, None),
        };
        chars_within(s, 1, 255)
            && params.is_none_or(|p| !p.contains(['\n', '\r', '\u{2028}', '\u{2029}']))
            && essence
                .split_once('/')
                .is_some_and(|(a, b)| token(a) && token(b))
    }
);

checked_string!(
    /// An id the app itself writes for a chat, Projeto, code task or agent run (`p-loja`).
    LocalId,
    "an app id (letters, digits, '.', '_' or '-', at most 128)",
    |s| (1..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
);

checked_string!(
    /// An SPDX license expression (`CC-BY-4.0`, `GPL-3.0-or-later OR MIT`).
    License,
    "an SPDX license expression",
    |s| {
        chars_within(s, 1, 200)
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".+:()- ".contains(&b))
    }
);

checked_string!(
    /// A free label; it may not start with a space or contain a comma, so lists of tags can be
    /// typed and shown comma-separated.
    Tag,
    "a tag (no comma, not starting with a space, at most 100 characters)",
    |s| chars_within(s, 1, 100) && !s.contains(',') && !s.starts_with(char::is_whitespace)
);

checked_string!(
    /// A key of `extensions`: `<namespace>:<name>`, such as `hub:canonicalUrl` or `org:costCenter`.
    ExtensionKey,
    "an extension key of the form <namespace>:<name>",
    |s| {
        let Some((ns, name)) = s.split_once(':') else {
            return false;
        };
        let ns_ok = (1..=32).contains(&ns.len())
            && ns.as_bytes()[0].is_ascii_lowercase()
            && ns
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        let name_ok = (1..=64).contains(&name.len())
            && name.as_bytes()[0].is_ascii_alphabetic()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
        ns_ok && name_ok
    }
);

/// A full SHA-256, written `sha256:<64 lower-case hex>`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct ContentHash(String);

impl ContentHash {
    const PREFIX: &'static str = "sha256:";

    /// The hash of `bytes`.
    pub fn of(bytes: &[u8]) -> Self {
        let digest = Sha256::digest(bytes);
        let mut s = String::with_capacity(Self::PREFIX.len() + 64);
        s.push_str(Self::PREFIX);
        for b in digest {
            s.push_str(&format!("{b:02x}"));
        }
        Self(s)
    }

    /// The 64 hex characters, without the algorithm.
    pub fn hex(&self) -> &str {
        &self.0[Self::PREFIX.len()..]
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ContentHash {
    type Error = InvalidValue;
    fn try_from(s: String) -> Result<Self, InvalidValue> {
        let ok = s.strip_prefix(Self::PREFIX).is_some_and(|hex| {
            hex.len() == 64
                && hex
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        });
        if ok {
            Ok(Self(s))
        } else {
            invalid("a full SHA-256 written sha256:<64 lower-case hex>", s)
        }
    }
}

impl From<ContentHash> for String {
    fn from(v: ContentHash) -> String {
        v.0
    }
}

impl fmt::Display for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A lower-case UUID version 7 (RFC 9562): artifact and version ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Uuid7(#[cfg_attr(feature = "typescript", ts(type = "string"))] uuid::Uuid);

impl Uuid7 {
    /// A fresh id. Time-ordered, so ids sort by creation (design D2).
    pub fn new() -> Self {
        Self(uuid::Uuid::now_v7())
    }

    /// The last 8 hex characters: random bits, unlike the first 8, which every id made within
    /// about a minute shares.
    pub fn last8(&self) -> String {
        let s = self.to_string();
        s[s.len() - 8..].to_string()
    }
}

impl Default for Uuid7 {
    fn default() -> Self {
        Self::new()
    }
}

impl std::str::FromStr for Uuid7 {
    type Err = InvalidValue;
    fn from_str(s: &str) -> Result<Self, InvalidValue> {
        // The uuid crate also accepts upper case, braces and the simple form; the manifest
        // allows one spelling only, so the text is checked before it is parsed.
        let b = s.as_bytes();
        let shape = b.len() == 36
            && b.iter().enumerate().all(|(i, &c)| match i {
                8 | 13 | 18 | 23 => c == b'-',
                _ => c.is_ascii_digit() || (b'a'..=b'f').contains(&c),
            })
            && b[14] == b'7'
            && matches!(b[19], b'8' | b'9' | b'a' | b'b');
        match uuid::Uuid::parse_str(s) {
            Ok(u) if shape => Ok(Self(u)),
            _ => invalid("a lower-case UUIDv7", s),
        }
    }
}

impl fmt::Display for Uuid7 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.hyphenated().fmt(f)
    }
}

impl Serialize for Uuid7 {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Uuid7 {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// An RFC 3339 time in UTC, written with `Z`.
///
/// The text is kept as written, so a manifest read and written back is unchanged even when
/// it has more fractional digits than this code would write.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Timestamp(String);

impl Timestamp {
    pub fn now() -> Self {
        Self(Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true))
    }

    pub fn at(&self) -> DateTime<Utc> {
        // Checked when the value was made, so this cannot fail.
        DateTime::parse_from_rfc3339(&self.0)
            .map(|t| t.with_timezone(&Utc))
            .unwrap_or_default()
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<DateTime<Utc>> for Timestamp {
    fn from(t: DateTime<Utc>) -> Self {
        Self(t.to_rfc3339_opts(SecondsFormat::AutoSi, true))
    }
}

impl TryFrom<String> for Timestamp {
    type Error = InvalidValue;
    fn try_from(s: String) -> Result<Self, InvalidValue> {
        // RFC 3339 also allows offsets and a lower-case `t`/`z`; the manifest allows UTC with
        // `Z` only, so times compare as text and read the same everywhere.
        let b = s.as_bytes();
        let digits =
            |r: std::ops::Range<usize>| b.get(r).is_some_and(|d| d.iter().all(u8::is_ascii_digit));
        let fixed = b.len() >= 20
            && digits(0..4)
            && b[4] == b'-'
            && digits(5..7)
            && b[7] == b'-'
            && digits(8..10)
            && b[10] == b'T'
            && digits(11..13)
            && b[13] == b':'
            && digits(14..16)
            && b[16] == b':'
            && digits(17..19);
        let tail_ok = fixed
            && match &b[19..] {
                [b'Z'] => true,
                [b'.', frac @ .., b'Z'] => {
                    (1..=9).contains(&frac.len()) && frac.iter().all(u8::is_ascii_digit)
                }
                _ => false,
            };
        if tail_ok && DateTime::parse_from_rfc3339(&s).is_ok() {
            Ok(Self(s))
        } else {
            invalid("an RFC 3339 time in UTC ending in Z", s)
        }
    }
}

impl From<Timestamp> for String {
    fn from(v: Timestamp) -> String {
        v.0
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The kind of a principal, which is the prefix of its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrincipalKind {
    User,
    Agent,
    Model,
    Group,
}

impl PrincipalKind {
    fn from_prefix(prefix: &str) -> Option<Self> {
        match prefix {
            "user" => Some(Self::User),
            "agent" => Some(Self::Agent),
            "model" => Some(Self::Model),
            "group" => Some(Self::Group),
            _ => None,
        }
    }
}

/// Whether `s` is `<prefix>:<id>` with a prefix in `kinds` and an id without white space.
fn principal_of(s: &str, kinds: &[PrincipalKind]) -> bool {
    s.chars().count() <= 256
        && s.split_once(':').is_some_and(|(prefix, rest)| {
            PrincipalKind::from_prefix(prefix).is_some_and(|k| kinds.contains(&k))
                && !rest.is_empty()
                && !rest.chars().any(char::is_whitespace)
        })
}

/// Declares a principal newtype that accepts the given kinds.
macro_rules! principal {
    ($(#[$doc:meta])* $name:ident, $what:literal, [$($kind:ident),+]) => {
        checked_string!($(#[$doc])* $name, $what, |s| principal_of(s, &[$(PrincipalKind::$kind),+]));

        impl $name {
            /// The kind, read from the prefix.
            pub fn kind(&self) -> PrincipalKind {
                self.0
                    .split_once(':')
                    .and_then(|(p, _)| PrincipalKind::from_prefix(p))
                    .unwrap_or(PrincipalKind::User)
            }
        }
    };
}

principal!(
    /// Who did something: `user:`, `agent:` or `model:`. Never a group: a group does not act.
    AuthorId,
    "a user:, agent: or model: principal",
    [User, Agent, Model]
);
principal!(
    /// Who owns an artifact: `user:` or `group:`.
    OwnerId,
    "a user: or group: principal",
    [User, Group]
);
principal!(
    /// Who a permission is granted to: `user:`, `agent:` or `group:`.
    GranteeId,
    "a user:, agent: or group: principal",
    [User, Agent, Group]
);
principal!(
    /// A model (`model:sonnet-5.5`).
    ModelId,
    "a model: principal",
    [Model]
);
principal!(
    /// A person (`user:local`).
    UserId,
    "a user: principal",
    [User]
);

impl OwnerId {
    /// The person using this computer, before an organization gives them another identity.
    pub fn local_user() -> Self {
        Self("user:local".into())
    }
}

impl AuthorId {
    pub fn local_user() -> Self {
        Self("user:local".into())
    }
}

/// Characters Windows forbids in file names, besides the separators.
const FORBIDDEN: &[char] = &[':', '*', '?', '"', '<', '>', '|'];

/// `s` as NFC, if it is a relative path inside the artifact folder that starts with one of
/// `roles` (`"source/"`). Paths are a security boundary: a manifest may come from a model or
/// another device, and a reader must never follow one out of the folder.
fn relative_path(s: &str, roles: &[&str]) -> Option<String> {
    // macOS file systems may hand back NFD; the manifest and the version tree hold NFC so the
    // same name hashes and compares the same on every platform.
    let s: String = s.nfc().collect();
    let ok = chars_within(&s, 1, 240)
        && roles.iter().any(|r| s.starts_with(r))
        && s.split('/').all(|seg| {
            !seg.is_empty()
                && seg != "."
                && seg != ".."
                && !seg
                    .chars()
                    .any(|c| c == '\\' || (c as u32) < 0x20 || FORBIDDEN.contains(&c))
        });
    ok.then_some(s)
}

/// Declares a path newtype for one role.
macro_rules! role_path {
    ($(#[$doc:meta])* $name:ident, $what:literal, [$($role:literal),+]) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        #[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
        pub struct $name(String);

        impl $name {
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = InvalidValue;
            fn try_from(s: String) -> Result<Self, InvalidValue> {
                match relative_path(&s, &[$($role),+]) {
                    Some(p) => Ok(Self(p)),
                    None => invalid($what, s),
                }
            }
        }

        impl TryFrom<&str> for $name {
            type Error = InvalidValue;
            fn try_from(s: &str) -> Result<Self, InvalidValue> {
                Self::try_from(s.to_string())
            }
        }

        impl From<$name> for String {
            fn from(v: $name) -> String {
                v.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

role_path!(
    /// The source file's path: under `source/`.
    SourcePath,
    "a relative path under source/",
    ["source/"]
);
role_path!(
    /// A content file's path (an asset, or any file of a version tree): under `source/` or
    /// `assets/`.
    ContentPath,
    "a relative path under source/ or assets/",
    ["source/", "assets/"]
);
role_path!(
    /// An export's path: under `exports/`.
    ExportPath,
    "a relative path under exports/",
    ["exports/"]
);

impl From<SourcePath> for ContentPath {
    fn from(p: SourcePath) -> Self {
        Self(p.0)
    }
}

/// What an app may use: the browser storage of its frame, the models, or one Ligação.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(type = "\"storage\" | \"model\" | `connection:${string}`")
)]
pub enum Capability {
    Storage,
    Model,
    /// `connection:<id>`.
    Connection(String),
}

impl TryFrom<String> for Capability {
    type Error = InvalidValue;
    fn try_from(s: String) -> Result<Self, InvalidValue> {
        match s.as_str() {
            "storage" => Ok(Self::Storage),
            "model" => Ok(Self::Model),
            other => match other.strip_prefix("connection:") {
                Some(id)
                    if !id.is_empty()
                        && s.len() <= 200
                        && id
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) =>
                {
                    Ok(Self::Connection(id.to_string()))
                }
                _ => invalid("storage, model or connection:<id>", s),
            },
        }
    }
}

impl fmt::Display for Capability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Storage => f.write_str("storage"),
            Self::Model => f.write_str("model"),
            Self::Connection(id) => write!(f, "connection:{id}"),
        }
    }
}

impl Serialize for Capability {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Capability {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Self::try_from(String::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests;
