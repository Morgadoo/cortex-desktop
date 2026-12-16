//! A PowerPoint file (`.pptx`) as an Apresentação's Marp Markdown (design D5 of
//! `office-import-templates`): the format of R2.16, one slide per slide, in the order the
//! presentation lists them (not the order of the part names).
//!
//! On each slide the title placeholder becomes the heading (`#` on a title slide, `##`
//! otherwise), text shapes become paragraphs and lists (a body placeholder is bulleted unless
//! told not to be; a plain text box only when it says so), tables become Markdown tables,
//! pictures stored in the file are embedded, and speaker notes become an HTML comment, which
//! Marp reads as notes and the panel does not show. Layouts, themes, positions and animations
//! are not carried over.

use std::collections::BTreeMap;

use super::markdown::{self, Images, Lists, Marks, Piece};
use super::package::{Package, Rel};
use super::xml::Element;
use super::{Converted, ImportRefusal, Left, LeftKind};

/// Slides imported at most; the rest are reported.
const MAX_SLIDES: usize = 500;

struct Slide<'p> {
    package: &'p Package,
    rels: BTreeMap<String, Rel>,
    title: Option<(String, bool)>,
    blocks: Vec<String>,
    lists: Lists,
    /// A name for this slide's lists, so numbering restarts per shape.
    shape: usize,
}

/// A placeholder's type: `title`, `ctrTitle`, `subTitle`, `body`… (`body` when it has only an
/// index), or `None` for a shape that is no placeholder.
fn placeholder(nv: Option<&Element>) -> Option<String> {
    let ph = nv?.child("nvPr")?.child("ph")?;
    Some(ph.attr("type").unwrap_or("body").to_string())
}

fn marks(rpr: Option<&Element>) -> Marks {
    let flag = |name: &str| {
        rpr.and_then(|r| r.attr(name))
            .is_some_and(|v| v == "1" || v == "true")
    };
    Marks {
        bold: flag("b"),
        italic: flag("i"),
        strike: rpr
            .and_then(|r| r.attr("strike"))
            .is_some_and(|s| s != "noStrike"),
    }
}

impl Slide<'_> {
    fn link(&self, rpr: Option<&Element>) -> Option<String> {
        let id = rpr?.child("hlinkClick")?.rel_attr("id")?;
        self.rels
            .get(id)
            .filter(|r| r.external && markdown::linkable(&r.target))
            .map(|r| r.target.clone())
    }

    /// A paragraph's runs as pieces.
    fn pieces(&self, p: &Element) -> Vec<Piece> {
        let mut out = Vec::new();
        for e in p.elements() {
            match e.name.as_str() {
                "r" | "fld" => {
                    let rpr = e.child("rPr");
                    let text = e.child("t").map(Element::text).unwrap_or_default();
                    out.push(Piece::text(text, marks(rpr), self.link(rpr)));
                }
                "br" => out.push(Piece::Break),
                _ => {}
            }
        }
        out
    }

    /// The text of a shape: its paragraphs, bulleted when `bulleted` or when a paragraph asks.
    fn text_body(&mut self, body: &Element, bulleted: bool) {
        self.shape += 1;
        let list = self.shape.to_string();
        self.lists.close();
        // Whether the last block is this shape's list, which the next item joins.
        let mut in_list = false;
        for p in body.elements().filter(|e| e.name == "p") {
            let text = markdown::inline(&self.pieces(p), false);
            if text.trim().is_empty() {
                continue;
            }
            let ppr = p.child("pPr");
            let level: usize = ppr
                .and_then(|e| e.attr("lvl"))
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            let number = ppr.and_then(|e| e.child("buAutoNum"));
            let bullet = !ppr.is_some_and(|e| e.has("buNone"))
                && (bulleted || number.is_some() || ppr.is_some_and(|e| e.has("buChar")));
            if bullet {
                let start =
                    number.map(|n| n.attr("startAt").and_then(|v| v.parse().ok()).unwrap_or(1));
                let item = self.lists.item(&list, level, start, text.trim());
                // Items of one list stay on consecutive lines.
                match self.blocks.last_mut() {
                    Some(last) if in_list => {
                        last.push('\n');
                        last.push_str(&item);
                    }
                    _ => self.blocks.push(item),
                }
                in_list = true;
            } else {
                in_list = false;
                self.lists.close();
                let lines: Vec<String> = text
                    .trim()
                    .lines()
                    .map(markdown::escape_line_start)
                    .collect();
                self.blocks.push(lines.join("\n"));
            }
        }
        self.lists.close();
    }

    fn shape(&mut self, sp: &Element) {
        let kind = placeholder(sp.child("nvSpPr"));
        let Some(body) = sp.child("txBody") else {
            return;
        };
        match kind.as_deref() {
            Some(t @ ("title" | "ctrTitle")) if self.title.is_none() => {
                let text = body
                    .elements()
                    .filter(|e| e.name == "p")
                    .map(|p| markdown::inline(&self.pieces(p), false).replace("\\\n", " "))
                    .filter(|t| !t.trim().is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                if !text.trim().is_empty() {
                    self.title = Some((text.trim().to_string(), t == "ctrTitle"));
                }
            }
            Some("dt" | "ftr" | "sldNum" | "hdr") => {}
            Some("body" | "obj") => self.text_body(body, true),
            _ => self.text_body(body, false),
        }
    }

    fn picture(&mut self, pic: &Element, images: &mut Images, left: &mut Left) {
        let nv = pic.child("nvPicPr");
        if nv.and_then(|n| n.child("nvPr")).is_some_and(|n| {
            n.has("videoFile") || n.has("audioFile") || n.has("media") || n.has("quickTimeFile")
        }) {
            left.add(LeftKind::Objects, 1);
            return;
        }
        let alt = nv
            .and_then(|n| n.child("cNvPr"))
            .and_then(|c| c.attr("descr"))
            .unwrap_or_default()
            .to_string();
        let Some(blip) = pic.all("blip").next() else {
            return;
        };
        let rel = blip
            .rel_attr("embed")
            .or_else(|| blip.rel_attr("link"))
            .and_then(|id| self.rels.get(id));
        match rel {
            Some(r) if r.external => left.add(LeftKind::LinkedImages, 1),
            Some(r) => match self.package.bytes(&r.target) {
                Some(bytes) => {
                    if let Some(url) = images.embed(bytes) {
                        self.blocks
                            .push(markdown::inline(&[Piece::Image { alt, url }], false));
                    }
                }
                None => images.skipped += 1,
            },
            None => {}
        }
    }

    fn frame(&mut self, frame: &Element, left: &mut Left) {
        let Some(tbl) = frame.all("tbl").next() else {
            // A chart, a diagram or an embedded object.
            left.add(LeftKind::Objects, 1);
            return;
        };
        let rows: Vec<Vec<String>> = tbl
            .elements()
            .filter(|e| e.name == "tr")
            .map(|tr| {
                tr.elements()
                    .filter(|e| e.name == "tc")
                    .map(|tc| {
                        tc.all("p")
                            .map(|p| markdown::inline(&self.pieces(p), true).trim().to_string())
                            .filter(|t| !t.is_empty())
                            .collect::<Vec<_>>()
                            .join("<br>")
                    })
                    .collect()
            })
            .collect();
        self.blocks.push(markdown::table(&rows));
    }

    /// The shapes of a tree, in order; groups and alternate content are walked.
    fn tree(&mut self, tree: &Element, images: &mut Images, left: &mut Left) {
        for e in tree.elements() {
            match e.name.as_str() {
                "sp" => self.shape(e),
                "grpSp" => self.tree(e, images, left),
                "pic" => self.picture(e, images, left),
                "graphicFrame" => self.frame(e, left),
                "AlternateContent" => {
                    if let Some(f) = e.child("Fallback").or_else(|| e.child("Choice")) {
                        self.tree(f, images, left);
                    }
                }
                _ => {}
            }
        }
    }
}

