//! The PDF standard fonts the export writes with, and the WinAnsi encoding they use: which
//! face a span is in, how wide its text is, and which characters it can show at all.

use super::super::blocks::Style;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Face {
    Regular,
    Bold,
    Italic,
    BoldItalic,
    Mono,
}

pub(super) const FACES: [Face; 5] = [
    Face::Regular,
    Face::Bold,
    Face::Italic,
    Face::BoldItalic,
    Face::Mono,
];

impl Face {
    pub(super) fn of(style: Style, bold: bool) -> Face {
        match (style.code, style.bold || bold, style.italic) {
            (true, _, _) => Face::Mono,
            (false, true, true) => Face::BoldItalic,
            (false, true, false) => Face::Bold,
            (false, false, true) => Face::Italic,
            (false, false, false) => Face::Regular,
        }
    }

    pub(super) fn resource(self) -> &'static str {
        match self {
            Face::Regular => "F1",
            Face::Bold => "F2",
            Face::Italic => "F3",
            Face::BoldItalic => "F4",
            Face::Mono => "F5",
        }
    }

    pub(super) fn base_font(self) -> &'static str {
        match self {
            Face::Regular => "Helvetica",
            Face::Bold => "Helvetica-Bold",
            Face::Italic => "Helvetica-Oblique",
            Face::BoldItalic => "Helvetica-BoldOblique",
            Face::Mono => "Courier",
        }
    }

    /// The advance of WinAnsi byte `b` at `size` points.
    pub(super) fn advance(self, b: u8, size: f32) -> f32 {
        let thousandths = match self {
            Face::Mono => super::metrics::MONO,
            Face::Regular | Face::Italic => super::metrics::REGULAR[usize::from(b.max(32)) - 32],
            Face::Bold | Face::BoldItalic => super::metrics::BOLD[usize::from(b.max(32)) - 32],
        };
        f32::from(thousandths) * size / 1000.0
    }

    pub(super) fn width(self, bytes: &[u8], size: f32) -> f32 {
        bytes.iter().map(|b| self.advance(*b, size)).sum()
    }
}

/// The WinAnsi byte for `c`: Latin-1 and the typographic marks in 0x80 to 0x9F.
pub(super) fn winansi(c: char) -> Option<u8> {
    let code = u32::from(c);
    if (0x20..=0x7E).contains(&code) || (0xA0..=0xFF).contains(&code) {
        return u8::try_from(code).ok();
    }
    Some(match c {
        '€' => 0x80,
        '‚' => 0x82,
        'ƒ' => 0x83,
        '„' => 0x84,
        '…' => 0x85,
        '†' => 0x86,
        '‡' => 0x87,
        'ˆ' => 0x88,
        '‰' => 0x89,
        'Š' => 0x8A,
        '‹' => 0x8B,
        'Œ' => 0x8C,
        'Ž' => 0x8E,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '˜' => 0x98,
        '™' => 0x99,
        'š' => 0x9A,
        '›' => 0x9B,
        'œ' => 0x9C,
        'ž' => 0x9E,
        'Ÿ' => 0x9F,
        // Near equivalents WinAnsi lacks.
        '\u{2010}' | '\u{2011}' | '\u{2212}' => b'-',
        '\u{2002}'..='\u{200A}' | '\u{202F}' => b' ',
        _ => return None,
    })
}

/// Characters with no glyph at all, dropped rather than counted.
pub(super) fn invisible(c: char) -> bool {
    matches!(
        c,
        '\u{200B}'..='\u{200F}' | '\u{2060}' | '\u{FEFF}' | '\u{FE0F}'
    ) || c.is_control()
}
