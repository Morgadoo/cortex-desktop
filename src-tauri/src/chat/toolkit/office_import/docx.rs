//! A Word file (`.docx`) as a Documento's Markdown (design D4 of `office-import-templates`).
//!
//! The body is walked in order. Styles say which paragraphs are headings (by their built-in
//! name, "heading 1", since style ids are translated: "Título1") and which are lists, and
//! numbering says whether a list is bulleted or numbered and where it starts. Runs keep bold,
//! italic and strikethrough; links keep web and mail addresses; images stored in the file are
//! embedded. What Markdown has no place for (comments, notes, headers and footers) is counted
//! for the import report, and tracked changes are read as accepted.

use std::collections::{BTreeMap, HashMap};

use super::markdown::{self, Images, Lists, Marks, Piece};
use super::package::{Package, Rel};
use super::xml::Element;
use super::{Converted, ImportRefusal, Left, LeftKind};

/// A paragraph style, as far as the import needs it.
#[derive(Default, Clone)]
struct Style {
    name: String,
    based_on: Option<String>,
    outline: Option<u8>,
    num: Option<(String, u8)>,
    bold: Option<bool>,
    italic: Option<bool>,
}

/// One level of a list definition.
#[derive(Clone, Copy)]
struct Level {
    ordered: bool,
    start: u64,
}

/// A block of the document, before they are joined.
enum Block {
    Para(String),
    Item(String),
}

struct Doc<'p> {
    package: &'p Package,
    rels: BTreeMap<String, Rel>,
    styles: HashMap<String, Style>,
    /// `numId` → level → its kind and start.
    lists: HashMap<String, HashMap<u8, Level>>,
    lists_open: Lists,
    images: Images,
    left: Left,
}

/// Whether a toggle property (`w:b`, `w:i`…) is on: present, and not `0`, `false` or `off`.
fn on(e: &Element) -> bool {
    !matches!(e.attr("val"), Some("0" | "false" | "off"))
}

fn styles(package: &Package) -> Result<HashMap<String, Style>, ImportRefusal> {
    let mut out = HashMap::new();
    let Some(root) = package.xml("word/styles.xml")? else {
        return Ok(out);
    };
    for s in root.elements().filter(|e| e.name == "style") {
        let Some(id) = s.attr("styleId") else {
            continue;
        };
        let ppr = s.child("pPr");
        let rpr = s.child("rPr");
        out.insert(
            id.to_string(),
            Style {
                name: s
                    .child("name")
                    .and_then(|n| n.attr("val"))
                    .unwrap_or_default()
                    .to_ascii_lowercase(),
                based_on: s
                    .child("basedOn")
                    .and_then(|b| b.attr("val"))
                    .map(String::from),
                outline: ppr
                    .and_then(|p| p.child("outlineLvl"))
                    .and_then(|o| o.attr("val"))
                    .and_then(|v| v.parse().ok()),
                num: ppr.and_then(|p| p.child("numPr")).and_then(num_pr),
                bold: rpr.and_then(|r| r.child("b")).map(on),
                italic: rpr.and_then(|r| r.child("i")).map(on),
            },
        );
    }
    Ok(out)
}

/// A `w:numPr`'s list id and level; id 0 means "no list".
fn num_pr(e: &Element) -> Option<(String, u8)> {
    let id = e.child("numId")?.attr("val")?;
    let level = e
        .child("ilvl")
        .and_then(|l| l.attr("val"))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0u8);
    (id != "0").then(|| (id.to_string(), level.min(8)))
}

