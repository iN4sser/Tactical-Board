//! Printable documents: session plans, boards, line-ups and squad lists on A4.
use crate::anim::still;
use crate::draw::Prim;
use crate::geom::{Pt, pt};
use crate::model::*;
use crate::pdf::Page;
use crate::scene::{Opts, badge, ground, objects};
use crate::text::{Font, wrap};
use crate::view::{View, visible};

const W: f32 = 595.0;
const H: f32 = 842.0;
const M: f32 = 40.0;
const INK: Color = Color::rgb(22, 38, 43);
const SOFT: Color = Color::rgb(92, 110, 115);
const RULE: Color = Color::rgb(207, 216, 214);
const ACCENT: Color = Color::rgb(201, 66, 14);

type T<'a> = &'a dyn Fn(&str) -> String;

struct Doc {
    pages: Vec<Page>,
    y: f32,
    rtl: bool,
    foot: String,
}

fn box_pts(x: f32, y: f32, w: f32, h: f32) -> Vec<Pt> {
    vec![pt(x, y), pt(x + w, y), pt(x + w, y + h), pt(x, y + h)]
}

impl Doc {
    fn new(p: &Project, rtl: bool) -> Doc {
        let mut d = Doc { pages: vec![], y: M, rtl, foot: p.name.clone() };
        d.page();
        d
    }
    fn page(&mut self) {
        self.pages.push(Page { w: W, h: H, prims: vec![] });
        self.y = M;
        let n = self.pages.len();
        let foot = self.foot.clone();
        self.put(M, H - 24.0, 8.0, &foot, SOFT, Font::Regular, 0.0);
        self.put(W - M, H - 24.0, 8.0, &n.to_string(), SOFT, Font::Regular, 1.0);
    }
    fn add(&mut self, p: Prim) {
        self.pages.last_mut().expect("a page").prims.push(p);
    }
    /// Right-to-left documents are laid out as a mirror image.
    fn x(&self, x: f32) -> f32 {
        if self.rtl { W - x } else { x }
    }
    #[allow(clippy::too_many_arguments)]
    fn put(&mut self, x: f32, y: f32, size: f32, text: &str, color: Color, font: Font, align: f32) {
        let align = if self.rtl { 1.0 - align } else { align };
        let at = pt(self.x(x), y);
        self.add(Prim::Text { at, size, text: text.into(), color, font, align });
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        let x = if self.rtl { W - x - w } else { x };
        self.add(Prim::Fill { pts: box_pts(x, y, w, h), color });
    }
    fn rule(&mut self) {
        let y = self.y;
        self.rect(M, y, W - 2.0 * M, 0.7, RULE);
        self.y += 10.0;
    }
    fn room(&mut self, h: f32) {
        if self.y + h > H - 48.0 && self.y > M + 1.0 {
            self.page();
        }
    }
    fn para(&mut self, x: f32, w: f32, size: f32, text: &str, color: Color, font: Font) {
        if text.trim().is_empty() {
            return;
        }
        for l in wrap(text, font, size, w) {
            self.room(size * 1.45);
            let y = self.y + size * 0.7;
            self.put(x, y, size, &l, color, font, 0.0);
            self.y += size * 1.45;
        }
    }
    fn title(&mut self, title: &str, sub: &str) {
        self.rect(M, self.y + 2.0, 26.0, 5.0, ACCENT);
        self.y += 18.0;
        self.para(M, W - 2.0 * M, 24.0, title, INK, Font::Condensed);
        self.para(M, W - 2.0 * M, 10.0, sub, SOFT, Font::Regular);
        self.y += 6.0;
        self.rule();
    }
    fn label(&mut self, x: f32, w: f32, label: &str, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        self.room(30.0);
        self.para(x, w, 8.5, label, ACCENT, Font::Bold);
        self.para(x, w, 10.0, text, INK, Font::Regular);
        self.y += 5.0;
    }

    fn board(&mut self, p: &Project, b: &Board, frame: usize, x: f32, w: f32, max_h: f32) -> f32 {
        let (h, prims) = picture(p, b, frame, w, max_h);
        let left = if self.rtl { W - x - w } else { x };
        let y = self.y;
        self.add(Prim::Clip(Some([left, y, left + w, y + h])));
        for mut q in prims {
            q.place(pt(left, y), 1.0);
            self.add(q);
        }
        self.add(Prim::Clip(None));
        h
    }
}

