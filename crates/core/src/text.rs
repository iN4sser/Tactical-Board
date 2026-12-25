//! Text shaping for every script the app supports, including right-to-left Arabic.
use crate::geom::{Pt, pt};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use std::sync::{Arc, OnceLock};
use unicode_bidi::{BidiInfo, Level};

pub const LATIN: &[u8] = include_bytes!("../../../assets/fonts/Barlow-Medium.ttf");
pub const LATIN_BOLD: &[u8] = include_bytes!("../../../assets/fonts/Barlow-Bold.ttf");
pub const CONDENSED: &[u8] = include_bytes!("../../../assets/fonts/BarlowCondensed-Bold.ttf");
pub const ARABIC: &[u8] = include_bytes!("../../../assets/fonts/Tajawal-Medium.ttf");
pub const ARABIC_BOLD: &[u8] = include_bytes!("../../../assets/fonts/Tajawal-Bold.ttf");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Font {
    #[default]
    Regular,
    Bold,
    /// Shirt numbers and headings.
    Condensed,
}

struct Face {
    shaper: harfrust::Font,
    font: FontRef<'static>,
    upem: f32,
}

fn faces() -> &'static [Face; 5] {
    static F: OnceLock<[Face; 5]> = OnceLock::new();
    F.get_or_init(|| {
        [LATIN, LATIN_BOLD, CONDENSED, ARABIC, ARABIC_BOLD].map(|data| {
            let font = FontRef::new(data).expect("bundled font");
            let blob: harfrust::font::Blob = harfrust::font::Blob::from(Arc::new(data) as Arc<dyn AsRef<[u8]> + Send + Sync>);
            Face {
                shaper: harfrust::Font::new(blob, 0).expect("bundled font"),
                upem: font.metrics(Size::unscaled(), LocationRef::default()).units_per_em as f32,
                font,
            }
        })
    })
}

impl Font {
    fn pair(self) -> (usize, usize) {
        match self {
            Font::Regular => (0, 3),
            Font::Bold => (1, 4),
            Font::Condensed => (2, 4),
        }
    }
    fn pick(self, c: char) -> usize {
        let (a, b) = self.pair();
        let has = |i: usize| faces()[i].font.charmap().map(c).is_some();
        if !has(a) && has(b) { b } else { a }
    }
}

pub fn is_rtl(text: &str) -> bool {
    BidiInfo::new(text, None).paragraphs.first().is_some_and(|p| p.level.is_rtl())
}

pub fn is_arabic(c: char) -> bool {
    ('\u{0590}'..='\u{08FF}').contains(&c)
}

/// Brackets face the other way in right-to-left text.
pub fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        _ => c,
    }
}

/// Split one line into (text, face, right-to-left) pieces in the order they appear on screen.
fn pieces(line: &str, font: Font, base_rtl: Option<bool>) -> Vec<(String, usize, bool)> {
    if line.is_empty() {
        return vec![];
    }
    let base = base_rtl.map(|r| if r { Level::rtl() } else { Level::ltr() });
    let info = BidiInfo::new(line, base);
    let Some(para) = info.paragraphs.first() else { return vec![] };
    let (levels, runs) = info.visual_runs(para, para.range.clone());
    let mut out = vec![];
    for run in runs {
        let rtl = levels[run.start].is_rtl();
        let mut segs: Vec<(String, usize, bool)> = vec![];
        for c in line[run].chars() {
            let face = font.pick(c);
            // Combining marks belong to the letter before them.
            let mark = ('\u{064B}'..='\u{0652}').contains(&c);
            match segs.last_mut() {
                Some((s, f, _)) if *f == face || mark => s.push(c),
                _ => segs.push((c.to_string(), face, rtl)),
            }
        }
        if rtl {
            segs.reverse();
        }
        out.extend(segs);
    }
    out
}

/// Reading direction of each paragraph: true for right to left.
pub fn base_directions(text: &str) -> Vec<bool> {
    text.split('\n').map(is_rtl).collect()
}

/// Words and spaces of one line in the order they appear on screen, as ranges of
/// character indices, each with whether its letters run right to left.
pub fn visual_units(line: &str, base_rtl: bool) -> Vec<(std::ops::Range<usize>, bool)> {
    let info = BidiInfo::new(line, Some(if base_rtl { Level::rtl() } else { Level::ltr() }));
    let Some(para) = info.paragraphs.first() else { return vec![] };
    let (levels, runs) = info.visual_runs(para, para.range.clone());
    let mut out = vec![];
    for run in runs {
        let rtl = levels[run.start].is_rtl();
        let first = line[..run.start].chars().count();
        let mut units: Vec<(std::ops::Range<usize>, bool)> = vec![];
        let mut last_space = true;
        for (i, c) in line[run].chars().enumerate() {
            // Punctuation and digits next to Arabic letters are placed one by one.
            let space = if rtl { !is_arabic(c) } else { c.is_whitespace() };
            match units.last_mut() {
                Some((r, _)) if !space && !last_space => r.end += 1,
                _ => units.push((first + i..first + i + 1, rtl)),
            }
            last_space = space;
        }
        if rtl {
            units.reverse();
        }
        out.extend(units);
    }
    out
}

/// Reorder a line so that a widget without bidi support (egui) shows it correctly.
/// egui shapes each Arabic word itself, so letters stay in logical order.
pub fn visual(line: &str) -> String {
    if line.is_ascii() || !line.chars().any(|c| ('\u{0590}'..='\u{08FF}').contains(&c)) {
        return line.to_string();
    }
    let arabic = Font::Regular.pair().1;
    pieces(line, Font::Regular, None)
        .into_iter()
        .map(|(s, face, rtl)| {
            if rtl && face != arabic { s.chars().rev().map(mirror).collect() } else { s }
        })
        .collect()
}

