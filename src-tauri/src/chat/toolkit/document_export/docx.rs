//! A document's blocks as a Word file, written with `docx-rs` (decision B10; design D3 of
//! `document-export`): Word's own heading styles, numbering for lists, real tables and
//! hyperlinks, so the file is as editable as one typed in Word.

use docx_rs::{
    AbstractNumbering, BorderType, BreakType, Docx, Hyperlink, HyperlinkType, IndentLevel, Level,
    LevelJc, LevelOverride, LevelText, LineSpacing, NumberFormat, Numbering, NumberingId,
    Paragraph, ParagraphBorder, ParagraphBorderPosition, Pic, Run, RunFonts, Shading,
    SpecialIndentType, Start, Style, StyleType, Table, TableCell, TableRow, WidthType,
};

use super::blocks::{picture, Block, Inline, Span};
use crate::chat::error::ChatError;

/// docx-rs adds a numbering of its own with id 1; ours start after it.
const BULLETS: usize = 2;
const DECIMALS: usize = 3;
/// The A4 text width docx-rs's default margins leave, in twentieths of a point.
const TEXT_WIDTH_TWIPS: usize = 11906 - 2 * 1440;
/// The same width in EMU, the unit of picture sizes (1 twip = 635 EMU).
const TEXT_WIDTH_EMU: u32 = TEXT_WIDTH_TWIPS as u32 * 635;
/// A pixel at 96 dpi, in EMU.
const EMU_PER_PX: u32 = 9525;
/// Indentation of one list or quote level.
const INDENT: i32 = 720;
const MONO: &str = "Courier New";
const LINK_BLUE: &str = "0563C1";

pub(super) fn render(blocks: &[Block]) -> Result<Vec<u8>, ChatError> {
    let mut writer = Writer {
        docx: styles(Docx::new()),
        next_numbering: DECIMALS + 1,
    };
    for block in blocks {
        writer.block(block, Context::default());
    }
    let mut out = std::io::Cursor::new(Vec::new());
    writer
        .docx
        .build()
        .pack(&mut out)
        .map_err(|e| ChatError::Invalid(format!("The Word file could not be written: {e}")))?;
    Ok(out.into_inner())
}

/// Where a block sits: inside how many lists and quotes.
#[derive(Clone, Copy, Default)]
struct Context {
    /// The nesting depth of the list item it is in, if any.
    list_depth: Option<usize>,
    quote: usize,
}

impl Context {
    /// The left indentation of a block that is not the first paragraph of a list item.
    fn indent(self) -> Option<i32> {
        let levels = self.list_depth.map_or(0, |d| d + 1) + self.quote;
        (levels > 0).then(|| INDENT * levels as i32)
    }
}

struct Writer {
    docx: Docx,
    next_numbering: usize,
}

impl Writer {
    fn add(&mut self, paragraph: Paragraph) {
        let docx = std::mem::take(&mut self.docx);
        self.docx = docx.add_paragraph(paragraph);
    }

    fn block(&mut self, block: &Block, at: Context) {
        match block {
            Block::Heading(level, inlines) => {
                let style = format!("Heading{}", (*level).clamp(1, 6));
                self.add(inline_runs(Paragraph::new().style(&style), inlines));
            }
            Block::Paragraph(inlines) => {
                let p = if at.quote > 0 {
                    Paragraph::new().style("Quote")
                } else {
                    Paragraph::new()
                };
                self.add(inline_runs(indented(p, at.indent()), inlines));
            }
            Block::Quote(blocks) => {
                let inner = Context {
                    quote: at.quote + 1,
                    ..at
                };
                for b in blocks {
                    self.block(b, inner);
                }
            }
            Block::List { start, items } => self.list(*start, items, at),
            Block::Code(text) => {
                for line in text.split('\n') {
                    let p = Paragraph::new()
                        .style("Code")
                        .add_run(Run::new().add_text(line.replace('\t', "    ")));
                    self.add(indented(p, at.indent()));
                }
            }
            Block::Table { head, rows } => self.table(head, rows),
            Block::Rule => {
                let mut p = Paragraph::new();
                p.property = p.property.set_border(
                    ParagraphBorder::new(ParagraphBorderPosition::Bottom)
                        .val(BorderType::Single)
                        .size(6)
                        .color("999999"),
                );
                self.add(p);
            }
        }
    }

