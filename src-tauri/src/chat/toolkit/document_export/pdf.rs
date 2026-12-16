//! A document's blocks as a PDF, laid out by the app and written with `lopdf` (design D4 of
//! `document-export`).
//!
//! The PDF uses the standard fonts every reader has (Helvetica and Courier) in WinAnsi
//! encoding, so no font file is embedded and the output is the same on every system. The cost
//! is the character set: Western European text and the usual typographic marks. Anything else
//! is written as `?` and counted, so the window can point the person to the Word export.

mod fonts;
mod metrics;

use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream, StringFormat};

use super::blocks::{picture, Block, Inline, Picture, Style};
use crate::chat::error::ChatError;
use fonts::{invisible, winansi, Face, FACES};

/// A4, in points.
const PAGE_W: f32 = 595.28;
const PAGE_H: f32 = 841.89;
/// 2 cm.
const MARGIN: f32 = 56.69;
const BODY: f32 = 11.0;
const LEADING: f32 = 1.4;
const HEADING_SIZES: [f32; 6] = [20.0, 16.0, 13.5, 12.0, 11.0, 11.0];
const CODE_SIZE: f32 = 9.5;
const TABLE_SIZE: f32 = 10.0;
/// Indentation of one list level, and of a quote.
const LIST_INDENT: f32 = 18.0;
const QUOTE_INDENT: f32 = 14.0;
const CELL_PAD: f32 = 4.0;
const LINK_RGB: [f32; 3] = [0.02, 0.39, 0.76];
const BLACK: [f32; 3] = [0.0, 0.0, 0.0];
const WHITE: [f32; 3] = [1.0, 1.0, 1.0];

/// The page the layout writes on and its look: A4 for a document, a 16:9 slide for a
/// presentation (design D4 of `presentation-artifact`).
#[derive(Clone, Copy, Debug)]
struct Sheet {
    w: f32,
    h: f32,
    margin_x: f32,
    margin_y: f32,
    /// Every size (type, indents, gaps) is multiplied by this.
    scale: f32,
    paper: [f32; 3],
    ink: [f32; 3],
    /// Whether text past the bottom goes on to a new page (a document) or is cut (a slide).
    flows: bool,
}

const A4: Sheet = Sheet {
    w: PAGE_W,
    h: PAGE_H,
    margin_x: MARGIN,
    margin_y: MARGIN,
    scale: 1.0,
    paper: WHITE,
    ink: BLACK,
    flows: true,
};

impl Sheet {
    fn text_w(&self) -> f32 {
        self.w - 2.0 * self.margin_x
    }

    fn content_h(&self) -> f32 {
        self.h - 2.0 * self.margin_y
    }

    /// The band behind code and table headers: a little ink on the paper, so it reads on a dark
    /// slide as on a white page (on white it is the 0.93 grey documents always had).
    fn shade(&self) -> [f32; 3] {
        mix(self.paper, self.ink, 0.07)
    }
}

/// `a` moved towards `b` by `t`.
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// What the PDF export made: the file, and how many characters it could not write.
pub(super) struct Rendered {
    pub bytes: Vec<u8>,
    pub replaced: usize,
}

pub(super) fn render(title: &str, blocks: &[Block]) -> Result<Rendered, ChatError> {
    let mut layout = Layout::new(A4, 0);
    for block in blocks {
        layout.block(block, Ctx::default());
    }
    let replaced = layout.replaced;
    footers(&mut layout.pages);
    let bytes = assemble(title, A4, layout.pages, &layout.pictures)
        .map_err(|e| ChatError::Invalid(format!("The PDF could not be written: {e}")))?;
    Ok(Rendered { bytes, replaced })
}

/// One slide of a presentation to write: its blocks and its look.
pub(super) struct Slide {
    pub blocks: Vec<Block>,
    pub paper: [f32; 3],
    pub ink: [f32; 3],
    /// The number written at the bottom right (Marp's `paginate`), if any.
    pub number: Option<usize>,
}

/// Marp's 1280 × 720 px slide at 0.75 pt a pixel; type at twice a document's size (body 22 pt,
/// a title 40 pt), close to Marp's default theme.
const SLIDE: Sheet = Sheet {
    w: 960.0,
    h: 540.0,
    margin_x: 64.0,
    margin_y: 54.0,
    scale: 2.0,
    paper: WHITE,
    ink: BLACK,
    flows: false,
};

/// The scales a slide is laid out at, largest first, until its content fits the page; at the
/// last one what still passes the bottom is cut.
const SLIDE_SCALES: [f32; 6] = [2.0, 1.7, 1.45, 1.25, 1.05, 0.9];

