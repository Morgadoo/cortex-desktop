//! A JSON object as its keys and the text of its values, to write it again with some left out.

use std::collections::HashSet;
use std::fmt;

use serde::de::{Deserialize, Deserializer, Error, MapAccess, Visitor};
use serde_json::value::RawValue;

use super::{BadAnswer, MOST};

/// In the answer's order. Two equal keys are refused: this and the tool that reads the answer
/// could each take another one.
pub(super) struct Object<'a>(Vec<(String, &'a RawValue)>);

impl<'a> Object<'a> {
    pub fn read(text: &'a str) -> Result<Self, BadAnswer> {
        serde_json::from_str(text).map_err(|_| BadAnswer::NotUnderstood)
    }

    /// The object at `key`; an empty one when there is none.
    pub fn object(&self, key: &str) -> Result<Self, BadAnswer> {
        match self.get(key) {
            Some(value) => Self::read(value.get()),
            None => Ok(Self(Vec::new())),
        }
    }

    pub fn get(&self, key: &str) -> Option<&'a RawValue> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| *v)
    }

    /// The text at `key`.
    pub fn text(&self, key: &str) -> Option<String> {
        as_text(self.get(key)?)
    }

    pub fn entries(&self) -> impl Iterator<Item = (&str, &'a RawValue)> {
        self.0.iter().map(|(key, value)| (key.as_str(), *value))
    }
}

pub(super) fn as_text(value: &RawValue) -> Option<String> {
    serde_json::from_str(value.get()).ok()
}

/// Writes an object of keys and values that are JSON already.
pub(super) fn written<'v>(entries: impl Iterator<Item = (&'v str, &'v str)>) -> String {
    let mut out = String::from("{");
    for (key, value) in entries {
        if out.len() > 1 {
            out.push(',');
        }
        out.push_str(&quoted(key));
        out.push(':');
        out.push_str(value);
    }
    out.push('}');
    out
}

pub(super) fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

/// Writes a list of values that are JSON already.
pub(super) fn list<'v>(items: impl Iterator<Item = &'v str>) -> String {
    let items: Vec<&str> = items.collect();
    format!("[{}]", items.join(","))
}

impl<'de: 'a, 'a> Deserialize<'de> for Object<'a> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Entries;
        impl<'de> Visitor<'de> for Entries {
            type Value = Vec<(String, &'de RawValue)>;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut from: A) -> Result<Self::Value, A::Error> {
                let mut entries = Vec::new();
                let mut keys = HashSet::new();
                while let Some((key, value)) = from.next_entry::<String, &RawValue>()? {
                    if entries.len() >= MOST || !keys.insert(key.clone()) {
                        return Err(A::Error::custom("too many keys, or one twice"));
                    }
                    entries.push((key, value));
                }
                Ok(entries)
            }
        }
        from.deserialize_map(Entries).map(Object)
    }
}