/// A slide's speaker notes, as plain text.
fn notes(package: &Package, rels: &BTreeMap<String, Rel>) -> Result<String, ImportRefusal> {
    let Some(rel) = rels
        .values()
        .find(|r| r.kind == "notesSlide" && !r.external)
    else {
        return Ok(String::new());
    };
    let Some(root) = package.xml(&rel.target)? else {
        return Ok(String::new());
    };
    let text = root
        .all("sp")
        .filter(|sp| placeholder(sp.child("nvSpPr")).as_deref() == Some("body"))
        .flat_map(|sp| sp.all("p"))
        .map(|p| p.t_text())
        .filter(|t| !t.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    // An HTML comment ends at `-->`.
    Ok(text.replace("--", "- -"))
}

/// The slide parts in the presentation's order.
fn slide_parts(package: &Package) -> Result<Vec<String>, ImportRefusal> {
    let main = package
        .rels("")?
        .into_values()
        .find(|r| r.kind == "officeDocument" && !r.external)
        .map(|r| r.target)
        .unwrap_or_else(|| "ppt/presentation.xml".into());
    let root = package.xml(&main)?.ok_or(ImportRefusal::Damaged)?;
    let rels = package.rels(&main)?;
    Ok(root
        .child("sldIdLst")
        .into_iter()
        .flat_map(|l| l.elements())
        .filter_map(|s| s.rel_attr("id"))
        .filter_map(|id| rels.get(id))
        .filter(|r| !r.external && r.kind == "slide")
        .map(|r| r.target.clone())
        .collect())
}

/// The PowerPoint file in `package` as Marp Markdown, with what it left out.
pub(super) fn convert(package: &Package) -> Result<Converted, ImportRefusal> {
    let parts = slide_parts(package)?;
    let mut left = Left::default();
    if parts.len() > MAX_SLIDES {
        left.add(LeftKind::Truncated, (parts.len() - MAX_SLIDES) as u32);
    }
    let mut images = Images::default();
    let mut slides = Vec::new();
    let mut first_title = None;
    for part in parts.iter().take(MAX_SLIDES) {
        let Some(root) = package.xml(part)? else {
            continue;
        };
        let rels = package.rels(part)?;
        let notes = notes(package, &rels)?;
        let mut slide = Slide {
            package,
            rels,
            title: None,
            blocks: Vec::new(),
            lists: Lists::default(),
            shape: 0,
        };
        if let Some(tree) = root.child("cSld").and_then(|c| c.child("spTree")) {
            slide.tree(tree, &mut images, &mut left);
        }
        let mut out: Vec<String> = Vec::new();
        if let Some((title, cover)) = &slide.title {
            first_title.get_or_insert_with(|| title.clone());
            out.push(format!("{} {title}", if *cover { "#" } else { "##" }));
        }
        out.append(&mut slide.blocks);
        if !notes.trim().is_empty() {
            out.push(format!("<!--\n{}\n-->", notes.trim()));
        }
        slides.push(out.join("\n\n"));
    }
    left.add(LeftKind::Images, images.skipped);
    if slides.is_empty() {
        slides.push(String::new());
    }
    Ok(Converted {
        content: format!("---\nmarp: true\n---\n\n{}\n", slides.join("\n\n---\n\n")),
        title: first_title.map(|t| t.replace(['*', '\\', '~'], "")),
        left,
    })
}

#[cfg(test)]
#[path = "pptx_tests.rs"]
pub(super) mod tests;