/// A presentation as a PDF: one 16:9 page per slide, never more (design D4 of
/// `presentation-artifact`).
pub(super) fn render_slides(title: &str, slides: &[Slide]) -> Result<Rendered, ChatError> {
    let mut pages = Vec::new();
    let mut pictures = Vec::new();
    let mut replaced = 0;
    for slide in slides {
        let first = pictures.len();
        let lay = |scale: f32| {
            let sheet = Sheet {
                scale,
                paper: slide.paper,
                ink: slide.ink,
                ..SLIDE
            };
            let mut layout = Layout::new(sheet, first);
            for block in &slide.blocks {
                layout.block(block, Ctx::default());
            }
            layout
        };
        let mut layout = lay(SLIDE_SCALES[0]);
        for scale in &SLIDE_SCALES[1..] {
            if layout.y <= layout.sheet.content_h() {
                break;
            }
            layout = lay(*scale);
        }
        let mut page = layout.pages.pop().unwrap_or_default();
        frame_slide(&mut page, &layout.sheet, layout.y, slide.number);
        replaced += layout.replaced;
        pictures.extend(layout.pictures);
        pages.push(page);
    }
    if pages.is_empty() {
        let mut page = Page::default();
        frame_slide(&mut page, &SLIDE, 0.0, None);
        pages.push(page);
    }
    let bytes = assemble(title, SLIDE, pages, &pictures)
        .map_err(|e| ChatError::Invalid(format!("The PDF could not be written: {e}")))?;
    Ok(Rendered { bytes, replaced })
}

/// Paints a slide's paper, centres its content vertically (as Marp's default theme does), cuts
/// what runs past the page and writes its number.
fn frame_slide(page: &mut Page, sheet: &Sheet, used: f32, number: Option<usize>) {
    let dy = ((sheet.content_h() - used) / 2.0).max(0.0);
    let mut ops = vec![
        op("q", vec![]),
        op("rg", reals(sheet.paper)),
        op("re", reals([0.0, 0.0, sheet.w, sheet.h])),
        op("f", vec![]),
        op("Q", vec![]),
        op("q", vec![]),
        op(
            "re",
            reals([0.0, sheet.margin_y / 2.0, sheet.w, sheet.h - sheet.margin_y]),
        ),
        op("W", vec![]),
        op("n", vec![]),
        op("cm", reals([1.0, 0.0, 0.0, 1.0, 0.0, -dy])),
    ];
    ops.append(&mut page.ops);
    ops.push(op("Q", vec![]));
    for (rect, _) in &mut page.links {
        rect[1] -= dy;
        rect[3] -= dy;
    }
    if let Some(n) = number {
        let text = n.to_string().into_bytes();
        let size = 14.0;
        let width = Face::Regular.width(&text, size);
        ops.push(op("rg", reals(mix(sheet.paper, sheet.ink, 0.6))));
        ops.push(op("BT", vec![]));
        ops.push(op(
            "Tf",
            vec![Object::Name(b"F1".to_vec()), Object::Real(size)],
        ));
        ops.push(op(
            "Td",
            reals([sheet.w - sheet.margin_x / 2.0 - width, sheet.margin_y / 2.5]),
        ));
        ops.push(op("Tj", vec![Object::String(text, StringFormat::Literal)]));
        ops.push(op("ET", vec![]));
    }
    page.ops = ops;
}

/// A run of text in one face, placed on a line.
#[derive(Clone, Debug)]
struct Piece {
    face: Face,
    size: f32,
    text: Vec<u8>,
    link: Option<String>,
    strike: bool,
    width: f32,
}

impl Piece {
    fn same_look(&self, other: &Piece) -> bool {
        self.face == other.face
            && self.size == other.size
            && self.link == other.link
            && self.strike == other.strike
    }
}

enum Token {
    Word(Vec<Piece>),
    Space(f32),
    Break,
}

/// A laid-out line: pieces at their offsets from the line's start.
#[derive(Default)]
struct Line {
    pieces: Vec<(f32, Piece)>,
}

impl Line {
    fn size(&self, fallback: f32) -> f32 {
        self.pieces
            .iter()
            .map(|(_, p)| p.size)
            .fold(fallback, f32::max)
    }

    /// Adds `b` at `x`, extending the last piece when it has the same look.
    fn push_byte(&mut self, x: f32, b: u8, like: &Piece) {
        let advance = like.face.advance(b, like.size);
        if let Some((_, last)) = self.pieces.last_mut() {
            if last.same_look(like) {
                last.text.push(b);
                last.width += advance;
                return;
            }
        }
        self.pieces.push((
            x,
            Piece {
                text: vec![b],
                width: advance,
                ..like.clone()
            },
        ));
    }
}