    /// Each list is its own Word numbering, so a numbered list starts at its own number and a
    /// later list does not continue an earlier one's count.
    fn list(&mut self, start: Option<u64>, items: &[Vec<Block>], at: Context) {
        let depth = at.list_depth.map_or(0, |d| d + 1).min(8);
        let id = self.next_numbering;
        self.next_numbering += 1;
        let numbering = match start {
            Some(first) => Numbering::new(id, DECIMALS)
                .add_override(LevelOverride::new(depth).start(first as usize)),
            None => Numbering::new(id, BULLETS),
        };
        let docx = std::mem::take(&mut self.docx);
        self.docx = docx.add_numbering(numbering);
        let inside = Context {
            list_depth: Some(depth),
            ..at
        };
        for item in items {
            let mut numbered = false;
            for block in item {
                match block {
                    Block::Paragraph(inlines) if !numbered => {
                        numbered = true;
                        let p = Paragraph::new()
                            .numbering(NumberingId::new(id), IndentLevel::new(depth));
                        let p = if at.quote > 0 { p.style("Quote") } else { p };
                        self.add(inline_runs(p, inlines));
                    }
                    other => self.block(other, inside),
                }
            }
        }
    }

    fn table(&mut self, head: &[Vec<Inline>], rows: &[Vec<Vec<Inline>>]) {
        let columns = rows
            .iter()
            .map(Vec::len)
            .chain([head.len()])
            .max()
            .unwrap_or(0)
            .max(1);
        let width = TEXT_WIDTH_TWIPS / columns;
        let row = |cells: &[Vec<Inline>], header: bool| {
            let cells = (0..columns)
                .map(|i| {
                    let inlines = cells.get(i).map_or(&[][..], Vec::as_slice);
                    let p = if header {
                        inline_runs_bold(Paragraph::new(), inlines)
                    } else {
                        inline_runs(Paragraph::new(), inlines)
                    };
                    let cell = TableCell::new()
                        .add_paragraph(p)
                        .width(width, WidthType::Dxa);
                    if header {
                        cell.shading(Shading::new().fill("E7E6E6"))
                    } else {
                        cell
                    }
                })
                .collect();
            TableRow::new(cells)
        };
        let mut table_rows = Vec::new();
        if !head.is_empty() {
            table_rows.push(row(head, true));
        }
        table_rows.extend(rows.iter().map(|r| row(r, false)));
        let table = Table::new(table_rows).set_grid(vec![width; columns]);
        let docx = std::mem::take(&mut self.docx);
        // A paragraph after the table, or Word joins two tables that follow each other.
        self.docx = docx.add_table(table).add_paragraph(Paragraph::new());
    }
}

fn indented(p: Paragraph, left: Option<i32>) -> Paragraph {
    match left {
        Some(left) => p.indent(Some(left), None, None, None),
        None => p,
    }
}

fn styled_run(span: &Span, force_bold: bool) -> Run {
    let mut run = Run::new().add_text(&span.text);
    if span.style.bold || force_bold {
        run = run.bold();
    }
    if span.style.italic {
        run = run.italic();
    }
    if span.style.strike {
        run = run.strike();
    }
    if span.style.code {
        run = run.fonts(RunFonts::new().ascii(MONO).hi_ansi(MONO).cs(MONO));
    }
    run
}

fn link(p: Paragraph, url: &str, run: Run) -> Paragraph {
    let run = run.color(LINK_BLUE).underline("single");
    let hyperlink = match url.strip_prefix('#') {
        Some(anchor) => Hyperlink::new(anchor, HyperlinkType::Anchor),
        None => Hyperlink::new(url, HyperlinkType::External),
    };
    p.add_hyperlink(hyperlink.add_run(run))
}