/// Height that shows the board without empty borders, and its drawing at that size.
fn picture(p: &Project, b: &Board, frame: usize, w: f32, max_h: f32) -> (f32, Vec<Prim>) {
    let (min, max) = visible(b);
    let s = max - min;
    let ratio = if b.ground.portrait { s.x / s.y } else { s.y / s.x };
    let h = (w * ratio).min(max_h);
    let v = View::flat(b, w, h, 1.0, pt(0.0, 0.0));
    let mut out = ground(b, &v);
    let runs = (b.animated && frame > 0).then_some(frame);
    out.extend(objects(p, b, &still(b, frame), &v, &Opts { runs, ..Default::default() }));
    (h, out)
}

fn join(parts: &[String]) -> String {
    parts.iter().filter(|s| !s.trim().is_empty()).cloned().collect::<Vec<_>>().join("  ·  ")
}

pub fn session(p: &Project, s: &Session, t: T, rtl: bool) -> Vec<Page> {
    let mut d = Doc::new(p, rtl);
    let players = if s.players > 0 { format!("{} {}", s.players, t("session.players")) } else { String::new() };
    let mins = format!("{} {}", s.minutes(), t("unit.min"));
    d.title(&s.title, &join(&[s.date.clone(), s.time.clone(), s.place.clone(), mins, players, p.author.clone()]));
    let full = W - 2.0 * M;
    d.label(M, full, &t("session.objective"), &s.objective);
    for (i, b) in s.blocks.iter().enumerate() {
        let board = b.board.and_then(|id| p.boards.iter().find(|q| q.id == id));
        d.room(if board.is_some() { 230.0 } else { 90.0 });
        let y = d.y;
        d.rect(M, y, full, 22.0, Color::rgb(233, 237, 236));
        d.put(M + 8.0, y + 11.0, 13.0, &format!("{}. {}", i + 1, b.title), INK, Font::Condensed, 0.0);
        d.put(W - M - 8.0, y + 11.0, 11.0, &format!("{} {}", b.minutes, t("unit.min")), ACCENT, Font::Bold, 1.0);
        d.y += 30.0;
        let (mut x, mut w, mut bottom) = (M, full, 0.0);
        let page = d.pages.len();
        if let Some(q) = board {
            let bw = 270.0;
            let last = q.frames.len() - 1;
            let shown = if q.animated { last.min(1) } else { 0 };
            bottom = d.y + d.board(p, q, shown, M, bw, 190.0) + 12.0;
            (x, w) = (M + bw + 14.0, full - bw - 14.0);
        }
        d.label(x, w, &t("block.description"), &b.description);
        d.label(x, w, &t("block.points"), &b.points);
        d.label(x, w, &t("block.equipment"), &b.equipment);
        if d.pages.len() == page {
            d.y = d.y.max(bottom);
        }
        d.y += 8.0;
    }
    d.label(M, full, &t("notes"), &s.notes);
    d.pages
}

/// One page per board; animated boards show every frame.
pub fn boards(p: &Project, list: &[&Board], t: T, rtl: bool) -> Vec<Page> {
    let mut d = Doc::new(p, rtl);
    for (i, b) in list.iter().enumerate() {
        if i > 0 {
            d.page();
        }
        d.title(&b.name, &t(b.ground.sport.key()));
        let full = W - 2.0 * M;
        if b.frames.len() == 1 {
            let h = d.board(p, b, 0, M, full, 560.0);
            d.y += h + 14.0;
        } else {
            let w = (full - 14.0) / 2.0;
            for pair in (0..b.frames.len()).collect::<Vec<_>>().chunks(2) {
                let h = picture(p, b, 0, w, 330.0).0;
                d.room(h + 44.0);
                let y = d.y;
                let mut low = y;
                for (k, f) in pair.iter().enumerate() {
                    d.y = y;
                    let x = M + k as f32 * (w + 14.0);
                    d.board(p, b, *f, x, w, 330.0);
                    d.y = y + h + 5.0;
                    // Captions are kept on this page so both columns stay aligned.
                    for l in wrap(&format!("{}. {}", f + 1, b.frames[*f].caption), Font::Regular, 9.5, w).iter().take(2) {
                        let ty = d.y + 6.0;
                        d.put(x, ty, 9.5, l, INK, Font::Regular, 0.0);
                        d.y += 13.0;
                    }
                    low = low.max(d.y);
                }
                d.y = low + 10.0;
            }
        }
        d.label(M, full, &t("notes"), &b.notes);
    }
    d.pages
}