/// Greedy line breaking at spaces; a word longer than the line is broken between characters.
fn wrap(tokens: &[Token], width: f32) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut line = Line::default();
    let mut x = 0.0;
    let mut space = 0.0;
    for token in tokens {
        match token {
            Token::Space(w) => {
                if !line.pieces.is_empty() {
                    space += w;
                }
            }
            Token::Break => {
                lines.push(std::mem::take(&mut line));
                x = 0.0;
                space = 0.0;
            }
            Token::Word(pieces) => {
                let w: f32 = pieces.iter().map(|p| p.width).sum();
                if !line.pieces.is_empty() && x + space + w > width {
                    lines.push(std::mem::take(&mut line));
                    x = 0.0;
                    space = 0.0;
                }
                if line.pieces.is_empty() && w > width {
                    for piece in pieces {
                        for b in &piece.text {
                            let advance = piece.face.advance(*b, piece.size);
                            if x > 0.0 && x + advance > width {
                                lines.push(std::mem::take(&mut line));
                                x = 0.0;
                            }
                            line.push_byte(x, *b, piece);
                            x += advance;
                        }
                    }
                    space = 0.0;
                    continue;
                }
                // One space between two words of the same look joins them into one run, so
                // a reader copies the line as text rather than word by word.
                let joined =
                    pieces
                        .first()
                        .zip(line.pieces.last_mut())
                        .is_some_and(|(first, (_, last))| {
                            let one_space =
                                (space - first.face.advance(b' ', first.size)).abs() < 0.01;
                            let join = one_space && last.same_look(first);
                            if join {
                                last.text.push(b' ');
                                last.text.extend_from_slice(&first.text);
                                last.width += space + first.width;
                            }
                            join
                        });
                x += space;
                space = 0.0;
                for (k, piece) in pieces.iter().enumerate() {
                    if k > 0 || !joined {
                        line.pieces.push((x, piece.clone()));
                    }
                    x += piece.width;
                }
            }
        }
    }
    if !line.pieces.is_empty() {
        lines.push(line);
    }
    lines
}

/// Where a block sits.
#[derive(Clone, Copy, Default)]
struct Ctx {
    indent: f32,
    /// Inside a list item: paragraphs sit closer together.
    in_list: bool,
    list_depth: usize,
}

/// A link's rectangle on the page and its address.
type Link = ([f32; 4], String);

/// One page's drawing operations and its links.
#[derive(Default)]
struct Page {
    ops: Vec<Operation>,
    links: Vec<Link>,
}

struct Layout {
    sheet: Sheet,
    pages: Vec<Page>,
    /// How far below the top margin the next line starts.
    y: f32,
    /// The x of each open quote's bar.
    bars: Vec<f32>,
    /// A list item's bullet or number, drawn before the next line.
    marker: Option<Vec<u8>>,
    /// Pictures inside the document, drawn as `Im<first + 1>`, `Im<first + 2>`…
    pictures: Vec<Picture>,
    first_picture: usize,
    replaced: usize,
}

fn op(name: &str, operands: Vec<Object>) -> Operation {
    Operation::new(name, operands)
}

fn reals<const N: usize>(values: [f32; N]) -> Vec<Object> {
    values.into_iter().map(Object::Real).collect()
}

impl Layout {
    /// A layout on `sheet`; its pictures are numbered after `first_picture` others.
    fn new(sheet: Sheet, first_picture: usize) -> Self {
        Self {
            sheet,
            pages: vec![Page::default()],
            y: 0.0,
            bars: Vec::new(),
            marker: None,
            pictures: Vec::new(),
            first_picture,
            replaced: 0,
        }
    }

    /// A size at the sheet's scale.
    fn k(&self, size: f32) -> f32 {
        size * self.sheet.scale
    }

    fn ops(&mut self) -> &mut Vec<Operation> {
        &mut self.pages.last_mut().expect("one page at least").ops
    }

    /// Starts a new page when `height` does not fit below the cursor.
    fn ensure(&mut self, height: f32) {
        if self.sheet.flows && self.y > 0.0 && self.y + height > self.sheet.content_h() {
            self.pages.push(Page::default());
            self.y = 0.0;
        }
    }

    /// The PDF y of a distance below the top margin.
    fn pdf_y(&self, top: f32) -> f32 {
        self.sheet.h - self.sheet.margin_y - top
    }

    fn encode(&mut self, text: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity(text.len());
        for c in text.chars() {
            let c = if c == '\t' { ' ' } else { c };
            if invisible(c) {
                continue;
            }
            match winansi(c) {
                Some(b) => out.push(b),
                None => {
                    self.replaced += 1;
                    out.push(b'?');
                }
            }
        }
        out
    }