fn inline_runs(p: Paragraph, inlines: &[Inline]) -> Paragraph {
    runs(p, inlines, false)
}

fn inline_runs_bold(p: Paragraph, inlines: &[Inline]) -> Paragraph {
    runs(p, inlines, true)
}

fn runs(mut p: Paragraph, inlines: &[Inline], bold: bool) -> Paragraph {
    for inline in inlines {
        p = match inline {
            Inline::Text(span) => {
                let run = styled_run(span, bold);
                match &span.link {
                    Some(url) => link(p, url, run),
                    None => p.add_run(run),
                }
            }
            Inline::Break => p.add_run(Run::new().add_break(BreakType::TextWrapping)),
            Inline::Image { alt, url } => match picture(url) {
                Some(pic) => {
                    let (mut w, mut h) = (pic.width * EMU_PER_PX, pic.height * EMU_PER_PX);
                    if w > TEXT_WIDTH_EMU {
                        h = (u64::from(h) * u64::from(TEXT_WIDTH_EMU) / u64::from(w)) as u32;
                        w = TEXT_WIDTH_EMU;
                    }
                    let pic = Pic::new_with_dimensions(pic.png, pic.width, pic.height).size(w, h);
                    p.add_run(Run::new().add_image(pic))
                }
                None => {
                    // An address is never fetched: the description, linked to it.
                    let text = if alt.trim().is_empty() { url } else { alt };
                    let run = Run::new().add_text(text).italic();
                    if url.is_empty() || url.starts_with("data:") {
                        p.add_run(run)
                    } else {
                        link(p, url, run)
                    }
                }
            },
        };
    }
    p
}

/// The bullet shown at each nesting level, cycling.
const BULLET_MARKS: [&str; 3] = ["•", "◦", "▪"];

/// Word's heading styles by their built-in names (so the navigation pane and a table of
/// contents find them), a quote and a code style, and the two list numberings.
fn styles(docx: Docx) -> Docx {
    const SIZES: [usize; 6] = [40, 32, 27, 24, 22, 22];
    let mut docx = docx
        .default_fonts(RunFonts::new().ascii("Calibri").hi_ansi("Calibri"))
        .default_size(22)
        .default_line_spacing(LineSpacing::new().after(120));
    for (i, size) in SIZES.iter().enumerate() {
        let n = i + 1;
        docx = docx.add_style(
            Style::new(format!("Heading{n}"), StyleType::Paragraph)
                .name(format!("heading {n}"))
                .based_on("Normal")
                .next("Normal")
                .q_format(true)
                .bold()
                .size(*size)
                .outline_lvl(i)
                .line_spacing(LineSpacing::new().before(240).after(80)),
        );
    }
    docx = docx
        .add_style(
            Style::new("Quote", StyleType::Paragraph)
                .name("Quote")
                .based_on("Normal")
                .q_format(true)
                .italic()
                .color("555555")
                .indent(Some(INDENT), None, None, None),
        )
        .add_style(
            Style::new("Code", StyleType::Paragraph)
                .name("Code")
                .based_on("Normal")
                .fonts(RunFonts::new().ascii(MONO).hi_ansi(MONO).cs(MONO))
                .size(19)
                .line_spacing(LineSpacing::new().before(0).after(0)),
        );
    let level = |l: usize, format: &str, text: String| {
        Level::new(
            l,
            Start::new(1),
            NumberFormat::new(format),
            LevelText::new(text),
            LevelJc::new("left"),
        )
        .indent(
            Some(INDENT * (l as i32 + 1)),
            Some(SpecialIndentType::Hanging(360)),
            None,
            None,
        )
    };
    let mut bullets = AbstractNumbering::new(BULLETS);
    let mut decimals = AbstractNumbering::new(DECIMALS);
    for l in 0..9 {
        bullets = bullets.add_level(level(l, "bullet", BULLET_MARKS[l % 3].into()));
        decimals = decimals.add_level(level(l, "decimal", format!("%{}.", l + 1)));
    }
    docx.add_abstract_numbering(bullets)
        .add_abstract_numbering(decimals)
}

