//! A small element tree for one XML part of an Office file, read with `quick-xml`.
//!
//! The parts are untrusted, so the tree refuses what an Office file never needs: a document
//! type declaration (the only way to declare an entity, and so to expand one into gigabytes or
//! point one at a file or an address), and trees deeper or larger than the limits below. Only
//! the five predefined entities and numeric character references are resolved. Elements are
//! named by their local name (`w:p` is `p`), which is unique enough within one OOXML part;
//! attributes keep their prefix (`r:id`), since `id` and `r:id` mean different things.

use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};

use super::ImportRefusal;

/// Nesting deeper than this is not a document.
const MAX_DEPTH: usize = 256;
/// Elements in one part at most: a very long document has a few hundred thousand.
const MAX_ELEMENTS: usize = 1_000_000;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Node {
    Element(Element),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Element {
    /// The local name: `p` for `w:p`.
    pub name: String,
    /// Attributes with their prefix: `w:val`, `r:id`, `Id`.
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

impl Element {
    /// The attribute `key`. A key without a prefix also matches a prefixed one (`val` finds
    /// `w:val`); a key with a prefix (`r:id`) matches only itself.
    pub(super) fn attr(&self, key: &str) -> Option<&str> {
        let exact = self.attrs.iter().find(|(k, _)| k == key);
        exact
            .or_else(|| {
                (!key.contains(':')).then(|| {
                    self.attrs
                        .iter()
                        .find(|(k, _)| k.rsplit_once(':').is_some_and(|(_, local)| local == key))
                })?
            })
            .map(|(_, v)| v.as_str())
    }

    /// A relationship attribute (`r:id`, `r:embed`, `r:link`) whatever its prefix is named.
    pub(super) fn rel_attr(&self, local: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| {
                k.rsplit_once(':').is_some_and(|(prefix, l)| {
                    l == local && !matches!(prefix, "w" | "a" | "p" | "wp" | "pic")
                })
            })
            .map(|(_, v)| v.as_str())
    }

    /// The child elements, in order.
    pub(super) fn elements(&self) -> impl DoubleEndedIterator<Item = &Element> {
        self.children.iter().filter_map(|n| match n {
            Node::Element(e) => Some(e),
            Node::Text(_) => None,
        })
    }

    /// The first child element named `name`.
    pub(super) fn child(&self, name: &str) -> Option<&Element> {
        self.elements().find(|e| e.name == name)
    }

    /// Every element named `name` below this one, in document order (this one included).
    pub(super) fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> + 'a {
        let mut stack = vec![self];
        std::iter::from_fn(move || {
            while let Some(e) = stack.pop() {
                stack.extend(e.elements().rev());
                if e.name == name {
                    return Some(e);
                }
            }
            None
        })
    }

    /// Whether an element named `name` is anywhere below this one.
    pub(super) fn has(&self, name: &str) -> bool {
        self.all(name).next().is_some()
    }

    /// The text of every `t` element below this one (`w:t`, `a:t`), joined.
    pub(super) fn t_text(&self) -> String {
        self.all("t").map(Element::text).collect()
    }

    /// This element's own text nodes, joined.
    pub(super) fn text(&self) -> String {
        self.children
            .iter()
            .filter_map(|n| match n {
                Node::Text(t) => Some(t.as_str()),
                Node::Element(_) => None,
            })
            .collect()
    }
}

/// A predefined entity's text; others are not resolved (there is no DTD to define them).
fn predefined(name: &str) -> Option<&'static str> {
    match name {
        "amp" => Some("&"),
        "lt" => Some("<"),
        "gt" => Some(">"),
        "quot" => Some("\""),
        "apos" => Some("'"),
        _ => None,
    }
}