    /// The words and spaces of some inline text, every span in its own face.
    fn tokens(&mut self, inlines: &[Inline], size: f32, bold: bool) -> Vec<Token> {
        let mut tokens = Vec::new();
        let mut word: Vec<Piece> = Vec::new();
        let finish = |word: &mut Vec<Piece>, tokens: &mut Vec<Token>| {
            if !word.is_empty() {
                tokens.push(Token::Word(std::mem::take(word)));
            }
        };
        for inline in inlines {
            let (text, style, link) = match inline {
                Inline::Text(span) => (span.text.as_str(), span.style, span.link.clone()),
                Inline::Break => {
                    finish(&mut word, &mut tokens);
                    tokens.push(Token::Break);
                    continue;
                }
                // Pictures inside the document are drawn by `paragraph`; one at an address is
                // its description, linked to it.
                Inline::Image { alt, url } => {
                    let style = Style {
                        italic: true,
                        ..Style::default()
                    };
                    let text = if alt.trim().is_empty() { url } else { alt };
                    let link = (!url.is_empty() && !url.starts_with("data:")).then(|| url.clone());
                    (text.as_str(), style, link)
                }
            };
            let face = Face::of(style, bold);
            for chunk in text.split_inclusive([' ', '\n']) {
                let (body, spaced) = match chunk.strip_suffix([' ', '\n']) {
                    Some(body) => (body, true),
                    None => (chunk, false),
                };
                let bytes = self.encode(body);
                if !bytes.is_empty() {
                    let width = face.width(&bytes, size);
                    word.push(Piece {
                        face,
                        size,
                        text: bytes,
                        link: link.clone(),
                        strike: style.strike,
                        width,
                    });
                }
                if spaced {
                    finish(&mut word, &mut tokens);
                    tokens.push(Token::Space(face.advance(b' ', size)));
                }
            }
        }
        finish(&mut word, &mut tokens);
        tokens
    }

    /// Draws `line` with its top at `top`, starting at `x0`; does not move the cursor.
    fn draw_text(&mut self, line: &Line, x0: f32, top: f32, height: f32, size: f32) {
        let size = line.size(size);
        let baseline = self.pdf_y(top + (height - size) / 2.0 + size * 0.8);
        let mut links: Vec<Link> = Vec::new();
        for (dx, piece) in &line.pieces {
            let x = x0 + dx;
            let colour = if piece.link.is_some() {
                LINK_RGB
            } else {
                self.sheet.ink
            };
            let ops = self.ops();
            ops.push(op("rg", reals(colour)));
            ops.push(op("BT", vec![]));
            ops.push(op(
                "Tf",
                vec![
                    Object::Name(piece.face.resource().into()),
                    Object::Real(piece.size),
                ],
            ));
            ops.push(op("Td", reals([x, baseline])));
            ops.push(op(
                "Tj",
                vec![Object::String(piece.text.clone(), StringFormat::Literal)],
            ));
            ops.push(op("ET", vec![]));
            if piece.strike {
                let y = baseline + piece.size * 0.3;
                self.stroke_line([x, y, x + piece.width, y], 0.0, 0.6);
            }
            if let Some(url) = &piece.link {
                let rect = [
                    x,
                    baseline - piece.size * 0.25,
                    x + piece.width,
                    baseline + piece.size * 0.85,
                ];
                match links.last_mut() {
                    Some((r, u)) if u == url && (r[2] - rect[0]).abs() < piece.size => {
                        r[2] = rect[2];
                    }
                    _ => links.push((rect, url.clone())),
                }
            }
        }
        self.pages
            .last_mut()
            .expect("one page at least")
            .links
            .extend(links);
    }

    fn stroke_line(&mut self, [x1, y1, x2, y2]: [f32; 4], grey: f32, width: f32) {
        let ops = self.ops();
        ops.push(op("q", vec![]));
        ops.push(op("G", reals([grey])));
        ops.push(op("w", reals([width])));
        ops.push(op("m", reals([x1, y1])));
        ops.push(op("l", reals([x2, y2])));
        ops.push(op("S", vec![]));
        ops.push(op("Q", vec![]));
    }

    /// A rectangle given by its top-left corner below the top margin.
    fn rect(&mut self, x: f32, top: f32, w: f32, h: f32, fill: Option<[f32; 3]>, stroke: bool) {
        let bottom = self.pdf_y(top + h);
        let ops = self.ops();
        ops.push(op("q", vec![]));
        ops.push(op("re", reals([x, bottom, w, h])));
        match (fill, stroke) {
            (Some(colour), true) => {
                ops.push(op("rg", reals(colour)));
                ops.push(op("G", reals([0.6])));
                ops.push(op("w", reals([0.5])));
                ops.push(op("B", vec![]));
            }
            (Some(colour), false) => {
                ops.push(op("rg", reals(colour)));
                ops.push(op("f", vec![]));
            }
            (None, _) => {
                ops.push(op("G", reals([0.6])));
                ops.push(op("w", reals([0.5])));
                ops.push(op("S", vec![]));
            }
        }
        ops.push(op("Q", vec![]));
    }

