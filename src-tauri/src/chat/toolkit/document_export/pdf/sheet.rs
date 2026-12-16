//! The page the PDF layout writes on and its look: A4 for a document, a 16:9 slide for a
//! presentation (design D4 of `presentation-artifact`).

/// A4, in points.
const PAGE_W: f32 = 595.28;
const PAGE_H: f32 = 841.89;
/// 2 cm.
const MARGIN: f32 = 56.69;

pub(super) const BLACK: [f32; 3] = [0.0, 0.0, 0.0];
pub(super) const WHITE: [f32; 3] = [1.0, 1.0, 1.0];

/// The page the layout writes on and its look: A4 for a document, a 16:9 slide for a
/// presentation (design D4 of `presentation-artifact`).
#[derive(Clone, Copy, Debug)]
pub(super) struct Sheet {
    pub(super) w: f32,
    pub(super) h: f32,
    pub(super) margin_x: f32,
    pub(super) margin_y: f32,
    /// Every size (type, indents, gaps) is multiplied by this.
    pub(super) scale: f32,
    pub(super) paper: [f32; 3],
    pub(super) ink: [f32; 3],
    /// Whether text past the bottom goes on to a new page (a document) or is cut (a slide).
    pub(super) flows: bool,
}

pub(super) const A4: Sheet = Sheet {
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
    pub(super) fn text_w(&self) -> f32 {
        self.w - 2.0 * self.margin_x
    }

    pub(super) fn content_h(&self) -> f32 {
        self.h - 2.0 * self.margin_y
    }

    /// The band behind code and table headers: a little ink on the paper, so it reads on a dark
    /// slide as on a white page (on white it is the 0.93 grey documents always had).
    pub(super) fn shade(&self) -> [f32; 3] {
        mix(self.paper, self.ink, 0.07)
    }
}

/// `a` moved towards `b` by `t`.
pub(super) fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