/// Parses a part into its root element, refusing a DOCTYPE and trees past the limits.
pub(super) fn parse(bytes: &[u8]) -> Result<Element, ImportRefusal> {
    let text = std::str::from_utf8(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes))
        .map_err(|_| ImportRefusal::Damaged)?;
    let mut reader = Reader::from_str(text);
    let mut stack: Vec<Element> = vec![Element::default()];
    let mut count = 0usize;
    let push_text = |stack: &mut Vec<Element>, s: &str| {
        if s.is_empty() {
            return;
        }
        let top = stack.last_mut().expect("the root stays");
        match top.children.last_mut() {
            Some(Node::Text(t)) => t.push_str(s),
            _ => top.children.push(Node::Text(s.to_string())),
        }
    };
    loop {
        match reader.read_event().map_err(|_| ImportRefusal::Damaged)? {
            Event::DocType(_) => return Err(ImportRefusal::Unsafe),
            ev @ (Event::Start(_) | Event::Empty(_)) => {
                if stack.len() > MAX_DEPTH {
                    return Err(ImportRefusal::Unsafe);
                }
                count += 1;
                if count > MAX_ELEMENTS {
                    return Err(ImportRefusal::TooLarge);
                }
                let (e, empty) = match ev {
                    Event::Start(e) => (e, false),
                    Event::Empty(e) => (e, true),
                    _ => unreachable!("matched above"),
                };
                let mut el = Element {
                    name: e.local_name().as_ref().to_string(),
                    ..Element::default()
                };
                for a in e.attributes().flatten() {
                    if let Ok(v) = a.normalized_value(XmlVersion::Implicit1_0) {
                        el.attrs.push((a.key.as_ref().to_string(), v.into_owned()));
                    }
                }
                if empty {
                    let top = stack.last_mut().expect("the root stays");
                    top.children.push(Node::Element(el));
                } else {
                    stack.push(el);
                }
            }
            Event::End(_) => {
                if stack.len() < 2 {
                    return Err(ImportRefusal::Damaged);
                }
                let done = stack.pop().expect("checked");
                stack
                    .last_mut()
                    .expect("the root stays")
                    .children
                    .push(Node::Element(done));
            }
            Event::Text(t) => push_text(&mut stack, &t.xml10_content()),
            Event::CData(c) => push_text(&mut stack, &c),
            Event::GeneralRef(r) => {
                let resolved = if r.is_char_ref() {
                    r.resolve_char_ref().ok().flatten().map(String::from)
                } else {
                    predefined(&r).map(String::from)
                };
                if let Some(s) = resolved {
                    push_text(&mut stack, &s);
                }
            }
            Event::Eof => break,
            Event::Decl(_) | Event::PI(_) | Event::Comment(_) => {}
        }
    }
    if stack.len() != 1 {
        return Err(ImportRefusal::Damaged);
    }
    let root = stack.pop().expect("one left");
    root.children
        .into_iter()
        .find_map(|n| match n {
            Node::Element(e) => Some(e),
            Node::Text(_) => None,
        })
        .ok_or(ImportRefusal::Damaged)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_reads_into_elements_text_and_attributes() {
        let root = parse(
            br#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="w" xmlns:r="r"><w:body><w:p><w:r><w:t xml:space="preserve">Tom &amp; Ana &#x2014; </w:t><w:t>&lt;ok&gt;</w:t></w:r><w:hyperlink r:id="rId3"/><w:pStyle w:val="Heading1"/></w:p></w:body></w:document>"#,
        )
        .unwrap();
        assert_eq!(root.name, "document");
        let p = root.all("p").next().unwrap();
        assert_eq!(p.t_text(), "Tom & Ana \u{2014} <ok>");
        assert_eq!(p.child("pStyle").unwrap().attr("val"), Some("Heading1"));
        let link = p.child("hyperlink").unwrap();
        assert_eq!(link.rel_attr("id"), Some("rId3"));
        assert_eq!(link.attr("r:id"), Some("rId3"));
        assert_eq!(link.attr("w:id"), None);
        assert!(root.has("pStyle") && !root.has("tbl"));
    }

    #[test]
    fn a_doctype_is_refused() {
        let xxe = br#"<?xml version="1.0"?>
<!DOCTYPE d [<!ENTITY x SYSTEM "file:///etc/passwd">]>
<d>&x;</d>"#;
        assert!(matches!(parse(xxe), Err(ImportRefusal::Unsafe)));
        let laughs =
            br#"<!DOCTYPE l [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;">]><l>&b;</l>"#;
        assert!(matches!(parse(laughs), Err(ImportRefusal::Unsafe)));
    }

    #[test]
    fn an_unknown_entity_is_not_resolved() {
        let root = parse(b"<d>a&nbsp;b</d>").unwrap();
        assert_eq!(root.text(), "ab");
    }

    #[test]
    fn deep_or_broken_trees_are_refused() {
        let deep = format!(
            "{}{}",
            "<a>".repeat(MAX_DEPTH + 2),
            "</a>".repeat(MAX_DEPTH + 2)
        );
        assert!(matches!(parse(deep.as_bytes()), Err(ImportRefusal::Unsafe)));
        assert!(matches!(parse(b"<a><b></a>"), Err(ImportRefusal::Damaged)));
        assert!(matches!(parse(b"\xff\xfe<"), Err(ImportRefusal::Damaged)));
    }
}