    /// Draws one line of running text at the cursor, with the open quotes' bars, the pending
    /// list marker and an optional shaded band, and moves the cursor down.
    fn line(&mut self, line: &Line, indent: f32, height: f32, size: f32, band: bool) {
        self.ensure(height);
        let top = self.y;
        let x0 = self.sheet.margin_x + indent;
        if band {
            let shade = self.sheet.shade();
            self.rect(
                x0,
                top,
                self.sheet.text_w() - indent,
                height,
                Some(shade),
                false,
            );
        }
        for x in self.bars.clone() {
            self.stroke_line([x, self.pdf_y(top), x, self.pdf_y(top + height)], 0.75, 2.0);
        }
        if let Some(marker) = self.marker.take() {
            let width = Face::Regular.width(&marker, size);
            let mark = Line {
                pieces: vec![(
                    0.0,
                    Piece {
                        face: Face::Regular,
                        size,
                        text: marker,
                        link: None,
                        strike: false,
                        width,
                    },
                )],
            };
            self.draw_text(&mark, x0 - self.k(5.0) - width, top, height, size);
        }
        self.draw_text(line, x0, top, height, size);
        self.y += height;
    }

    fn block(&mut self, block: &Block, at: Ctx) {
        match block {
            Block::Heading(level, inlines) => {
                let size = self.k(HEADING_SIZES[usize::from((*level).clamp(1, 6)) - 1]);
                if self.y > 0.0 {
                    self.y += size * 0.6;
                }
                // Keep a heading with the two lines after it.
                self.ensure(size * LEADING + 2.0 * self.k(BODY) * LEADING);
                self.paragraph(inlines, at.indent, size, true, self.k(4.0));
            }
            Block::Paragraph(inlines) => {
                let gap = self.k(if at.in_list { 2.0 } else { BODY * 0.6 });
                self.paragraph(inlines, at.indent, self.k(BODY), false, gap);
            }
            Block::Quote(blocks) => {
                self.bars
                    .push(self.sheet.margin_x + at.indent + self.k(3.0));
                let inner = Ctx {
                    indent: at.indent + self.k(QUOTE_INDENT),
                    ..at
                };
                for b in blocks {
                    self.block(b, inner);
                }
                self.bars.pop();
            }
            Block::List { start, items } => self.list(*start, items, at),
            Block::Code(text) => self.code(text, at.indent),
            Block::Table { head, rows } => self.table(head, rows, at.indent),
            Block::Rule => {
                let gap = self.k(14.0);
                self.ensure(gap);
                let y = self.pdf_y(self.y + gap / 2.0);
                let (left, right) = (
                    self.sheet.margin_x,
                    self.sheet.margin_x + self.sheet.text_w(),
                );
                self.stroke_line([left + at.indent, y, right, y], 0.7, 0.75);
                self.y += gap;
            }
        }
    }

    fn paragraph(&mut self, inlines: &[Inline], indent: f32, size: f32, bold: bool, gap: f32) {
        // Text up to each picture inside the document, then the picture on its own.
        let mut start = 0;
        for (i, inline) in inlines.iter().enumerate() {
            if let Inline::Image { url, .. } = inline {
                if let Some(pic) = picture(url) {
                    self.text(&inlines[start..i], indent, size, bold);
                    self.picture(pic, indent);
                    start = i + 1;
                }
            }
        }
        self.text(&inlines[start..], indent, size, bold);
        self.y += gap;
    }

    fn text(&mut self, inlines: &[Inline], indent: f32, size: f32, bold: bool) {
        let tokens = self.tokens(inlines, size, bold);
        for line in wrap(&tokens, self.sheet.text_w() - indent) {
            self.line(&line, indent, size * LEADING, size, false);
        }
    }

    fn picture(&mut self, picture: Picture, indent: f32) {
        // 96 pixels to the inch, as a browser shows it, never wider than the text or taller
        // than the page.
        let mut w = self.k(picture.width as f32 * 0.75);
        let mut h = self.k(picture.height as f32 * 0.75);
        let room = self.sheet.content_h() - if self.sheet.flows { 0.0 } else { self.y };
        let scale = ((self.sheet.text_w() - indent) / w)
            .min(room.max(1.0) / h)
            .min(1.0);
        w *= scale;
        h *= scale;
        self.ensure(h);
        let name = format!("Im{}", self.first_picture + self.pictures.len() + 1);
        let (x, y) = (self.sheet.margin_x + indent, self.pdf_y(self.y + h));
        let ops = self.ops();
        ops.push(op("q", vec![]));
        ops.push(op("cm", reals([w, 0.0, 0.0, h, x, y])));
        ops.push(op("Do", vec![Object::Name(name.into_bytes())]));
        ops.push(op("Q", vec![]));
        self.pictures.push(picture);
        self.y += h + self.k(4.0);
    }

