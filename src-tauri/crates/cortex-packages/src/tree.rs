//! A JSON, TOML or YAML file as one small tree, with a limit on how much of it there is. The
//! files come from strangers: a few megabytes can say millions of things, or things inside things
//! with no end.

use std::borrow::Cow;
use std::cell::Cell;
use std::fmt;

use saphyr_parser::{Event, ParseOptions, Parser};
use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};

use crate::lockfile::Unread;

/// Values in one file. The largest lockfiles found have some hundreds of thousands.
const MOST_VALUES: usize = 1_500_000;
/// Things inside things in a YAML file; the lockfiles have six. `serde_json` stops at 128 and
/// `toml` at 80 by themselves.
const DEEPEST: usize = 64;

/// A value of the file.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Node<'a> {
    Nothing,
    /// A text, a number or a yes or no, as text.
    Text(Cow<'a, str>),
    List(Vec<Node<'a>>),
    /// In the file's order, with a repeated key as often as it is there.
    Map(Vec<(Cow<'a, str>, Node<'a>)>),
}

impl<'a> Node<'a> {
    pub fn get(&self, key: &str) -> Option<&Self> {
        self.entries().find(|(k, _)| *k == key).map(|(_, v)| v)
    }

    /// The text at `key`.
    pub fn text(&self, key: &str) -> Option<&str> {
        self.get(key)?.as_text()
    }

    /// The checksum at `key`, or in the place of what has it; empty when that is no text.
    pub fn checksum(&self, key: &str) -> Option<String> {
        let there = self.get(key).or((!self.is_map()).then_some(self))?;
        Some(crate::lockfile::kept(there.as_text().unwrap_or_default()))
    }

    pub fn as_text(&self) -> Option<&str> {
        match self {
            Node::Text(text) => Some(text),
            _ => None,
        }
    }

    /// What a map holds; nothing for any other value.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &Self)> {
        let entries = match self {
            Node::Map(entries) => entries.as_slice(),
            _ => &[],
        };
        entries.iter().map(|(k, v)| (k.as_ref(), v))
    }

    /// What the list at `key` holds, or what is there in its place.
    pub fn list(&self, key: &str) -> &[Self] {
        match self.get(key) {
            Some(Node::List(items)) => items,
            None if !self.is_map() => std::slice::from_ref(self),
            other => other.map_or(&[], std::slice::from_ref),
        }
    }

    /// What a list holds, or the value itself.
    pub fn items(&self) -> &[Self] {
        match self {
            Node::List(items) => items,
            one => std::slice::from_ref(one),
        }
    }

    /// The names a map at `key` has.
    pub fn names(&self, key: &str) -> impl Iterator<Item = &str> {
        self.get(key)
            .into_iter()
            .flat_map(|map| map.entries().map(|(name, _)| name))
    }

    pub fn is_map(&self) -> bool {
        matches!(self, Node::Map(_))
    }
}

/// How many more values a file may have.
struct Room(Cell<usize>);

impl Room {
    fn new() -> Self {
        Self(Cell::new(MOST_VALUES))
    }

    /// Takes the place of one value; false when there is none left.
    fn take(&self) -> bool {
        let left = self.0.get();
        self.0.set(left.saturating_sub(1));
        left > 0
    }

    /// Why reading stopped: this limit, or the file.
    fn why(&self) -> Unread {
        match self.0.get() {
            0 => Unread::TooMany,
            _ => Unread::Damaged,
        }
    }
}

pub(crate) fn json(text: &str) -> Result<Node<'_>, Unread> {
    let room = Room::new();
    let mut reader = serde_json::Deserializer::from_str(text);
    let node = Seed(&room)
        .deserialize(&mut reader)
        .map_err(|_| room.why())?;
    reader.end().map_err(|_| Unread::Damaged)?;
    Ok(node)
}

/// The most that reading one TOML file may cost. Real lockfiles cost up to a third of it.
const MOST_COST: usize = 3_000_000;

