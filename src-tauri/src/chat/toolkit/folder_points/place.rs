//! A path as a record keeps it: text, also for a name that is not.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A path inside the person's folder, or what a link says.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(type = "string"))]
pub struct Place(pub PathBuf);

/// Starts a name that is not text, kept as its bytes in base64: no path has this character.
const BYTES: char = '\0';

impl Serialize for Place {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use base64::Engine as _;
        match self.0.to_str() {
            Some(text) => serializer.serialize_str(text),
            None => {
                let bytes = self.0.as_os_str().as_encoded_bytes();
                let text = base64::engine::general_purpose::STANDARD.encode(bytes);
                serializer.serialize_str(&format!("{BYTES}{text}"))
            }
        }
    }
}

impl<'de> Deserialize<'de> for Place {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let Some(coded) = text.strip_prefix(BYTES) else {
            return Ok(Self(text.into()));
        };
        bytes(coded).map(Self).ok_or_else(|| {
            serde::de::Error::custom("a file name in a restore point cannot be read")
        })
    }
}

#[cfg(unix)]
fn bytes(coded: &str) -> Option<PathBuf> {
    use base64::Engine as _;
    use std::os::unix::ffi::OsStringExt as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(coded)
        .ok()?;
    Some(std::ffi::OsString::from_vec(bytes).into())
}

#[cfg(not(unix))]
fn bytes(_: &str) -> Option<PathBuf> {
    None
}

impl From<&Path> for Place {
    fn from(path: &Path) -> Self {
        Self(path.to_path_buf())
    }
}