fn lists(package: &Package) -> Result<HashMap<String, HashMap<u8, Level>>, ImportRefusal> {
    let mut out = HashMap::new();
    let Some(root) = package.xml("word/numbering.xml")? else {
        return Ok(out);
    };
    let mut abstracts: HashMap<String, HashMap<u8, Level>> = HashMap::new();
    for a in root.elements().filter(|e| e.name == "abstractNum") {
        let Some(id) = a.attr("abstractNumId") else {
            continue;
        };
        let levels = a
            .elements()
            .filter(|e| e.name == "lvl")
            .filter_map(|l| {
                let ilvl: u8 = l.attr("ilvl")?.parse().ok()?;
                let format = l
                    .child("numFmt")
                    .and_then(|f| f.attr("val"))
                    .unwrap_or("bullet");
                let start = l
                    .child("start")
                    .and_then(|s| s.attr("val"))
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(1);
                Some((
                    ilvl,
                    Level {
                        ordered: !matches!(format, "bullet" | "none"),
                        start,
                    },
                ))
            })
            .collect();
        abstracts.insert(id.to_string(), levels);
    }
    for n in root.elements().filter(|e| e.name == "num") {
        let (Some(id), Some(abs)) = (
            n.attr("numId"),
            n.child("abstractNumId").and_then(|a| a.attr("val")),
        ) else {
            continue;
        };
        let mut levels = abstracts.get(abs).cloned().unwrap_or_default();
        for o in n.elements().filter(|e| e.name == "lvlOverride") {
            let start = o
                .child("startOverride")
                .and_then(|s| s.attr("val"))
                .and_then(|v| v.parse().ok());
            if let (Some(ilvl), Some(start)) = (o.attr("ilvl").and_then(|v| v.parse().ok()), start)
            {
                levels
                    .entry(ilvl)
                    .or_insert(Level {
                        ordered: true,
                        start,
                    })
                    .start = start;
            }
        }
        out.insert(id.to_string(), levels);
    }
    Ok(out)
}