/// Whether a TOML file costs more than that. Its text is walked, and nothing of it is kept.
fn costs_too_much(text: &str) -> bool {
    use toml_parser::lexer::TokenKind::{Dot, LeftCurlyBracket, LeftSquareBracket};
    let mut left = MOST_COST;
    toml_parser::Source::new(text).lex().any(|piece| {
        // What can begin a table or a list counts for more.
        let begins = matches!(piece.kind(), Dot | LeftCurlyBracket | LeftSquareBracket);
        left = left.saturating_sub(if begins { 20 } else { 1 });
        left == 0
    })
}

pub(crate) fn toml(text: &str) -> Result<Node<'_>, Unread> {
    if costs_too_much(text) {
        return Err(Unread::TooMany);
    }
    let room = Room::new();
    let reader = toml::Deserializer::parse(text).map_err(|_| Unread::Damaged)?;
    Seed(&room).deserialize(reader).map_err(|_| room.why())
}

struct Seed<'r>(&'r Room);

impl<'de> DeserializeSeed<'de> for Seed<'_> {
    type Value = Node<'de>;

    fn deserialize<D: Deserializer<'de>>(self, from: D) -> Result<Node<'de>, D::Error> {
        if !self.0.take() {
            return Err(D::Error::custom("too many values"));
        }
        from.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Seed<'_> {
    type Value = Node<'de>;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a value")
    }

    fn visit_unit<E: Error>(self) -> Result<Node<'de>, E> {
        Ok(Node::Nothing)
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Node<'de>, E> {
        Ok(Node::Text(value.to_string().into()))
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Node<'de>, E> {
        Ok(Node::Text(value.to_string().into()))
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Node<'de>, E> {
        Ok(Node::Text(value.to_string().into()))
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Node<'de>, E> {
        Ok(Node::Text(value.to_string().into()))
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Node<'de>, E> {
        Ok(Node::Text(value.to_owned().into()))
    }

    fn visit_borrowed_str<E: Error>(self, value: &'de str) -> Result<Node<'de>, E> {
        Ok(Node::Text(value.into()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut from: A) -> Result<Node<'de>, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = from.next_element_seed(Seed(self.0))? {
            items.push(item);
        }
        Ok(Node::List(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut from: A) -> Result<Node<'de>, A::Error> {
        let mut entries = Vec::new();
        while let Some(key) = from.next_key::<String>()? {
            entries.push((key.into(), from.next_value_seed(Seed(self.0))?));
        }
        Ok(Node::Map(entries))
    }
}

/// A list or a map of a YAML file that is still open.
enum Open<'a> {
    List(Vec<Node<'a>>),
    /// With the key whose value comes next.
    Map(Vec<(Cow<'a, str>, Node<'a>)>, Option<Cow<'a, str>>),
}

/// The documents of a YAML file. No lockfile repeats a part of itself by a reference (`*name`),
/// and a few of those can make a small file enormous, so one with any is refused.
pub(crate) fn yaml(text: &str) -> Result<Vec<Node<'_>>, Unread> {
    let room = Room::new();
    let options = ParseOptions::default().max_block_depth(DEEPEST);
    let mut documents = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    for event in Parser::new_from_str_with_options(text, options) {
        let (event, _) = event.map_err(|_| Unread::Damaged)?;
        let whole = match event {
            Event::Alias(_) => return Err(Unread::UnknownLayout),
            Event::SequenceStart(..) | Event::MappingStart(..) => {
                if open.len() >= DEEPEST {
                    return Err(Unread::Damaged);
                }
                if !room.take() {
                    return Err(Unread::TooMany);
                }
                open.push(match event {
                    Event::SequenceStart(..) => Open::List(Vec::new()),
                    _ => Open::Map(Vec::new(), None),
                });
                continue;
            }
            Event::Scalar(text, ..) => {
                if !room.take() {
                    return Err(Unread::TooMany);
                }
                Node::Text(text)
            }
            Event::SequenceEnd | Event::MappingEnd => match open.pop() {
                Some(Open::List(items)) => Node::List(items),
                Some(Open::Map(entries, None)) => Node::Map(entries),
                _ => return Err(Unread::Damaged),
            },
            _ => continue,
        };
        match open.last_mut() {
            None => documents.push(whole),
            Some(Open::List(items)) => items.push(whole),
            Some(Open::Map(entries, key)) => match (key.take(), whole) {
                (Some(key), value) => entries.push((key, value)),
                (None, Node::Text(text)) => *key = Some(text),
                (None, _) => return Err(Unread::Damaged),
            },
        }
    }
    Ok(documents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_kinds_of_file_give_the_same_tree() {
        let from_json = json(r#"{"a": {"b": ["1", 2]}, "c": true}"#).unwrap();
        let from_toml = toml("c = true\n[a]\nb = [\"1\", 2]\n").unwrap();
        let from_yaml = yaml("a:\n  b: ['1', 2]\nc: true\n").unwrap();
        for tree in [&from_json, &from_toml, &from_yaml[0]] {
            let b = tree.get("a").unwrap().list("b");
            assert_eq!(b[0].as_text(), Some("1"));
            assert_eq!(b[1].as_text(), Some("2"));
            assert_eq!(tree.text("c"), Some("true"));
            assert_eq!(tree.names("a").collect::<Vec<_>>(), ["b"]);
        }
    }

    #[test]
    fn things_inside_things_stop_at_a_limit() {
        let deep = |open: &str, close: &str| open.repeat(100_000) + &close.repeat(100_000);
        assert_eq!(json(&deep("[", "]")), Err(Unread::Damaged));
        assert_eq!(json(&deep("{\"a\":", "}")), Err(Unread::Damaged));
        assert_eq!(
            toml(&format!("a = {}", deep("[", "]"))),
            Err(Unread::Damaged)
        );
        assert_eq!(yaml(&deep("[", "]")), Err(Unread::Damaged));
        // Fewer than the YAML reader itself allows.
        let some = "[".repeat(DEEPEST + 1) + &"]".repeat(DEEPEST + 1);
        assert_eq!(yaml(&some), Err(Unread::Damaged));
        let steps: String = (0..500).map(|n| " ".repeat(n) + "a:\n").collect();
        assert_eq!(yaml(&steps), Err(Unread::Damaged));
    }

    /// None of these is TOML, which only its reader can say: it is not asked.
    #[test]
    fn a_toml_file_that_costs_too_much_is_refused_before_it_is_read() {
        for (piece, cost) in [
            (".", 20),
            ("[", 20),
            ("{", 20),
            ("=", 1),
            (",", 1),
            ("\n=", 2),
        ] {
            let most = MOST_COST / cost;
            assert_eq!(toml(&piece.repeat(most)), Err(Unread::TooMany), "{piece:?}");
            assert_eq!(
                toml(&piece.repeat(most - 2)),
                Err(Unread::Damaged),
                "{piece:?}"
            );
        }
        // What is inside a text or a comment is one piece.
        let quiet = format!("a = \"{0}\" # {0}\n", ".[{".repeat(MOST_COST / 3));
        assert!(toml(&quiet).is_ok());
    }

    #[test]
    fn more_values_than_any_lockfile_has_are_refused() {
        let many = "0,".repeat(MOST_VALUES);
        assert_eq!(json(&format!("[{many}0]")), Err(Unread::TooMany));
        assert_eq!(yaml(&"- 0\n".repeat(MOST_VALUES)), Err(Unread::TooMany));
    }

    #[test]
    fn a_yaml_file_that_repeats_itself_is_refused() {
        let bomb = "a: &a [x, x]\nb: &b [*a, *a]\nc: [*b, *b]\n";
        assert_eq!(yaml(bomb), Err(Unread::UnknownLayout));
    }
}
