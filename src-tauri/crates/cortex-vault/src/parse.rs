//! Index source spans without rendering Markdown or serialising YAML back to disk.
use percent_encoding::percent_decode_str;
use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeSet, ops::Range};

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Note {
    pub frontmatter: Option<Range<usize>>,
    pub properties: indexmap::IndexMap<String, Value>,
    pub aliases: Vec<String>,
    pub tags: BTreeSet<String>,
    pub headings: Vec<Span>,
    pub blocks: Vec<Span>,
    pub callouts: Vec<Span>,
    pub links: Vec<Link>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Span {
    pub text: String,
    pub range: Range<usize>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Link {
    pub wiki: bool,
    pub embed: bool,
    pub target: String,
    pub fragment: Option<String>,
    pub alias: Option<String>,
    pub range: Range<usize>,
}

fn strings(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        Value::String(s) => vec![s.clone()],
        _ => vec![],
    }
}

impl Note {
    fn tag(&mut self, tag: &str) {
        let tag = tag.trim_start_matches('#');
        if tag.chars().all(tag_char) && tag.chars().any(|c| !c.is_numeric()) {
            self.tags.insert(tag.to_lowercase());
        }
    }

    fn metadata(&mut self, source: &str, start: usize) -> usize {
        let mut lines = source[start..].split_inclusive('\n');
        let Some(first) = lines.next().filter(|l| l.trim_end() == "---") else {
            return start;
        };
        let body = start + first.len();
        let mut end = body;
        for line in lines {
            if line.trim_end() == "---" {
                self.frontmatter = Some(start..end + line.len());
                self.properties = serde_saphyr::from_str(&source[body..end]).unwrap_or_default();
                self.aliases = self
                    .properties
                    .get("aliases")
                    .map(strings)
                    .unwrap_or_default();
                for tag in self.properties.get("tags").map(strings).unwrap_or_default() {
                    for part in tag.split([',', ' ']) {
                        self.tag(part);
                    }
                }
                return end + line.len();
            }
            end += line.len();
        }
        start
    }

    fn inline(&mut self, source: &str, range: Range<usize>) {
        let text = &source[range.clone()];
        for (i, _) in text.match_indices('#') {
            if source[..range.start + i]
                .chars()
                .next_back()
                .is_some_and(|c| tag_char(c) || c == '\\' || c == '#')
            {
                continue;
            }
            self.tag(
                text[i + 1..]
                    .split(|c| !tag_char(c))
                    .next()
                    .unwrap_or_default(),
            );
        }
        if let Some((before, id)) = text.trim_end().rsplit_once('^') {
            let start = range.start + before.len();
            if (start == 0 || source[..start].ends_with(char::is_whitespace))
                && !id.is_empty()
                && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                && source[range.end..]
                    .split('\n')
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .is_empty()
            {
                self.blocks.push(Span {
                    text: id.into(),
                    range: start..start + 1 + id.len(),
                });
            }
        }
    }
}

fn tag_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '/')
}

fn link(raw: &str, dest: &str, wiki: bool, embed: bool, range: Range<usize>) -> Option<Link> {
    if dest.contains(':') || dest.starts_with("//") {
        return None;
    }
    let decode = |s: &str| {
        if wiki {
            s.to_owned()
        } else {
            percent_decode_str(s).decode_utf8_lossy().into_owned()
        }
    };
    let mut parts = dest.trim().splitn(2, '#');
    let target = decode(parts.next()?);
    let alias = if wiki {
        raw.strip_suffix("]]")?
            .split_once('|')
            .map(|(_, a)| a.to_owned())
    } else {
        raw.trim_start_matches('!')
            .strip_prefix('[')?
            .split_once(']')
            .map(|(a, _)| a.to_owned())
    };
    Some(Link {
        wiki,
        embed,
        target,
        fragment: parts.next().map(decode),
        alias,
        range,
    })
}

pub fn parse(source: &str) -> Note {
    parse_with_text(source, |_, _| {})
}