impl Doc<'_> {
    /// A style and the ones it is based on, nearest first (at most ten: a loop ends there).
    fn chain(&self, id: Option<&str>) -> Vec<&Style> {
        let mut out = Vec::new();
        let mut next = id.map(String::from);
        while let Some(id) = next.take() {
            let Some(s) = self.styles.get(&id) else { break };
            out.push(s);
            if out.len() >= 10 {
                break;
            }
            next = s.based_on.clone();
        }
        out
    }

    /// A paragraph's heading level from its own outline level or its style's name.
    fn heading(&self, ppr: Option<&Element>, style: Option<&str>) -> Option<u8> {
        let own = ppr
            .and_then(|p| p.child("outlineLvl"))
            .and_then(|o| o.attr("val"))
            .and_then(|v| v.parse::<u8>().ok());
        let level = own.or_else(|| {
            self.chain(style).iter().find_map(|s| {
                if s.name == "title" {
                    return Some(0);
                }
                s.name
                    .strip_prefix("heading ")
                    .and_then(|n| n.parse::<u8>().ok())
                    .map(|n| n.saturating_sub(1))
                    .or(s.outline)
            })
        })?;
        // Level 9 is "body text" in Word.
        (level < 9).then(|| (level + 1).min(6))
    }

    fn quote(&self, style: Option<&str>) -> bool {
        self.chain(style)
            .iter()
            .any(|s| s.name == "quote" || s.name == "intense quote")
    }

    fn marks(&self, rpr: Option<&Element>) -> Marks {
        let style = rpr
            .and_then(|r| r.child("rStyle"))
            .and_then(|s| s.attr("val"));
        let chain = self.chain(style);
        let from_style = |f: fn(&Style) -> Option<bool>| chain.iter().find_map(|s| f(s));
        let own = |name: &str| rpr.and_then(|r| r.child(name)).map(on);
        Marks {
            bold: own("b").or_else(|| from_style(|s| s.bold)).unwrap_or(false),
            italic: own("i")
                .or_else(|| from_style(|s| s.italic))
                .unwrap_or(false),
            strike: own("strike").or_else(|| own("dstrike")).unwrap_or(false),
        }
    }

    /// The pieces of a paragraph, or of any container of runs inside one.
    fn pieces(&mut self, container: &Element, link: Option<&str>, out: &mut Vec<Piece>) {
        for e in container.elements() {
            match e.name.as_str() {
                "r" => self.run(e, link, out),
                "hyperlink" => {
                    let url = e
                        .rel_attr("id")
                        .and_then(|id| self.rels.get(id))
                        .filter(|r| r.external && markdown::linkable(&r.target))
                        .map(|r| r.target.clone());
                    self.pieces(e, url.as_deref().or(link), out);
                }
                "ins" | "moveTo" => {
                    self.left.add(LeftKind::TrackedChanges, 1);
                    self.pieces(e, link, out);
                }
                "del" | "moveFrom" => self.left.add(LeftKind::TrackedChanges, 1),
                "smartTag" | "customXml" | "fldSimple" | "sdtContent" | "sdt" => {
                    self.pieces(e, link, out)
                }
                _ => {}
            }
        }
    }

    fn run(&mut self, r: &Element, link: Option<&str>, out: &mut Vec<Piece>) {
        let marks = self.marks(r.child("rPr"));
        for e in r.elements() {
            let text = match e.name.as_str() {
                "t" => e.text(),
                "tab" => " ".into(),
                "noBreakHyphen" => "-".into(),
                "br" if e.attr("type") != Some("page") => {
                    out.push(Piece::Break);
                    continue;
                }
                "cr" => {
                    out.push(Piece::Break);
                    continue;
                }
                "drawing" | "pict" => {
                    self.picture(e, out);
                    continue;
                }
                "object" => {
                    self.left.add(LeftKind::Objects, 1);
                    continue;
                }
                _ => continue,
            };
            out.push(Piece::text(text, marks, link.map(String::from)));
        }
    }

    /// An image in a run: embedded when stored in the file, reported when linked or unusable.
    fn picture(&mut self, e: &Element, out: &mut Vec<Piece>) {
        if e.has("chart") || e.has("relIds") {
            self.left.add(LeftKind::Objects, 1);
            return;
        }
        let alt = e
            .all("docPr")
            .next()
            .and_then(|d| d.attr("descr").or_else(|| d.attr("title")))
            .unwrap_or_default()
            .to_string();
        let blips = e.all("blip").chain(e.all("imagedata"));
        for b in blips {
            let rel = b
                .rel_attr("embed")
                .or_else(|| b.rel_attr("id"))
                .or_else(|| b.rel_attr("link"))
                .and_then(|id| self.rels.get(id));
            let Some(rel) = rel else { continue };
            if rel.external {
                self.left.add(LeftKind::LinkedImages, 1);
                continue;
            }
            match self
                .package
                .bytes(&rel.target)
                .and_then(|b| self.images.embed(b))
            {
                Some(url) => out.push(Piece::Image {
                    alt: alt.clone(),
                    url,
                }),
                None if self.package.has(&rel.target) => {}
                None => self.images.skipped += 1,
            }
            return;
        }
    }

    fn paragraph(&mut self, p: &Element) -> Option<Block> {
        let ppr = p.child("pPr");
        let style = ppr
            .and_then(|e| e.child("pStyle"))
            .and_then(|s| s.attr("val"))
            .map(String::from);
        let mut pieces = Vec::new();
        self.pieces(p, None, &mut pieces);
        let text = markdown::inline(&pieces, false);
        let num = ppr
            .and_then(|e| e.child("numPr"))
            .map(num_pr)
            .unwrap_or_else(|| {
                self.chain(style.as_deref())
                    .iter()
                    .find_map(|s| s.num.clone())
            });
        if let Some(level) = self.heading(ppr, style.as_deref()) {
            self.lists_open.close();
            let text = text.replace("\\\n", " ");
            return (!text.trim().is_empty())
                .then(|| Block::Para(format!("{} {}", "#".repeat(level.into()), text.trim())));
        }
        if let Some((id, level)) = num {
            return Some(Block::Item(self.item(&id, level, &text)));
        }
        self.lists_open.close();
        if text.trim().is_empty() {
            return None;
        }
        let lines: Vec<String> = text.lines().map(markdown::escape_line_start).collect();
        let body = lines.join("\n");
        Some(Block::Para(if self.quote(style.as_deref()) {
            body.lines()
                .map(|l| format!("> {l}"))
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            body
        }))
    }

    /// A list item at `level` of list `id`.
    fn item(&mut self, id: &str, level: u8, text: &str) -> String {
        let ordered = self
            .lists
            .get(id)
            .and_then(|l| l.get(&level))
            .filter(|l| l.ordered)
            .map(|l| l.start);
        self.lists_open.item(id, level.into(), ordered, text)
    }

    fn table(&mut self, tbl: &Element) -> Block {
        self.lists_open.close();
        let rows: Vec<Vec<String>> = tbl
            .elements()
            .filter(|e| e.name == "tr")
            .enumerate()
            .map(|(i, tr)| {
                tr.elements()
                    .filter(|e| e.name == "tc")
                    .map(|tc| self.cell(tc, i == 0))
                    .collect()
            })
            .collect();
        Block::Para(markdown::table(&rows))
    }

    /// A cell's paragraphs on one line, joined with `<br>`; a nested table gives its text. A
    /// header cell drops bold, which Markdown's header row already shows.
    fn cell(&mut self, tc: &Element, header: bool) -> String {
        let mut lines = Vec::new();
        for p in tc.all("p") {
            let mut pieces = Vec::new();
            self.pieces(p, None, &mut pieces);
            if header {
                for piece in &mut pieces {
                    if let Piece::Text { marks, .. } = piece {
                        marks.bold = false;
                    }
                }
            }
            let text = markdown::inline(&pieces, true);
            if !text.trim().is_empty() {
                lines.push(text.trim().to_string());
            }
        }
        lines.join("<br>")
    }

    fn body(&mut self, container: &Element, out: &mut Vec<Block>) {
        for e in container.elements() {
            match e.name.as_str() {
                "p" => out.extend(self.paragraph(e)),
                "tbl" => out.push(self.table(e)),
                "sdt" | "sdtContent" | "customXml" | "ins" => self.body(e, out),
                _ => {}
            }
        }
    }
}

