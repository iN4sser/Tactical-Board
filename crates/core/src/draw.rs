//! The display list. A board is drawn once into this list; the screen, PNG, video and PDF
//! back ends all paint the same list, so exports always match the editor.
use crate::geom::{Pt, pt};
use crate::model::Color;
use crate::text::Font;

#[derive(Clone, Debug)]
pub enum Prim {
    Fill { pts: Vec<Pt>, color: Color },
    Line { pts: Vec<Pt>, closed: bool, width: f32, color: Color },
    Disc { c: Pt, r: f32, color: Color },
    Text { at: Pt, size: f32, text: String, color: Color, font: Font, align: f32 },
    Image { key: String, c: Pt, half: Pt, rot: f32, round: bool, alpha: f32 },
    /// Limit following primitives to a rectangle, or lift the limit.
    Clip(Option<[f32; 4]>),
}

impl Prim {
    /// Move and scale, used to place a board inside a printed page.
    pub fn place(&mut self, at: Pt, k: f32) {
        let f = |p: &mut Pt| *p = at + *p * k;
        match self {
            Prim::Fill { pts, .. } => pts.iter_mut().for_each(f),
            Prim::Line { pts, width, .. } => {
                pts.iter_mut().for_each(f);
                *width *= k;
            }
            Prim::Disc { c, r, .. } => {
                f(c);
                *r *= k;
            }
            Prim::Text { at: p, size, .. } => {
                f(p);
                *size *= k;
            }
            Prim::Image { c, half, .. } => {
                f(c);
                *half = *half * k;
            }
            Prim::Clip(Some(r)) => {
                let (a, b) = (at + pt(r[0], r[1]) * k, at + pt(r[2], r[3]) * k);
                *r = [a.x, a.y, b.x, b.y];
            }
            Prim::Clip(None) => {}
        }
    }
}

/// Outline of two circles joined together: a limb, a post or a round-ended bar.
pub fn capsule(a: Pt, ra: f32, b: Pt, rb: f32) -> Vec<Pt> {
    let d = b.dist(a);
    if d <= (ra - rb).abs() + 1e-3 {
        let (c, r) = if ra > rb { (a, ra) } else { (b, rb) };
        return crate::geom::circle(c, r, 20);
    }
    let h = (b - a).angle();
    let open = ((ra - rb) / d).clamp(-1.0, 1.0).acos();
    let mut p = vec![];
    for i in 0..=8 {
        p.push(crate::geom::polar(b, rb, h - open + 2.0 * open * i as f32 / 8.0));
    }
    let back = std::f32::consts::TAU - 2.0 * open;
    for i in 0..=8 {
        p.push(crate::geom::polar(a, ra, h + open + back * i as f32 / 8.0));
    }
    p
}
