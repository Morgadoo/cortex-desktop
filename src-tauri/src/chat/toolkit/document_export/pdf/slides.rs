//! A presentation's slides as PDF pages (design D4 of `presentation-artifact`): each slide laid
//! out by the document layout on a 16:9 sheet, shrunk until it fits one page, centred vertically
//! and painted in the slide's colours.

use lopdf::{Object, StringFormat};

use super::super::blocks::Block;
use super::fonts::Face;
use super::sheet::{mix, Sheet, BLACK, WHITE};
use super::{assemble, op, reals, Ctx, Layout, Page, Rendered};
use crate::chat::error::ChatError;

/// One slide of a presentation to write: its blocks and its look.
pub(in crate::chat::toolkit::document_export) struct Slide {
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
pub(in crate::chat::toolkit::document_export) fn render_slides(
    title: &str,
    slides: &[Slide],
) -> Result<Rendered, ChatError> {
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