/// Blocks joined: list items of one list on consecutive lines, other blocks apart.
fn join(blocks: &[Block]) -> String {
    let mut out = String::new();
    for (i, b) in blocks.iter().enumerate() {
        let (text, item) = match b {
            Block::Para(t) => (t, false),
            Block::Item(t) => (t, true),
        };
        if i > 0 {
            let tight = item && matches!(blocks[i - 1], Block::Item(_));
            out.push_str(if tight { "\n" } else { "\n\n" });
        }
        out.push_str(text);
    }
    out.push('\n');
    out
}

/// What a part beside the body holds that the import leaves out.
fn count_left(package: &Package, left: &mut Left) -> Result<(), ImportRefusal> {
    if let Some(c) = package.xml("word/comments.xml")? {
        left.add(LeftKind::Comments, c.all("comment").count() as u32);
    }
    for part in ["word/footnotes.xml", "word/endnotes.xml"] {
        if let Some(n) = package.xml(part)? {
            // Word keeps two separator notes with no text in every file.
            let real = n
                .elements()
                .filter(|e| e.attr("type").is_none_or(|t| t == "normal"))
                .count();
            left.add(LeftKind::Footnotes, real as u32);
        }
    }
    let names: Vec<String> = package
        .names()
        .filter(|n| {
            let file = n.rsplit('/').next().unwrap_or_default();
            n.starts_with("word/") && (file.starts_with("header") || file.starts_with("footer"))
        })
        .map(String::from)
        .collect();
    for name in names {
        if package
            .xml(&name)?
            .is_some_and(|h| !h.t_text().trim().is_empty())
        {
            left.add(LeftKind::HeadersFooters, 1);
            break;
        }
    }
    Ok(())
}

/// The Word file in `package` as Markdown, with what it left out.
pub(super) fn convert(package: &Package) -> Result<Converted, ImportRefusal> {
    let main = package
        .rels("")?
        .into_values()
        .find(|r| r.kind == "officeDocument" && !r.external)
        .map(|r| r.target)
        .unwrap_or_else(|| "word/document.xml".into());
    let root = package.xml(&main)?.ok_or(ImportRefusal::Damaged)?;
    let body = root.child("body").ok_or(ImportRefusal::Damaged)?;
    let mut doc = Doc {
        package,
        rels: package.rels(&main)?,
        styles: styles(package)?,
        lists: lists(package)?,
        lists_open: Lists::default(),
        images: Images::default(),
        left: Left::default(),
    };
    let mut blocks = Vec::new();
    doc.body(body, &mut blocks);
    count_left(package, &mut doc.left)?;
    let mut left = doc.left;
    left.add(LeftKind::Images, doc.images.skipped);
    Ok(Converted {
        content: join(&blocks),
        title: None,
        left,
    })
}

#[cfg(test)]
#[path = "docx_tests.rs"]
pub(super) mod tests;