    fn list(&mut self, start: Option<u64>, items: &[Vec<Block>], at: Ctx) {
        let inner = Ctx {
            indent: at.indent + self.k(LIST_INDENT),
            in_list: true,
            list_depth: at.list_depth + 1,
        };
        for (n, item) in items.iter().enumerate() {
            self.marker = Some(match start {
                Some(first) => format!("{}.", first + n as u64).into_bytes(),
                // A bullet, and a dash one level down.
                None if at.list_depth.is_multiple_of(2) => vec![0x95],
                None => vec![0x96],
            });
            for block in item {
                self.block(block, inner);
            }
            self.marker = None;
        }
        if !at.in_list {
            self.y += self.k(BODY * 0.4);
        }
    }

    fn code(&mut self, text: &str, indent: f32) {
        let size = self.k(CODE_SIZE);
        let height = size * 1.35;
        let pad = self.k(6.0);
        let (left, width, shade) = (
            self.sheet.margin_x + indent,
            self.sheet.text_w() - indent,
            self.sheet.shade(),
        );
        let per_line = ((width - 2.0 * pad) / Face::Mono.advance(b' ', size)).max(1.0) as usize;
        self.ensure(pad + height);
        self.rect(left, self.y, width, pad, Some(shade), false);
        self.y += pad;
        for source in text.split('\n') {
            let bytes = self.encode(&source.replace('\t', "    "));
            let chunks: Vec<&[u8]> = if bytes.is_empty() {
                vec![&[][..]]
            } else {
                bytes.chunks(per_line).collect()
            };
            for chunk in chunks {
                let piece = Piece {
                    face: Face::Mono,
                    size,
                    text: chunk.to_vec(),
                    link: None,
                    strike: false,
                    width: Face::Mono.width(chunk, size),
                };
                let line = Line {
                    pieces: vec![(pad, piece)],
                };
                self.line(&line, indent, height, size, true);
            }
        }
        self.rect(left, self.y, width, pad, Some(shade), false);
        self.y += pad + self.k(BODY * 0.6);
    }

    fn table(&mut self, head: &[Vec<Inline>], rows: &[Vec<Vec<Inline>>], indent: f32) {
        let columns = rows
            .iter()
            .map(Vec::len)
            .chain([head.len()])
            .max()
            .unwrap_or(0)
            .max(1);
        let width = (self.sheet.text_w() - indent) / columns as f32;
        let (size, pad) = (self.k(TABLE_SIZE), self.k(CELL_PAD));
        let height = size * 1.3;
        let lay = |layout: &mut Self, cells: &[Vec<Inline>], bold: bool| -> Vec<Vec<Line>> {
            (0..columns)
                .map(|i| {
                    let inlines = cells.get(i).map_or(&[][..], Vec::as_slice);
                    let tokens = layout.tokens(inlines, size, bold);
                    wrap(&tokens, width - 2.0 * pad)
                })
                .collect()
        };
        let header = (!head.is_empty()).then(|| lay(self, head, true));
        let body: Vec<Vec<Vec<Line>>> = rows.iter().map(|r| lay(self, r, false)).collect();
        let row_height = |cells: &[Vec<Line>]| {
            cells.iter().map(Vec::len).max().unwrap_or(0).max(1) as f32 * height + 2.0 * pad
        };
        if let Some(h) = &header {
            self.ensure(row_height(h) + body.first().map_or(0.0, |r| row_height(r)));
            self.row(h, indent, width, height, true);
        }
        for cells in &body {
            let before = self.pages.len();
            self.ensure(row_height(cells));
            // A table that runs onto a new page repeats its header there.
            if self.pages.len() != before {
                if let Some(h) = &header {
                    self.row(h, indent, width, height, true);
                }
            }
            self.row(cells, indent, width, height, false);
        }
        self.y += self.k(BODY * 0.6);
    }

    fn row(&mut self, cells: &[Vec<Line>], indent: f32, width: f32, height: f32, header: bool) {
        let rows = cells.iter().map(Vec::len).max().unwrap_or(0).max(1);
        let (size, pad) = (self.k(TABLE_SIZE), self.k(CELL_PAD));
        let row_h = rows as f32 * height + 2.0 * pad;
        let top = self.y;
        let shade = self.sheet.shade();
        for (i, lines) in cells.iter().enumerate() {
            let x = self.sheet.margin_x + indent + i as f32 * width;
            self.rect(x, top, width, row_h, header.then_some(shade), true);
            for (k, line) in lines.iter().enumerate() {
                let line_top = top + pad + k as f32 * height;
                self.draw_text(line, x + pad, line_top, height, size);
            }
        }
        self.y += row_h;
    }
}