/// Match sheet: both line-ups, events from player badges, and the first board.
pub fn match_sheet(p: &Project, b: Option<&Board>, t: T, rtl: bool) -> Vec<Page> {
    let mut d = Doc::new(p, rtl);
    let g = &p.game;
    let score = format!("{}  {} – {}  {}", p.teams[0].name, g.score.0, g.score.1, p.teams[1].name);
    d.title(&score, &join(&[g.competition.clone(), g.date.clone()]));
    if let Some(b) = b {
        let h = d.board(p, b, 0, M, W - 2.0 * M, 300.0);
        d.y += h + 14.0;
    }
    let col = (W - 2.0 * M - 20.0) / 2.0;
    let top = d.y;
    let mut low = top;
    for (k, team) in p.teams.iter().enumerate() {
        d.y = top;
        let x = M + k as f32 * (col + 20.0);
        d.rect(x, d.y, 10.0, 14.0, team.kit.shirt);
        let y = d.y + 7.0;
        d.put(x + 16.0, y, 13.0, &team.name, INK, Font::Condensed, 0.0);
        d.y += 22.0;
        let on: Vec<(u16, String, Vec<Badge>)> = b
            .map(|b| {
                b.objects
                    .iter()
                    .filter_map(|o| match &o.kind {
                        Kind::Player { team: n, number, name, badges, .. } if *n == k => {
                            Some((*number, name.clone(), badges.clone()))
                        }
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        for (n, name, badges) in on.iter().take(25) {
            let y = d.y + 6.0;
            d.put(x + 12.0, y, 10.5, &n.to_string(), ACCENT, Font::Condensed, 0.5);
            let name = if name.is_empty() {
                team.squad.iter().find(|m| m.number == *n).map(|m| m.name.clone()).unwrap_or_default()
            } else {
                name.clone()
            };
            d.put(x + 26.0, y, 10.0, &name, INK, Font::Regular, 0.0);
            for (i, q) in badges.iter().enumerate() {
                let c = pt(d.x(x + col - 8.0 - i as f32 * 14.0), y);
                badge(&mut d.pages.last_mut().expect("a page").prims, *q, c, 5.0, 1.0);
            }
            d.y += 14.5;
        }
        if !team.coach.is_empty() {
            let y = d.y + 8.0;
            d.put(x, y, 9.5, &format!("{}: {}", t("team.coach"), team.coach), SOFT, Font::Regular, 0.0);
            d.y += 16.0;
        }
        low = low.max(d.y);
    }
    d.y = low + 10.0;
    d.label(M, W - 2.0 * M, &t("notes"), &g.notes);
    d.pages
}

pub fn squad(p: &Project, team: usize, t: T, rtl: bool) -> Vec<Page> {
    let tm = &p.teams[team.min(1)];
    let mut d = Doc::new(p, rtl);
    let coach = if tm.coach.is_empty() { String::new() } else { format!("{}: {}", t("team.coach"), tm.coach) };
    if let Some(k) = &tm.logo {
        let c = pt(d.x(W - M - 24.0), M + 26.0);
        d.add(Prim::Image { key: k.clone(), c, half: pt(24.0, 24.0), rot: 0.0, round: true, alpha: 1.0 });
    }
    d.title(&tm.name, &coach);
    let head = d.y + 6.0;
    for (x, k) in [(M + 8.0, "member.number"), (M + 66.0, "member.name"), (M + 250.0, "member.position"), (M + 350.0, "notes")] {
        d.put(x, head, 8.5, &t(k), ACCENT, Font::Bold, 0.0);
    }
    d.y += 18.0;
    for m in &tm.squad {
        let notes = wrap(&m.notes, Font::Regular, 9.0, W - 2.0 * M - 355.0);
        let h = 26.0f32.max(notes.len() as f32 * 12.0 + 8.0);
        d.room(h);
        let y = d.y + h / 2.0;
        if let Some(k) = &m.photo {
            let c = pt(d.x(M + 46.0), y);
            d.add(Prim::Image { key: k.clone(), c, half: pt(11.0, 11.0), rot: 0.0, round: true, alpha: 1.0 });
        }
        d.put(M + 18.0, y, 14.0, &m.number.to_string(), INK, Font::Condensed, 0.5);
        d.put(M + 66.0, y, 11.0, &m.name, INK, Font::Bold, 0.0);
        d.put(M + 250.0, y, 10.0, &m.position, INK, Font::Regular, 0.0);
        for (i, l) in notes.iter().enumerate() {
            let ny = y + (i as f32 - (notes.len() as f32 - 1.0) / 2.0) * 12.0;
            d.put(M + 350.0, ny, 9.0, l, SOFT, Font::Regular, 0.0);
        }
        d.y += h;
        let y = d.y;
        d.rect(M, y, W - 2.0 * M, 0.5, RULE);
    }
    d.pages
}
