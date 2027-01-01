//! A document's Markdown as a small tree of blocks, the one reading both writers (Word and PDF)
//! walk, so a structure one export keeps the other keeps too (design D2 of `document-export`).
//!
//! Raw HTML is kept as its text: the Markdown is often model output, and an export must not
//! interpret markup the window would have sanitised.

use std::io::Cursor;

use base64::Engine as _;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

/// How a run of text is marked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Style {
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub strike: bool,
}

/// Text with one style, and the address it links to.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Span {
    pub text: String,
    pub style: Style,
    pub link: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Inline {
    Text(Span),
    /// A hard line break inside a paragraph.
    Break,
    Image {
        alt: String,
        url: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Block {
    /// Level 1 to 6.
    Heading(u8, Vec<Inline>),
    Paragraph(Vec<Inline>),
    Quote(Vec<Block>),
    /// `start` is the first number of a numbered list, `None` for bullets. Each item is blocks,
    /// so an item holds paragraphs and nested lists.
    List {
        start: Option<u64>,
        items: Vec<Vec<Block>>,
    },
    Code(String),
    /// The header row and the body rows; each cell is inline text.
    Table {
        head: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
    Rule,
}

/// Reads CommonMark with tables, strikethrough and task lists.
pub(super) fn parse(markdown: &str) -> Vec<Block> {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut builder = Builder::default();
    for (event, at) in Parser::new_ext(markdown, options).into_offset_iter() {
        // Only `~~` strikes text through; one `~` stands for itself, as in the window (`strike.ts`).
        let strike = matches!(
            event,
            Event::Start(Tag::Strikethrough) | Event::End(TagEnd::Strikethrough)
        );
        builder.event(match strike && !markdown[at].starts_with("~~") {
            true => Event::Text("~".into()),
            false => event,
        });
    }
    builder.finish()
}

/// The plain text of some inlines, for tests.
#[cfg(test)]
pub(super) fn plain(inlines: &[Inline]) -> String {
    inlines
        .iter()
        .map(|i| match i {
            Inline::Text(s) => s.text.as_str(),
            Inline::Break => " ",
            Inline::Image { alt, .. } => alt.as_str(),
        })
        .collect()
}

/// An image carried inside the document, decoded: never one at an address, which an export does
/// not fetch (design D7).
pub(super) struct Picture {
    /// The image as PNG, which Word needs.
    pub png: Vec<u8>,
    /// Its pixels as 8-bit RGB on white, which the PDF needs.
    pub rgb: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Pictures larger than this many pixels are left as their description.
const MAX_PIXELS: u64 = 40_000_000;

/// The picture in a `data:image/png` or `data:image/jpeg` URL, or `None` for any other address
/// or a picture that does not decode.
pub(super) fn picture(url: &str) -> Option<Picture> {
    let rest = url.strip_prefix("data:")?;
    let (meta, data) = rest.split_once(',')?;
    let mut meta = meta.split(';');
    let kind = meta.next()?.trim().to_ascii_lowercase();
    if !matches!(kind.as_str(), "image/png" | "image/jpeg" | "image/jpg")
        || !meta.any(|m| m.trim().eq_ignore_ascii_case("base64"))
    {
        return None;
    }
    let compact: String = data.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(compact)
        .ok()?;
    let reader = image::ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .ok()?;
    let (width, height) = reader.into_dimensions().ok()?;
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return None;
    }
    let decoded = image::load_from_memory(&bytes).ok()?;
    let rgba = decoded.to_rgba8();
    // Transparent pixels over white, as the page shows them.
    let rgb = rgba
        .pixels()
        .flat_map(|p| {
            let a = u16::from(p[3]);
            [0, 1, 2].map(|i| ((u16::from(p[i]) * a + 255 * (255 - a)) / 255) as u8)
        })
        .collect();
    let png = if bytes.starts_with(b"\x89PNG") {
        bytes
    } else {
        let mut out = Cursor::new(Vec::new());
        decoded.write_to(&mut out, image::ImageFormat::Png).ok()?;
        out.into_inner()
    };
    Some(Picture {
        png,
        rgb,
        width,
        height,
    })
}

#[derive(Default)]
struct TableBuild {
    head: Vec<Vec<Inline>>,
    rows: Vec<Vec<Vec<Inline>>>,
    row: Vec<Vec<Inline>>,
}

/// An open block that holds other blocks.
enum Container {
    Root(Vec<Block>),
    Quote(Vec<Block>),
    List {
        start: Option<u64>,
        items: Vec<Vec<Block>>,
    },
    Item(Vec<Block>),
    Table(TableBuild),
}

/// Where the inline text being read goes when it ends.
#[derive(Clone, Copy)]
enum Target {
    Paragraph,
    Heading(u8),
    Cell,
}

struct Builder {
    stack: Vec<Container>,
    target: Option<Target>,
    inlines: Vec<Inline>,
    bold: u32,
    italic: u32,
    strike: u32,
    links: Vec<String>,
    /// An image being read: its address and the description read so far.
    image: Option<(String, String)>,
    code: Option<String>,
}

impl Default for Builder {
    fn default() -> Self {
        Self {
            stack: vec![Container::Root(Vec::new())],
            target: None,
            inlines: Vec::new(),
            bold: 0,
            italic: 0,
            strike: 0,
            links: Vec::new(),
            image: None,
            code: None,
        }
    }
}

impl Builder {
    fn event(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.text(&text, false),
            Event::Code(text) => self.text(&text, true),
            // Shown as written, never interpreted.
            Event::Html(text) | Event::InlineHtml(text) => {
                self.text(text.trim_end_matches('\n'), false)
            }
            Event::SoftBreak => self.text(" ", false),
            Event::HardBreak => {
                self.open_inline();
                self.inlines.push(Inline::Break);
            }
            Event::Rule => {
                self.flush();
                self.push(Block::Rule);
            }
            Event::TaskListMarker(done) => self.text(if done { "[x] " } else { "[ ] " }, false),
            Event::FootnoteReference(label) => self.text(&format!("[{label}]"), false),
            Event::InlineMath(text) | Event::DisplayMath(text) => self.text(&text, true),
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph | Tag::HtmlBlock => {
                self.flush();
                self.target = Some(Target::Paragraph);
            }
            Tag::Heading { level, .. } => {
                self.flush();
                self.target = Some(Target::Heading(level as u8));
            }
            Tag::BlockQuote(_) => {
                self.flush();
                self.stack.push(Container::Quote(Vec::new()));
            }
            Tag::CodeBlock(_) => {
                self.flush();
                self.code = Some(String::new());
            }
            Tag::List(start) => {
                self.flush();
                self.stack.push(Container::List {
                    start,
                    items: Vec::new(),
                });
            }
            Tag::Item => {
                self.flush();
                self.stack.push(Container::Item(Vec::new()));
            }
            Tag::Table(_) => {
                self.flush();
                self.stack.push(Container::Table(TableBuild::default()));
            }
            Tag::TableHead | Tag::TableRow => {
                if let Some(Container::Table(t)) = self.stack.last_mut() {
                    t.row.clear();
                }
            }
            Tag::TableCell => {
                self.inlines.clear();
                self.target = Some(Target::Cell);
            }
            Tag::Emphasis => self.italic += 1,
            Tag::Strong => self.bold += 1,
            Tag::Strikethrough => self.strike += 1,
            Tag::Link { dest_url, .. } => self.links.push(dest_url.into_string()),
            Tag::Image { dest_url, .. } => {
                self.open_inline();
                self.image = Some((dest_url.into_string(), String::new()));
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::HtmlBlock => self.flush(),
            TagEnd::BlockQuote(_) => {
                self.flush();
                if let Some(Container::Quote(blocks)) = self.pop() {
                    self.push(Block::Quote(blocks));
                }
            }
            TagEnd::CodeBlock => {
                let mut text = self.code.take().unwrap_or_default();
                text.truncate(text.trim_end_matches('\n').len());
                self.push(Block::Code(text));
            }
            TagEnd::List(_) => {
                self.flush();
                if let Some(Container::List { start, items }) = self.pop() {
                    self.push(Block::List { start, items });
                }
            }
            TagEnd::Item => {
                self.flush();
                if let Some(Container::Item(blocks)) = self.pop() {
                    if let Some(Container::List { items, .. }) = self.stack.last_mut() {
                        items.push(blocks);
                    }
                }
            }
            TagEnd::TableHead | TagEnd::TableRow => {
                let head = matches!(tag, TagEnd::TableHead);
                if let Some(Container::Table(t)) = self.stack.last_mut() {
                    let row = std::mem::take(&mut t.row);
                    if head {
                        t.head = row;
                    } else {
                        t.rows.push(row);
                    }
                }
            }
            TagEnd::TableCell => {
                let cell = std::mem::take(&mut self.inlines);
                self.target = None;
                if let Some(Container::Table(t)) = self.stack.last_mut() {
                    t.row.push(cell);
                }
            }
            TagEnd::Table => {
                if let Some(Container::Table(t)) = self.pop() {
                    self.push(Block::Table {
                        head: t.head,
                        rows: t.rows,
                    });
                }
            }
            TagEnd::Emphasis => self.italic = self.italic.saturating_sub(1),
            TagEnd::Strong => self.bold = self.bold.saturating_sub(1),
            TagEnd::Strikethrough => self.strike = self.strike.saturating_sub(1),
            TagEnd::Link => {
                self.links.pop();
            }
            TagEnd::Image => {
                if let Some((url, alt)) = self.image.take() {
                    self.inlines.push(Inline::Image { alt, url });
                }
            }
            _ => {}
        }
    }

    /// Text in a tight list item comes without a paragraph around it: it starts one.
    fn open_inline(&mut self) {
        if self.target.is_none() {
            self.target = Some(Target::Paragraph);
        }
    }

    fn text(&mut self, text: &str, code: bool) {
        if let Some(code_block) = self.code.as_mut() {
            code_block.push_str(text);
            return;
        }
        if let Some((_, alt)) = self.image.as_mut() {
            alt.push_str(text);
            return;
        }
        self.open_inline();
        let style = Style {
            bold: self.bold > 0,
            italic: self.italic > 0,
            code,
            strike: self.strike > 0,
        };
        let link = self.links.last().cloned();
        if let Some(Inline::Text(last)) = self.inlines.last_mut() {
            if last.style == style && last.link == link {
                last.text.push_str(text);
                return;
            }
        }
        self.inlines.push(Inline::Text(Span {
            text: text.to_string(),
            style,
            link,
        }));
    }

    /// Ends the inline text being read as the block it belongs to. A table cell is ended by its
    /// own end tag, never here.
    fn flush(&mut self) {
        let block = match self.target {
            Some(Target::Cell) => return,
            Some(Target::Heading(level)) => {
                Block::Heading(level, std::mem::take(&mut self.inlines))
            }
            Some(Target::Paragraph) => Block::Paragraph(std::mem::take(&mut self.inlines)),
            None => return,
        };
        self.target = None;
        let empty = matches!(&block, Block::Paragraph(i) if i.is_empty());
        if !empty {
            self.push(block);
        }
    }

    fn pop(&mut self) -> Option<Container> {
        // The root stays; an unbalanced end tag pops nothing.
        (self.stack.len() > 1).then(|| self.stack.pop()).flatten()
    }

    fn push(&mut self, block: Block) {
        match self.stack.last_mut() {
            Some(Container::Root(blocks) | Container::Quote(blocks) | Container::Item(blocks)) => {
                blocks.push(block)
            }
            // Blocks never arrive straight inside a list or a table; keep them anyway.
            Some(Container::List { items, .. }) => items.push(vec![block]),
            Some(Container::Table(_)) | None => {}
        }
    }

    fn finish(mut self) -> Vec<Block> {
        self.flush();
        while self.stack.len() > 1 {
            match self.stack.pop() {
                Some(Container::Quote(blocks) | Container::Item(blocks)) => {
                    self.push(Block::Quote(blocks))
                }
                Some(Container::List { start, items }) => self.push(Block::List { start, items }),
                _ => {}
            }
        }
        match self.stack.pop() {
            Some(Container::Root(blocks)) => blocks,
            _ => Vec::new(),
        }
    }
}

/// A document with every structure the exports keep, for tests of the writers.
#[cfg(test)]
pub(super) const RICH: &str = "# Relatório anual\n\n\
    ## Resumo\n\n\
    Texto com **negrito**, *itálico*, `código` e [uma ligação](https://example.com/a).\n\n\
    - primeiro\n  - dentro\n- segundo\n\n\
    3. três\n4. quatro\n\n\
    | Nome | Valor |\n|---|---|\n| Alfa | 10 |\n| Beta | 20 |\n\n\
    > Uma citação.\n\n\
    ```\nlet x = 1;\n    indented();\n```\n\n\
    ---\n\n\
    ![Gráfico](https://example.com/g.png)\n";

/// A two-pixel PNG, for tests of the writers.
#[cfg(test)]
pub(super) fn tiny_png() -> Vec<u8> {
    let img = image::RgbImage::from_raw(2, 1, vec![255, 0, 0, 0, 0, 255]).expect("two pixels");
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)
        .expect("a PNG");
    out.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(text: &str) -> Inline {
        Inline::Text(Span {
            text: text.into(),
            style: Style::default(),
            link: None,
        })
    }

    #[test]
    fn headings_paragraphs_and_styles() {
        let blocks =
            parse("# Title\n\nSome **bold**, *it*, `code` and ~~gone~~ [link](https://x.org).\n");
        assert_eq!(blocks[0], Block::Heading(1, vec![span("Title")]));
        let Block::Paragraph(inlines) = &blocks[1] else {
            panic!("{blocks:?}")
        };
        let styled = |text: &str| {
            inlines
                .iter()
                .find_map(|i| match i {
                    Inline::Text(s) if s.text == text => Some(s.clone()),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("no {text} in {inlines:?}"))
        };
        assert!(styled("bold").style.bold);
        assert!(styled("it").style.italic);
        assert!(styled("code").style.code);
        assert!(styled("gone").style.strike);
        assert_eq!(styled("link").link.as_deref(), Some("https://x.org"));
    }

    #[test]
    fn one_tilde_stands_for_itself() {
        let text = "In winter ~4.000 € and ~8.000 € in summer, or a~b~c and ~d~, ~~gone~~.";
        let blocks = parse(text);
        let [Block::Paragraph(inlines)] = blocks.as_slice() else {
            panic!("{blocks:?}")
        };
        assert_eq!(plain(inlines), text.replace("~~", ""));
        let struck = |i: &&Inline| matches!(i, Inline::Text(s) if s.style.strike);
        let struck = Vec::from_iter(inlines.iter().filter(struck).cloned());
        assert_eq!(plain(&struck), "gone");
    }

    #[test]
    fn nested_lists_keep_their_items_and_start() {
        let blocks = parse("- one\n  - inner\n- two\n\n3. three\n4. four\n");
        let Block::List { start, items } = &blocks[0] else {
            panic!("{blocks:?}")
        };
        assert_eq!(*start, None);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0][0], Block::Paragraph(vec![span("one")]));
        assert!(matches!(&items[0][1], Block::List { items, .. } if items.len() == 1));
        assert!(matches!(&blocks[1], Block::List { start: Some(3), items } if items.len() == 2));
    }

    #[test]
    fn tables_quotes_code_and_rules() {
        let md = "| A | B |\n|---|---|\n| 1 | **2** |\n\n> quoted\n\n```rust\nfn main() {}\n  indented\n```\n\n---\n";
        let blocks = parse(md);
        let Block::Table { head, rows } = &blocks[0] else {
            panic!("{blocks:?}")
        };
        assert_eq!(head.len(), 2);
        assert_eq!(plain(&head[1]), "B");
        assert_eq!(rows.len(), 1);
        assert_eq!(plain(&rows[0][1]), "2");
        assert_eq!(
            blocks[1],
            Block::Quote(vec![Block::Paragraph(vec![span("quoted")])])
        );
        assert_eq!(blocks[2], Block::Code("fn main() {}\n  indented".into()));
        assert_eq!(blocks[3], Block::Rule);
    }

    #[test]
    fn images_keep_description_and_address() {
        let blocks = parse("![Gráfico](https://example.com/g.png)\n");
        assert_eq!(
            blocks[0],
            Block::Paragraph(vec![Inline::Image {
                alt: "Gráfico".into(),
                url: "https://example.com/g.png".into()
            }])
        );
        assert!(picture("https://example.com/g.png").is_none());
        assert!(picture("file:///etc/passwd").is_none());
    }

    #[test]
    fn raw_html_is_text() {
        let blocks = parse("<script>alert(1)</script>\n\nA <b>tag</b>.\n");
        assert_eq!(
            plain(match &blocks[0] {
                Block::Paragraph(i) => i,
                other => panic!("{other:?}"),
            }),
            "<script>alert(1)</script>"
        );
        let Block::Paragraph(inlines) = &blocks[1] else {
            panic!("{blocks:?}")
        };
        assert_eq!(plain(inlines), "A <b>tag</b>.");
    }

    #[test]
    fn a_data_url_picture_is_decoded() {
        let png = tiny_png();
        let url = format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&png)
        );
        let pic = picture(&url).expect("a picture");
        assert_eq!((pic.width, pic.height), (2, 1));
        assert_eq!(pic.rgb.len(), 6);
        assert_eq!(pic.png, png);
    }
}