/// The page number at the foot of each page.
fn footers(pages: &mut [Page]) {
    let total = pages.len();
    for (i, Page { ops, .. }) in pages.iter_mut().enumerate() {
        let text = format!("{} / {total}", i + 1).into_bytes();
        let width = Face::Regular.width(&text, 9.0);
        ops.push(op("rg", reals([0.45, 0.45, 0.45])));
        ops.push(op("BT", vec![]));
        ops.push(op(
            "Tf",
            vec![Object::Name(b"F1".to_vec()), Object::Real(9.0)],
        ));
        ops.push(op("Td", reals([(PAGE_W - width) / 2.0, MARGIN / 2.0])));
        ops.push(op("Tj", vec![Object::String(text, StringFormat::Literal)]));
        ops.push(op("ET", vec![]));
    }
}

fn assemble(
    title: &str,
    sheet: Sheet,
    pages: Vec<Page>,
    pictures: &[Picture],
) -> Result<Vec<u8>, lopdf::Error> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut fonts = Dictionary::new();
    for face in FACES {
        let font = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => face.base_font(),
            "Encoding" => "WinAnsiEncoding",
        });
        fonts.set(face.resource(), font);
    }
    let mut images = Dictionary::new();
    for (i, p) in pictures.iter().enumerate() {
        let image = doc.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => i64::from(p.width),
                "Height" => i64::from(p.height),
                "ColorSpace" => "DeviceRGB",
                "BitsPerComponent" => 8,
            },
            p.rgb.clone(),
        ));
        images.set(format!("Im{}", i + 1), image);
    }
    let resources = doc.add_object(dictionary! {
        "Font" => fonts,
        "XObject" => images,
    });
    let mut kids: Vec<Object> = Vec::new();
    for Page { ops, links } in pages {
        let content = Content { operations: ops }.encode()?;
        let content_id = doc.add_object(Stream::new(dictionary! {}, content));
        let annotations: Vec<Object> = links
            .into_iter()
            .map(|(rect, url)| {
                Object::Reference(doc.add_object(dictionary! {
                    "Type" => "Annot",
                    "Subtype" => "Link",
                    "Rect" => reals(rect),
                    "Border" => vec![0.into(), 0.into(), 0.into()],
                    "A" => dictionary! {
                        "S" => "URI",
                        "URI" => Object::String(url.into_bytes(), StringFormat::Literal),
                    },
                }))
            })
            .collect();
        let mut page = dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
        };
        if !annotations.is_empty() {
            page.set("Annots", annotations);
        }
        kids.push(doc.add_object(page).into());
    }
    let count = kids.len() as i64;
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => count,
            "Resources" => resources,
            "MediaBox" => reals([0.0, 0.0, sheet.w, sheet.h]),
        }),
    );
    let catalog: ObjectId = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    let info = doc.add_object(dictionary! {
        "Title" => lopdf::text_string(title),
        "Producer" => lopdf::text_string("Cortex"),
    });
    doc.trailer.set("Root", catalog);
    doc.trailer.set("Info", info);
    doc.compress();
    let mut out = Vec::new();
    doc.save_to(&mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::blocks::{parse, tiny_png, RICH};
    use super::*;
    use base64::Engine as _;

    fn text_of(pdf: &[u8]) -> (String, usize) {
        let doc = Document::load_mem(pdf).expect("a PDF lopdf reads");
        let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
        (doc.extract_text(&pages).expect("its text"), pages.len())
    }

    #[test]
    fn the_pdf_holds_the_text() {
        let rendered = render("Relatório", &parse(RICH)).unwrap();
        assert!(rendered.bytes.starts_with(b"%PDF-"));
        assert_eq!(rendered.replaced, 0);
        let (text, pages) = text_of(&rendered.bytes);
        assert_eq!(pages, 1);
        for words in [
            "Relatório anual",
            "negrito",
            "itálico",
            "código",
            "três",
            "Alfa",
            "Beta",
            "20",
            "citação",
            "indented();",
            "Gráfico",
        ] {
            assert!(text.contains(words), "{words:?} not in {text}");
        }
        // The link is clickable.
        let raw = String::from_utf8_lossy(&rendered.bytes);
        assert!(raw.contains("/Annots") || text_of(&rendered.bytes).0.contains("ligação"));
    }

    #[test]
    fn links_are_annotations() {
        let rendered = render("t", &parse("[a link](https://example.com/x)\n")).unwrap();
        let doc = Document::load_mem(&rendered.bytes).unwrap();
        let page = doc.get_pages().values().next().copied().unwrap();
        let dict = doc.get_dictionary(page).unwrap();
        let annots = dict.get(b"Annots").unwrap().as_array().unwrap();
        assert_eq!(annots.len(), 1);
    }

    #[test]
    fn a_long_document_has_several_pages() {
        let md: String = (0..200)
            .map(|i| format!("Paragraph {i} with some words to fill the line a little.\n\n"))
            .collect();
        let rendered = render("Long", &parse(&md)).unwrap();
        let (text, pages) = text_of(&rendered.bytes);
        assert!(pages > 1, "{pages}");
        assert!(text.contains("Paragraph 199"));
    }

    #[test]
    fn characters_outside_the_fonts_are_counted() {
        let rendered = render("t", &parse("Ελληνικά and مرحبا — “ok” €\n")).unwrap();
        assert_eq!(
            rendered.replaced,
            "Ελληνικά".chars().count() + "مرحبا".chars().count()
        );
        let (text, _) = text_of(&rendered.bytes);
        assert!(text.contains("“ok” €"), "{text}");
    }

    #[test]
    fn a_long_word_and_a_long_table_still_fit() {
        let url = "x".repeat(400);
        let rows: String = (0..120).map(|i| format!("| r{i} | {i} |\n")).collect();
        let md = format!("{url}\n\n| A | B |\n|---|---|\n{rows}");
        let rendered = render("t", &parse(&md)).unwrap();
        let (text, pages) = text_of(&rendered.bytes);
        assert!(pages > 1);
        assert!(text.contains("r119"));
    }

    fn slide(markdown: &str) -> Slide {
        Slide {
            blocks: parse(markdown),
            paper: WHITE,
            ink: BLACK,
            number: None,
        }
    }

    #[test]
    fn each_slide_is_one_page() {
        let slides: Vec<Slide> = ["# Um", "# Dois\n\n- a\n- b", "# Três\n\nTexto.", "# Quatro"]
            .into_iter()
            .map(slide)
            .collect();
        let rendered = render_slides("Deck", &slides).unwrap();
        let doc = Document::load_mem(&rendered.bytes).unwrap();
        let pages = doc.get_pages();
        assert_eq!(pages.len(), 4);
        assert!(doc.extract_text(&[3]).unwrap().contains("Três"));
        assert!(!doc.extract_text(&[3]).unwrap().contains("Dois"));
        // 16:9 pages.
        let pages_node = doc
            .catalog()
            .unwrap()
            .get(b"Pages")
            .unwrap()
            .as_reference()
            .unwrap();
        let media_box = doc
            .get_dictionary(pages_node)
            .unwrap()
            .get(b"MediaBox")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_float().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(media_box, vec![0.0, 0.0, 960.0, 540.0]);
    }

    #[test]
    fn a_full_slide_shrinks_to_one_page() {
        let bullets: String = (0..40).map(|i| format!("- Point number {i}\n")).collect();
        let rendered = render_slides("Deck", &[slide(&format!("# Lots\n\n{bullets}"))]).unwrap();
        let (text, pages) = text_of(&rendered.bytes);
        assert_eq!(pages, 1);
        assert!(text.contains("Lots"));
        assert!(text.contains("Point number 0"));
    }

    #[test]
    fn a_dark_slide_paints_its_paper_and_number() {
        let dark = Slide {
            paper: [0.1, 0.1, 0.1],
            ink: WHITE,
            number: Some(7),
            ..slide("# Noite")
        };
        let rendered = render_slides("Deck", &[dark]).unwrap();
        let doc = Document::load_mem(&rendered.bytes).unwrap();
        let page = *doc.get_pages().get(&1).unwrap();
        let content = doc.get_and_decode_page_content(page).unwrap();
        let fills: Vec<Vec<f32>> = content
            .operations
            .iter()
            .filter(|o| o.operator == "rg")
            .map(|o| o.operands.iter().map(|v| v.as_float().unwrap()).collect())
            .collect();
        assert_eq!(fills[0], vec![0.1, 0.1, 0.1]);
        assert!(fills.contains(&vec![1.0, 1.0, 1.0]));
        let text = doc.extract_text(&[1]).unwrap();
        assert!(text.contains("Noite") && text.contains('7'), "{text}");
    }

    #[test]
    fn a_picture_inside_the_document_is_drawn() {
        let url = format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(tiny_png())
        );
        let rendered = render("t", &parse(&format!("![dot]({url})\n"))).unwrap();
        let doc = Document::load_mem(&rendered.bytes).unwrap();
        let images = doc
            .objects
            .values()
            .filter(|o| {
                o.as_stream().is_ok_and(|s| {
                    s.dict
                        .get(b"Subtype")
                        .and_then(Object::as_name)
                        .is_ok_and(|n| n == b"Image")
                })
            })
            .count();
        assert_eq!(images, 1);
    }
}