pub struct Glyph {
    face: usize,
    id: GlyphId,
    pub x: f32,
    y: f32,
}

pub struct Line {
    pub glyphs: Vec<Glyph>,
    pub width: f32,
    size: f32,
}

pub fn layout(text: &str, font: Font, size: f32) -> Line {
    let mut line = Line { glyphs: vec![], width: 0.0, size };
    for (s, face, rtl) in pieces(text, font, None) {
        let f = &faces()[face];
        let k = size / f.upem;
        let mut buf = harfrust::Buffer::new();
        buf.push_str(&s);
        buf.set_direction(if rtl {
            harfrust::Direction::RightToLeft
        } else {
            harfrust::Direction::LeftToRight
        });
        buf.guess_segment_properties();
        let sf = harfrust::ShaperFont::new(&f.shaper);
        if harfrust::shape(&sf, &mut buf, harfrust::ShapeOptions::new()).is_err() {
            continue;
        }
        for (g, p) in buf.glyph_infos().iter().zip(buf.glyph_positions()) {
            line.glyphs.push(Glyph {
                face,
                id: GlyphId::new(g.glyph_id),
                x: line.width + p.x_offset as f32 * k,
                y: p.y_offset as f32 * k,
            });
            line.width += p.x_advance as f32 * k;
        }
    }
    line
}

pub fn width(text: &str, font: Font, size: f32) -> f32 {
    layout(text, font, size).width
}

#[derive(Clone, Copy, Debug)]
pub enum Seg {
    Move(Pt),
    Line(Pt),
    Quad(Pt, Pt),
    Cubic(Pt, Pt, Pt),
    Close,
}

struct Pen<'a> {
    out: &'a mut Vec<Seg>,
    at: Pt,
}
impl Pen<'_> {
    fn p(&self, x: f32, y: f32) -> Pt {
        pt(self.at.x + x, self.at.y - y)
    }
}
impl OutlinePen for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = self.p(x, y);
        self.out.push(Seg::Move(p));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.p(x, y);
        self.out.push(Seg::Line(p));
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        let s = Seg::Quad(self.p(a, b), self.p(x, y));
        self.out.push(s);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        let s = Seg::Cubic(self.p(a, b), self.p(c, d), self.p(x, y));
        self.out.push(s);
    }
    fn close(&mut self) {
        self.out.push(Seg::Close);
    }
}

impl Line {
    /// Glyph outlines with the line's vertical middle at `at.y`. `align`: 0 left, 0.5 centre, 1 right.
    pub fn outline(&self, at: Pt, align: f32) -> Vec<Seg> {
        let mut out = vec![];
        let base = at + pt(-self.width * align, self.size * 0.35);
        for g in &self.glyphs {
            if let Some(o) = faces()[g.face].font.outline_glyphs().get(g.id) {
                let mut pen = Pen { out: &mut out, at: base + pt(g.x, -g.y) };
                let _ = o.draw(
                    DrawSettings::unhinted(Size::new(self.size), LocationRef::default()),
                    &mut pen,
                );
            }
        }
        out
    }
}

/// Break text into lines no wider than `max`, honouring line breaks in the text.
pub fn wrap(text: &str, font: Font, size: f32, max: f32) -> Vec<String> {
    let mut out = vec![];
    for para in text.split('\n') {
        let mut cur = String::new();
        for word in para.split_whitespace() {
            let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if !cur.is_empty() && width(&next, font, size) > max {
                out.push(std::mem::replace(&mut cur, word.to_string()));
            } else {
                cur = next;
            }
            // A single word wider than the column is cut rather than overflowing the page.
            while width(&cur, font, size) > max && cur.chars().count() > 1 {
                let mut head = cur.clone();
                while head.chars().count() > 1 && width(&head, font, size) > max {
                    head.pop();
                }
                let rest = cur[head.len()..].to_string();
                out.push(head);
                cur = rest;
            }
        }
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_words_are_reordered_for_display() {
        assert_eq!(visual("Play"), "Play");
        assert_eq!(visual("لوحة جديدة"), "جديدة لوحة");
        // Digits and brackets keep their reading order.
        assert_eq!(visual("لوحة 12 (كرة)"), "(كرة) 12 لوحة");
    }

    #[test]
    fn arabic_letters_join() {
        // Shaped together the word is narrower than its isolated letters.
        let word = width("ملعب", Font::Regular, 20.0);
        let apart: f32 = "ملعب".chars().map(|c| width(&c.to_string(), Font::Regular, 20.0)).sum();
        assert!(word > 0.0 && word < apart * 0.95, "{word} {apart}");
    }

    #[test]
    fn every_supported_language_has_glyphs() {
        for s in ["Añ ¿ç ã é ß ü è Œ œ ì €", "ابتثجحخدذرزسشصضطظعغفقكلمنهويءآأإؤئىة؟،"] {
            for c in s.chars().filter(|c| *c != ' ') {
                for f in [Font::Regular, Font::Bold, Font::Condensed] {
                    assert!(faces()[f.pick(c)].font.charmap().map(c).is_some(), "{c}");
                }
            }
        }
    }

    #[test]
    fn wrap_never_exceeds_the_column() {
        let t = "Press high after losing the ball\nSupercalifragilisticexpialidocious";
        let l = wrap(t, Font::Regular, 12.0, 80.0);
        assert!(l.len() > 3 && l.iter().all(|s| width(s, Font::Regular, 12.0) <= 80.0));
        assert_eq!(l.concat().replace(' ', ""), t.replace([' ', '\n'], ""));
    }
}