#[cfg(test)]
mod tests {
    use super::super::blocks::{parse, tiny_png, RICH};
    use super::*;
    use base64::Engine as _;
    use std::io::Read as _;

    fn part(docx: &[u8], name: &str) -> String {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(docx)).expect("a ZIP package");
        let mut text = String::new();
        zip.by_name(name)
            .unwrap_or_else(|_| panic!("no {name}"))
            .read_to_string(&mut text)
            .unwrap();
        text
    }

    fn names(docx: &[u8]) -> Vec<String> {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(docx)).unwrap();
        (0..zip.len())
            .map(|i| zip.by_index(i).unwrap().name().unwrap().to_string())
            .collect()
    }

    #[test]
    fn a_rich_document_keeps_its_structure() {
        let docx = render(&parse(RICH)).unwrap();
        let all = names(&docx);
        for name in [
            "word/document.xml",
            "word/styles.xml",
            "word/numbering.xml",
            "[Content_Types].xml",
        ] {
            assert!(all.iter().any(|n| n == name), "{name} missing from {all:?}");
        }
        let doc = part(&docx, "word/document.xml");
        assert!(
            doc.contains(r#"<w:pStyle w:val="Heading1" />"#)
                || doc.contains(r#"<w:pStyle w:val="Heading1"/>"#),
            "{doc}"
        );
        assert!(doc.contains(r#"w:val="Heading2""#));
        assert!(doc.contains("Relatório anual"));
        // List paragraphs at two levels, and the numbered list's own numbering.
        assert!(doc.contains(r#"<w:ilvl w:val="0""#));
        assert!(doc.contains(r#"<w:ilvl w:val="1""#));
        // The table and its header row.
        assert!(doc.contains("<w:tbl>"));
        let table = &doc[doc.find("<w:tbl>").unwrap()..];
        let first_row = &table[..table.find("</w:tr>").unwrap()];
        assert!(
            first_row.contains("Nome")
                && first_row.contains("Valor")
                && first_row.contains("<w:b ")
        );
        assert!(table.contains("Beta"));
        // Bold, italic and monospace runs; a hyperlink; quote and code styles.
        assert!(doc.contains("<w:b ") || doc.contains("<w:b/>"));
        assert!(doc.contains("<w:i ") || doc.contains("<w:i/>"));
        assert!(doc.contains("Courier New"));
        assert!(doc.contains("<w:hyperlink"));
        assert!(doc.contains(r#"w:val="Quote""#));
        assert!(doc.contains(r#"w:val="Code""#));
        assert!(
            doc.contains(r#"xml:space="preserve">    indented();"#),
            "{doc}"
        );
        // The image at an address is its description, linked.
        assert!(doc.contains("Gráfico"));
        let rels = part(&docx, "word/_rels/document.xml.rels");
        assert!(rels.contains("https://example.com/a"));
        assert!(rels.contains("https://example.com/g.png"));
        // Heading styles by Word's built-in names; the numbered list starts at 3.
        let styles = part(&docx, "word/styles.xml");
        assert!(styles.contains(r#"w:styleId="Heading1""#) && styles.contains("heading 1"));
        let numbering = part(&docx, "word/numbering.xml");
        assert!(
            numbering.contains(r#"<w:startOverride w:val="3""#),
            "{numbering}"
        );
        assert!(
            numbering.contains(r#"w:val="bullet""#) && numbering.contains(r#"w:val="decimal""#)
        );
    }

    #[test]
    fn a_picture_inside_the_document_is_embedded() {
        let url = format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(tiny_png())
        );
        let docx = render(&parse(&format!("Before\n\n![dot]({url})\n"))).unwrap();
        assert!(
            names(&docx).iter().any(|n| n.starts_with("word/media/")),
            "{:?}",
            names(&docx)
        );
        assert!(part(&docx, "word/document.xml").contains("<w:drawing>"));
    }
}