fn parse_with_text(source: &str, mut prose: impl FnMut(&str, usize)) -> Note {
    let mut note = Note::default();
    let offset = note.metadata(source, usize::from(source.starts_with('\u{feff}')) * 3);
    let options = Options::ENABLE_WIKILINKS
        | Options::ENABLE_TABLES
        | Options::ENABLE_MATH
        | Options::ENABLE_FOOTNOTES;
    let mut skip = 0;
    let mut heading = None;
    for (event, span) in Parser::new_ext(&source[offset..], options).into_offset_iter() {
        let range = offset + span.start..offset + span.end;
        let raw = &source[range.clone()];
        match event {
            Event::Start(Tag::CodeBlock(_)) => skip += 1,
            Event::Start(
                Tag::Link {
                    link_type,
                    dest_url,
                    ..
                }
                | Tag::Image {
                    link_type,
                    dest_url,
                    ..
                },
            ) => {
                if let Some(l) = link(
                    raw,
                    &dest_url,
                    matches!(link_type, LinkType::WikiLink { .. }),
                    raw.starts_with('!'),
                    range,
                ) {
                    note.links.push(l);
                }
                skip += 1;
            }
            Event::End(TagEnd::Link | TagEnd::Image | TagEnd::CodeBlock) => skip -= 1,
            Event::Start(Tag::Heading { .. }) => {
                heading = Some(Span {
                    text: String::new(),
                    range,
                })
            }
            Event::End(TagEnd::Heading(_)) => note.headings.extend(heading.take()),
            Event::Start(Tag::BlockQuote(_)) => {
                if let Some((kind, _)) = raw
                    .trim_start_matches('>')
                    .trim_start()
                    .strip_prefix("[!")
                    .and_then(|s| s.split_once(']'))
                {
                    note.callouts.push(Span {
                        text: kind.into(),
                        range,
                    });
                }
            }
            Event::Text(ref text) | Event::Code(ref text) => {
                if let Some(h) = &mut heading {
                    h.text.push_str(text);
                }
                if skip == 0 && matches!(event, Event::Text(_)) {
                    prose(text, range.start);
                    note.inline(source, range);
                }
            }
            _ => {}
        }
    }
    note
}

impl super::Vault {
    /// One result per kind and source line. Markdown links, code and metadata
    /// are excluded from the prose search, including link display labels.
    pub fn mentions(&self, path: &str) -> std::io::Result<Vec<(String, u32, bool)>> {
        let target = self
            .files()
            .get(path)
            .and_then(|e| e.note.as_ref())
            .ok_or_else(super::invalid)?;
        let title = path
            .rsplit('/')
            .next()
            .and_then(|s| s.get(..s.len().saturating_sub(3)))
            .ok_or_else(super::invalid)?;
        let names = std::iter::once(title)
            .chain(target.aliases.iter().map(String::as_str))
            .filter(|s| !s.trim().is_empty())
            .map(regex::escape)
            .collect::<Vec<_>>()
            .join("|");
        let pattern = regex::Regex::new(&format!(r"(?i)(?:^|\W)(?:{names})(?:$|\W)"))
            .map_err(super::io::Error::other)?;
        let mut results = Vec::new();
        for (from, entry) in self.files() {
            if from == path || entry.note.is_none() {
                continue;
            }
            let Ok(snapshot) = self.read(from) else {
                continue;
            };
            let text = &snapshot.text;
            let starts: Vec<_> = text.match_indices('\n').map(|(i, _)| i).collect();
            let line = |pos| (starts.partition_point(|&i| i < pos) + 1) as u32;
            let mut hits = BTreeSet::new();
            let note = parse_with_text(text, |word, pos| {
                if pattern.is_match(word) {
                    hits.insert((line(pos), false));
                }
            });
            for link in note.links {
                if self.resolve(from, &link) == super::Resolution::Found(path) {
                    hits.insert((line(link.range.start), true));
                }
            }
            results.extend(
                hits.into_iter()
                    .map(|(n, linked)| (from.clone(), n, linked)),
            );
        }
        Ok(results)
    }
}
