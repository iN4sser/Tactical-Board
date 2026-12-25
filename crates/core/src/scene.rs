//! Draws a board into a display list, for the flat plan and the 3D view alike.
use crate::anim::{Live, route};
use crate::draw::{Prim, capsule};
use crate::figure::{Limb, Motion, Outfit, figure};
use crate::geom::{Pt, along, circle, clip_seg, ellipse, hull, length, offset, polar, pt, slice, smooth, voronoi, wavy};
use crate::model::*;
use crate::sports::{BallKind, GoalKind, Mark, Sport};
use crate::text::Font;
use crate::view::{P3, View, p3, visible};
use std::collections::BTreeMap;

pub type LiveMap = BTreeMap<Id, Live>;

#[derive(Clone, Copy, Debug, Default)]
pub struct Opts {
    /// Seconds, drives pulsing highlights.
    pub time: f32,
    /// Draw the runs leading into this frame.
    pub runs: Option<usize>,
    /// Player whose eyes we look through; not drawn.
    pub eye: Option<Id>,
}

struct Ctx<'a> {
    v: &'a View,
    out: Vec<Prim>,
}

pub fn shape_points(shape: Shape, points: &[Pt]) -> (Vec<Pt>, bool) {
    match (shape, points) {
        (Shape::Rect, [a, b, ..]) => (vec![*a, pt(b.x, a.y), *b, pt(a.x, b.y)], true),
        (Shape::Ellipse, [a, b, ..]) => {
            let (c, r) = (a.lerp(*b, 0.5), (*b - *a) * 0.5);
            (ellipse(c, r.x.abs(), r.y.abs(), 48), true)
        }
        (Shape::Curve, p) => (smooth(p), false),
        (Shape::Polygon, p) => (p.to_vec(), true),
        (_, p) => (p.to_vec(), false),
    }
}

fn rotated(o: Pt, p: &[Pt], rot: f32, k: f32) -> Vec<Pt> {
    p.iter().map(|q| o + (*q * k).rot(rot)).collect()
}

/// World outline of a drawing after its object position, rotation and scale are applied.
pub fn draw_outline(shape: Shape, points: &[Pt], l: &Live, scale: f32) -> (Vec<Pt>, bool) {
    let (p, closed) = shape_points(shape, points);
    (rotated(l.pos, &p, l.rot, scale), closed)
}

impl Ctx<'_> {
    fn fill(&mut self, pts: Vec<Pt>, color: Color) {
        if pts.len() > 2 && color.0[3] > 0 {
            self.out.push(Prim::Fill { pts, color });
        }
    }
    fn ground(&mut self, pts: &[Pt], color: Color) {
        let w: Vec<P3> = pts.iter().map(|p| P3::on(*p, 0.0)).collect();
        let p = self.v.polygon(&w);
        self.fill(p, color);
    }
    fn face(&mut self, pts: &[P3], color: Color) {
        let p = self.v.polygon(pts);
        self.fill(p, color);
    }
    fn text(&mut self, at: Pt, size: f32, text: &str, color: Color, font: Font) {
        if size > 4.0 && !text.is_empty() {
            self.out.push(Prim::Text { at, size, text: text.into(), color, font, align: 0.5 });
        }
    }

    /// A line in world space whose width shrinks with distance.
    fn path(&mut self, pts: &[P3], closed: bool, width: f32, min: f32, color: Color) {
        if !self.v.is_3d() {
            let p: Vec<Pt> = pts.iter().filter_map(|p| self.v.project(*p)).map(|s| s.p).collect();
            let k = self.v.project(p3(0.0, 0.0, 0.0)).map_or(1.0, |s| s.k);
            if p.len() > 1 {
                self.out.push(Prim::Line { pts: p, closed, width: (width * k).max(min), color });
            }
            return;
        }
        let mut all = pts.to_vec();
        if closed && let Some(f) = pts.first() {
            all.push(*f);
        }
        let (mut run, mut w, mut n): (Vec<Pt>, f32, f32) = (vec![], 0.0, 0.0);
        let mut flush = |run: &mut Vec<Pt>, w: f32, n: f32| {
            if run.len() > 1 {
                let pts = std::mem::take(run);
                self.out.push(Prim::Line { pts, closed: false, width: (width * w / n).max(min), color });
            }
            run.clear();
        };
        for s in all.windows(2) {
            let d = s[0].flat().dist(s[1].flat());
            let parts = ((d / 6.0).ceil() as usize).clamp(1, 24);
            for i in 0..parts {
                let (t0, t1) = (i as f32 / parts as f32, (i + 1) as f32 / parts as f32);
                let Some((a, b)) = self.v.segment(s[0].lerp(s[1], t0), s[0].lerp(s[1], t1)) else {
                    flush(&mut run, w, n);
                    (w, n) = (0.0, 0.0);
                    continue;
                };
                let k = (a.k + b.k) / 2.0;
                let joins = run.last().is_some_and(|p| p.dist(a.p) < 0.5);
                if !joins || (k / (w / n) - 1.0).abs() > 0.12 {
                    flush(&mut run, w, n);
                    (w, n) = (0.0, 0.0);
                    run.push(a.p);
                }
                run.push(b.p);
                w += k;
                n += 1.0;
            }
        }
        flush(&mut run, w, n);
    }
    fn gpath(&mut self, pts: &[Pt], closed: bool, width: f32, min: f32, color: Color) {
        let p: Vec<P3> = pts.iter().map(|p| P3::on(*p, 0.0)).collect();
        self.path(&p, closed, width, min, color);
    }

    fn post(&mut self, a: P3, b: P3, r: f32, color: Color) {
        if let Some((s, e)) = self.v.segment(a, b) {
            let (ra, rb) = ((r * s.k).max(0.8), (r * e.k).max(0.8));
            self.fill(capsule(s.p, ra, e.p, rb), color);
        }
    }

    fn stroke(&mut self, p: &[Pt], closed: bool, st: &Stroke, unit: f32, alpha: f32) {
        let w = unit * st.width;
        let color = st.color.alpha(alpha);
        if let Some(f) = st.fill
            && p.len() > 2
        {
            self.ground(p, f.alpha(alpha));
        }
        if st.width <= 0.0 || p.len() < 2 {
            return;
        }
        let total = length(p);
        // Stop the shaft inside the arrow head so the point stays sharp.
        let head = w * 3.4;
        let cut = |t: Tip| if t == Tip::Arrow && !closed { (head * 0.8).min(total * 0.45) } else { 0.0 };
        let body = if closed { p.to_vec() } else { slice(p, cut(st.start), total - cut(st.end)) };
        let min = 1.2;
        match st.dash {
            Dash::Solid => self.gpath(&body, closed, w, min, color),
            Dash::Dashed | Dash::Dotted => {
                let mut src = body.clone();
                if closed {
                    src.push(body[0]);
                }
                let (on, off) = if st.dash == Dash::Dashed { (w * 4.0, w * 3.2) } else { (w * 0.2, w * 2.4) };
                let len = length(&src);
                let step = (on + off).max(len / 1500.0);
                let mut d = 0.0;
                while d < len {
                    self.gpath(&slice(&src, d, (d + on).min(len)), false, w, min, color);
                    d += step;
                }
            }
            Dash::Wavy => self.gpath(&wavy(&body, w * 1.7, w * 9.0), closed, w, min, color),
            Dash::Double => {
                for s in [-1.0, 1.0] {
                    self.gpath(&offset(&body, w * 0.9 * s), closed, w * 0.7, min, color);
                }
            }
        }
        if closed {
            return;
        }
        for (tip, at, dir) in [
            (st.start, p[0], along(p, 0.01).1 + std::f32::consts::PI),
            (st.end, p[p.len() - 1], (p[p.len() - 1] - along(p, total - head.min(total * 0.5)).0).angle()),
        ] {
            match tip {
                Tip::None => {}
                Tip::Arrow => {
                    let h = head.min(total * 0.6);
                    let t = [pt(0.0, 0.0), pt(-h, h * 0.52), pt(-h * 0.78, 0.0), pt(-h, -h * 0.52)];
                    self.ground(&rotated(at, &t, dir, 1.0), color);
                }
                Tip::Bar => {
                    let a = rotated(at, &[pt(0.0, w * 2.6), pt(0.0, -w * 2.6)], dir, 1.0);
                    self.gpath(&a, false, w, min, color);
                }
                Tip::Dot => self.ground(&circle(at, w * 1.3, 20), color),
            }
        }
    }
}

/// Everything that does not move: surface, markings and surroundings.
pub fn ground(b: &Board, v: &View) -> Vec<Prim> {
    let g = &b.ground;
    let mut c = Ctx { v, out: vec![] };
    let (min, max) = visible(b);
    let canvas = vec![pt(0.0, 0.0), pt(v.w, 0.0), pt(v.w, v.h), pt(0.0, v.h)];
    if v.is_3d() {
        sky(&mut c, b);
    } else {
        c.fill(canvas, g.border);
    }
    if let Some((key, aspect)) = &g.photo {
        if v.is_3d() {
            c.ground(&[min, pt(max.x, min.y), max, pt(min.x, max.y)], g.border.mix(Color::BLACK, 0.2));
        } else if let Some(s) = v.project(p3(0.0, 0.0, 0.0)) {
            let w = g.length * s.k / 2.0;
            let (half, rot) = (pt(w, w / aspect), if g.portrait { -std::f32::consts::FRAC_PI_2 } else { 0.0 });
            c.out.push(Prim::Image { key: key.clone(), c: s.p, half, rot, round: false, alpha: 1.0 });
        }
        return c.out;
    }
    let pitch = g.sport.pitch(g.length, g.width);
    let (l, w) = (g.length / 2.0, g.width / 2.0);
    let cut = |p: Pt| pt(p.x.clamp(min.x, max.x), p.y.clamp(min.y, max.y));
    let quad = |x0: f32, y0: f32, x1: f32, y1: f32| {
        [pt(x0, y0), pt(x1, y0), pt(x1, y1), pt(x0, y1)].map(cut)
    };
    if v.is_3d() {
        c.ground(&[min, pt(max.x, min.y), max, pt(min.x, max.y)], g.border);
    }
    // Grass sports are mown past the lines; courts change colour exactly at the line.
    let turf = g.mowing != Mowing::Plain;
    let over = if turf { pitch.margin * 0.45 } else { 0.0 };
    match &pitch.edge {
        Some(e) if !turf => c.ground(&e.iter().map(|p| cut(*p)).collect::<Vec<_>>(), g.grass),
        _ => c.ground(&quad(-l - over, -w - over, l + over, w + over), g.grass),
    }
    let bands = 18;
    let bw = g.length / bands as f32;
    let band = |i: i32| {
        let x0 = if i == 0 { -l - over } else { -l + i as f32 * bw };
        let x1 = if i == bands - 1 { l + over } else { -l + (i + 1) as f32 * bw };
        (x0, x1)
    };
    match g.mowing {
        Mowing::Plain => {}
        Mowing::Stripes => {
            for i in (1..bands).step_by(2) {
                let (x0, x1) = band(i);
                c.ground(&quad(x0, -w - over, x1, w + over), g.grass2);
            }
        }
        Mowing::Checks => {
            let rows = ((g.width / bw).round() as i32).max(2);
            let rh = (g.width + 2.0 * over) / rows as f32;
            for i in 0..bands {
                for j in (i % 2..rows).step_by(2) {
                    let (x0, x1) = band(i);
                    let y = -w - over + j as f32 * rh;
                    c.ground(&quad(x0, y, x1, y + rh), g.grass2);
                }
            }
        }
        Mowing::Rings => {
            let n = 14;
            let far = l.hypot(w) + over;
            for i in (1..=n).rev() {
                let ring: Vec<Pt> = circle(pt(0.0, 0.0), far * i as f32 / n as f32, 72)
                    .into_iter()
                    .map(|p| cut(pt(p.x.clamp(-l - over, l + over), p.y.clamp(-w - over, w + over))))
                    .collect();
                c.ground(&ring, if i % 2 == 0 { g.grass } else { g.grass2 });
            }
        }
    }
    if g.grid.0 > 0 && g.grid.1 > 0 {
        let col = g.lines.alpha(0.35);
        for i in 0..=g.grid.0 {
            let x = -l + g.length * i as f32 / g.grid.0 as f32;
            if x >= min.x && x <= max.x {
                c.gpath(&[pt(x, -w), pt(x, w)], false, pitch.line * 0.8, 1.0, col);
            }
        }
        for i in 0..=g.grid.1 {
            let y = -w + g.width * i as f32 / g.grid.1 as f32;
            c.gpath(&[cut(pt(-l, y)), cut(pt(l, y))], false, pitch.line * 0.8, 1.0, col);
        }
    }
    if g.show_lines {
        for m in &pitch.marks {
            match m {
                Mark::Path(p, closed) => {
                    let mut p = p.clone();
                    if *closed && g.area != Area::Full {
                        p.push(p[0]);
                    }
                    if g.area == Area::Full {
                        c.gpath(&p, *closed, pitch.line, 1.3, g.lines);
                        continue;
                    }
                    let mut run: Vec<Pt> = vec![];
                    for s in p.windows(2) {
                        match clip_seg(s[0], s[1], min, max) {
                            Some((a, b)) => {
                                if run.last().is_none_or(|l| l.dist(a) > 1e-3) {
                                    c.gpath(&run, false, pitch.line, 1.3, g.lines);
                                    run = vec![a];
                                }
                                run.push(b);
                            }
                            None => {
                                c.gpath(&run, false, pitch.line, 1.3, g.lines);
                                run.clear();
                            }
                        }
                    }
                    c.gpath(&run, false, pitch.line, 1.3, g.lines);
                }
                Mark::Dot(p, r) => {
                    if p.x >= min.x && p.x <= max.x {
                        c.ground(&circle(*p, *r, 18), g.lines);
                    }
                }
                Mark::Fill(p, col) => {
                    if p.iter().any(|q| q.x > min.x && q.x < max.x) {
                        let p: Vec<Pt> = p.iter().map(|q| cut(*q)).collect();
                        c.ground(&p, Color(*col));
                    }
                }
            }
        }
    }
    c.out
}

fn sky(c: &mut Ctx, b: &Board) {
    let v = c.v;
    let venue = b.look.venue;
    let (top, low, floor) = match venue {
        Venue::Stadium => ([22, 34, 58], [70, 92, 124], [44, 52, 58]),
        Venue::Hall => ([58, 62, 70], [96, 100, 108], [112, 104, 94]),
        Venue::Park => ([104, 160, 212], [206, 226, 238], [82, 132, 78]),
        Venue::Open => ([92, 146, 198], [214, 228, 236], [92, 112, 96]),
    };
    let (top, low, floor) = (Color::from3(top), Color::from3(low), Color::from3(floor));
    let n = 24;
    for i in 0..n {
        let (y0, y1) = (v.h * i as f32 / n as f32, v.h * (i + 1) as f32 / n as f32 + 1.0);
        let band = vec![pt(0.0, y0), pt(v.w, y0), pt(v.w, y1), pt(0.0, y1)];
        c.fill(band, top.mix(low, i as f32 / n as f32));
    }
    let g = &b.ground;
    let far = g.length.max(g.width) * 12.0;
    c.ground(&[pt(-far, -far), pt(far, -far), pt(far, far), pt(-far, far)], floor);
    let (min, max) = visible(b);
    let r = g.length.max(g.width);
    // Four sides, farthest first, so nearer stands cover farther ones.
    let corners = [min, pt(max.x, min.y), max, pt(min.x, max.y)];
    let mut sides: Vec<(Pt, Pt)> = (0..4).map(|i| (corners[i], corners[(i + 1) % 4])).collect();
    let depth = |s: &(Pt, Pt)| v.project(P3::on(s.0.lerp(s.1, 0.5), 0.0)).map_or(-1.0, |p| p.depth);
    sides.retain(|s| {
        // A stand between the camera and the pitch would hide the board.
        let mid = s.0.lerp(s.1, 0.5);
        let centre = min.lerp(max, 0.5);
        match (v.project(P3::on(mid, 0.0)), v.project(P3::on(centre, 0.0))) {
            (Some(a), Some(b)) => a.depth > b.depth,
            _ => false,
        }
    });
    sides.sort_by(|a, b| depth(b).total_cmp(&depth(a)));
    for (a, z) in sides {
        let out = (z - a).norm().perp() * -1.0;
        match venue {
            Venue::Open => {}
            Venue::Stadium => {
                let rows = 9;
                let seats = [Color::rgb(52, 74, 108), Color::rgb(62, 86, 122)];
                for i in 0..rows {
                    let (d0, d1) = (r * (0.05 + 0.024 * i as f32), r * (0.05 + 0.024 * (i + 1) as f32));
                    let (h0, h1) = (r * 0.014 * i as f32, r * 0.014 * (i + 1) as f32);
                    let e = |p: Pt, d: f32, s: f32, h: f32| P3::on(p + out * d + (z - a).norm() * (d * s), h);
                    c.face(
                        &[e(a, d0, -1.0, h0), e(z, d0, 1.0, h0), e(z, d1, 1.0, h1), e(a, d1, -1.0, h1)],
                        seats[i % 2],
                    );
                }
                let e = |p: Pt, s: f32, h: f32| {
                    P3::on(p + out * (r * 0.266) + (z - a).norm() * (r * 0.266 * s), h)
                };
                let (h0, h1) = (r * 0.126, r * 0.15);
                c.face(&[e(a, -1.0, h0), e(z, 1.0, h0), e(z, 1.0, h1), e(a, -1.0, h1)], Color::rgb(206, 214, 222));
            }
            Venue::Hall => {
                let h = r * 0.26;
                let (p, q) = (a + out * (r * 0.1), z + out * (r * 0.1));
                c.face(&[P3::on(p, 0.0), P3::on(q, 0.0), P3::on(q, h), P3::on(p, h)], Color::rgb(186, 176, 160));
                c.face(
                    &[P3::on(p, 0.0), P3::on(q, 0.0), P3::on(q, h * 0.3), P3::on(p, h * 0.3)],
                    Color::rgb(148, 112, 78),
                );
                for i in 0..6 {
                    let (t0, t1) = ((i as f32 + 0.2) / 6.0, (i as f32 + 0.8) / 6.0);
                    let (s, e) = (p.lerp(q, t0), p.lerp(q, t1));
                    c.face(
                        &[P3::on(s, h * 0.62), P3::on(e, h * 0.62), P3::on(e, h * 0.88), P3::on(s, h * 0.88)],
                        Color::rgb(214, 228, 234),
                    );
                }
            }
            Venue::Park => {
                let n = 11;
                for i in 0..n {
                    let jitter = ((i * 37) % 11) as f32 / 11.0;
                    let at = a.lerp(z, (i as f32 + 0.3 + jitter * 0.4) / n as f32) + out * (r * (0.14 + 0.08 * jitter));
                    let s = r * (0.045 + 0.02 * jitter);
                    c.post(P3::on(at, 0.0), P3::on(at, s * 1.2), s * 0.1, Color::rgb(92, 70, 52));
                    let leaf = Color::rgb(52, 104, 62).mix(Color::rgb(84, 138, 72), jitter);
                    if let Some((p, q)) = v.segment(P3::on(at, s * 1.4), P3::on(at, s * 2.5)) {
                        c.fill(capsule(p.p, s * 0.72 * p.k, q.p, s * 0.42 * q.k), leaf);
                        let up = pt(-s * 0.16 * p.k, -s * 0.2 * p.k);
                        c.fill(capsule(p.p + up, s * 0.45 * p.k, q.p + up, s * 0.24 * q.k), leaf.mix(Color::WHITE, 0.12));
                    }
                }
            }
        }
    }
}

/// How the surroundings of one player are dressed.
fn outfit(p: &Project, team: usize, number: u16, keeper: bool, bib: Option<Color>) -> (Outfit, f32) {
    let t = &p.teams[team.min(1)];
    let m = t.squad.iter().find(|m| m.number == number).cloned().unwrap_or_default();
    let kit = if keeper { t.keeper_kit } else { t.kit };
    let o = Outfit { kit, skin: m.skin, hair: m.hair, hair_color: m.hair_color, bib, gloves: keeper };
    (o, (m.height / 1.8).clamp(0.5, 1.4))
}

/// Size multiplier for real-size things, so they stay readable on large pitches.
fn prop_scale(sport: Sport, v: &View) -> f32 {
    let k = sport.token() / 0.45;
    if v.is_3d() { k.sqrt().clamp(1.0, 1.7) } else { k.max(0.8) }
}

fn goal_parts(c: &mut Ctx, at: Pt, rot: f32, w: f32, h: f32, d: f32, color: Color) {
    // Local frame: x points out of the goal towards the pitch.
    let q = |x: f32, y: f32, z: f32| P3::on(at + pt(x, y).rot(rot), z);
    let net = Color::rgb(236, 240, 242).alpha(0.42);
    let n = 8;
    for i in 0..=n {
        let y = -w / 2.0 + w * i as f32 / n as f32;
        c.path(&[q(0.0, y, h), q(-d * 0.55, y, h * 0.96), q(-d, y, 0.0)], false, 0.012, 0.7, net);
    }
    for i in 1..=5 {
        let t = i as f32 / 5.0;
        let (x, z) = if t < 0.3 { (-d * 0.55 * t / 0.3, h) } else { (-d * (0.55 + 0.45 * (t - 0.3) / 0.7), h * (1.0 - (t - 0.3) / 0.7)) };
        c.path(&[q(0.0, -w / 2.0, z), q(x, -w / 2.0, z), q(x, w / 2.0, z), q(0.0, w / 2.0, z)], false, 0.012, 0.7, net);
    }
    let r = 0.055 * (h / 2.44).clamp(0.6, 1.2);
    c.post(q(0.0, -w / 2.0, 0.0), q(0.0, -w / 2.0, h), r, color);
    c.post(q(0.0, w / 2.0, 0.0), q(0.0, w / 2.0, h), r, color);
    c.post(q(0.0, -w / 2.0, h), q(0.0, w / 2.0, h), r, color);
}

fn fixed_goal(c: &mut Ctx, g: &crate::sports::Goal, sport: Sport) {
    let inward = if g.at.x > 0.0 { -1.0 } else { 1.0 };
    let rot = if inward > 0.0 { 0.0 } else { std::f32::consts::PI };
    let (w, h) = (g.width, g.height);
    let q = |x: f32, y: f32, z: f32| p3(g.at.x + x * inward, y, z);
    let white = Color::rgb(248, 250, 250);
    match g.kind {
        GoalKind::Net => {
            let col = match sport {
                Sport::IceHockey | Sport::Floorball => Color::rgb(204, 48, 52),
                Sport::Lacrosse => Color::rgb(236, 124, 44),
                _ => white,
            };
            goal_parts(c, g.at, rot, w, h, g.depth, col);
        }
        GoalKind::Hoop => {
            let steel = Color::rgb(84, 92, 100);
            c.post(q(-2.4, 0.0, 0.0), q(-2.4, 0.0, 2.9), 0.09, steel);
            c.post(q(-2.4, 0.0, 2.9), q(-0.42, 0.0, 3.2), 0.07, steel);
            let bd = [q(-0.38, -0.9, 2.9), q(-0.38, 0.9, 2.9), q(-0.38, 0.9, 3.95), q(-0.38, -0.9, 3.95)];
            c.face(&bd, Color([240, 246, 250, 190]));
            c.path(&bd, true, 0.05, 1.0, white);
            let ring: Vec<P3> =
                circle(pt(0.0, 0.0), 0.23, 24).iter().map(|p| q(p.x, p.y, 3.05)).collect();
            for i in (0..24).step_by(3) {
                let p = circle(pt(0.0, 0.0), 0.13, 24)[i];
                c.path(&[ring[i], q(p.x, p.y, 2.65)], false, 0.012, 0.6, white.alpha(0.7));
            }
            c.path(&ring, true, 0.04, 1.4, Color::rgb(232, 96, 36));
        }
        GoalKind::Uprights => {
            let (bar, col) = if sport == Sport::AmericanFootball { (3.05, Color::rgb(242, 204, 60)) } else { (3.0, white) };
            if sport == Sport::AmericanFootball {
                c.post(q(-1.5, 0.0, 0.0), q(-0.4, 0.0, bar), 0.09, col);
            }
            for s in [-0.5, 0.5] {
                let base = if sport == Sport::AmericanFootball { bar } else { 0.0 };
                c.post(q(0.0, s * w, base), q(0.0, s * w, h), 0.07, col);
            }
            c.post(q(0.0, -w / 2.0, bar), q(0.0, w / 2.0, bar), 0.06, col);
        }
        GoalKind::GaaPosts => {
            goal_parts(c, g.at, rot, w, 2.5, g.depth, white);
            for s in [-0.5, 0.5] {
                c.post(q(0.0, s * w, 2.5), q(0.0, s * w, h), 0.06, white);
            }
        }
    }
}

fn centre_net(c: &mut Ctx, half: f32, h: f32) {
    let y = half + 0.6;
    let low = if h > 1.5 { h - 1.0 } else { 0.0 };
    let bd = [p3(0.0, -y, low), p3(0.0, y, low), p3(0.0, y, h), p3(0.0, -y, h)];
    if c.v.is_3d() {
        c.face(&bd, Color([30, 36, 42, 90]));
        for i in 0..=24 {
            let t = -y + 2.0 * y * i as f32 / 24.0;
            c.path(&[p3(0.0, t, low), p3(0.0, t, h)], false, 0.01, 0.6, Color([20, 26, 32, 130]));
        }
        for i in 0..5 {
            let z = low + (h - low) * i as f32 / 5.0;
            c.path(&[p3(0.0, -y, z), p3(0.0, y, z)], false, 0.01, 0.6, Color([20, 26, 32, 130]));
        }
    }
    c.path(&[p3(0.0, -y, h), p3(0.0, y, h)], false, 0.07, 2.0, Color::rgb(250, 250, 250));
    for s in [-1.0, 1.0] {
        c.post(p3(0.0, s * y, 0.0), p3(0.0, s * y, h), 0.05, Color::rgb(70, 78, 86));
    }
}

fn limb(c: &mut Ctx, at: Pt, rot: f32, k: f32, l: &Limb, alpha: f32, blocky: bool) {
    let w = |p: P3| P3::on(at + pt(p.x, -p.y).rot(rot) * k, p.z * k);
    let Some((a, b)) = c.v.segment(w(l.a), w(l.b)) else { return };
    let (ra, rb) = (l.ra * k * a.k, l.rb * k * b.k);
    let base = l.color.alpha(alpha);
    let dark = l.color.mix(Color::rgb(12, 18, 40), 0.3).alpha(alpha);
    let lite = l.color.mix(Color::WHITE, 0.22).alpha(alpha);
    if blocky {
        // Square-ended blocks: two flat faces instead of a rounded limb.
        let d = if a.p.dist(b.p) > 0.5 { (b.p - a.p).norm() } else { pt(0.0, -1.0) };
        let n = d.perp();
        let (a0, b0) = (a.p - d * (ra * 0.8), b.p + d * (rb * 0.8));
        c.fill(vec![a0 + n * ra, b0 + n * rb, b0 - n * rb, a0 - n * ra], base);
        let s = if n.x > 0.0 || (n.x == 0.0 && n.y > 0.0) { 1.0 } else { -1.0 };
        c.fill(vec![a0 + n * (ra * s), b0 + n * (rb * s), b0 + n * (rb * 0.3 * s), a0 + n * (ra * 0.3 * s)], dark);
        return;
    }
    c.fill(capsule(a.p, ra, b.p, rb), dark);
    if ra.max(rb) > 1.2 {
        let up = |r: f32| pt(-r * 0.16, -r * 0.18);
        c.fill(capsule(a.p + up(ra), ra * 0.8, b.p + up(rb), rb * 0.8), base);
    }
    if ra.max(rb) > 5.0 {
        let up = |r: f32| pt(-r * 0.34, -r * 0.36);
        c.fill(capsule(a.p + up(ra), ra * 0.34, b.p + up(rb), rb * 0.34), lite);
    }
}

struct Person<'a> {
    team: usize,
    number: u16,
    name: &'a str,
    keeper: bool,
    bib: Option<Color>,
    badges: &'a [Badge],
}

fn body(c: &mut Ctx, p: &Project, b: &Board, who: &Person, l: &Live, scale: f32) -> Option<(Pt, f32)> {
    let (o, tall) = outfit(p, who.team, who.number, who.keeper, who.bib);
    let sport = b.ground.sport;
    let k = tall
        * scale
        * b.look.token_scale
        * if c.v.is_3d() { prop_scale(sport, c.v) } else { sport.token() * 2.0 / 0.62 };
    if b.look.shadows && c.v.is_3d() {
        c.ground(&ellipse(l.pos, 0.36 * k, 0.3 * k, 20), Color([0, 0, 0, (70.0 * l.alpha) as u8]));
    }
    let m = Motion { action: l.action, phase: l.phase, gait: l.gait, speed: l.speed };
    let mut limbs = figure(&m, &o);
    let world = |q: P3| P3::on(l.pos + pt(q.x, -q.y).rot(l.rot) * k, q.z * k);
    let depth = |q: &Limb| c.v.project(world(q.a.lerp(q.b, 0.5))).map_or(0.0, |s| s.depth - q.ra.min(q.rb) * k * 0.6);
    limbs.sort_by(|a, b| depth(b).total_cmp(&depth(a)));
    for q in &limbs {
        limb(c, l.pos, l.rot, k, q, l.alpha, b.look.blocky);
    }
    if b.look.numbers && l.action != Action::Slide {
        let front = c.v.sees_front(l.pos, l.rot);
        let torso = limbs.iter().find(|q| q.ra > 0.139 && q.rb > 0.18)?;
        let x = if front { 0.12 } else { -0.12 };
        let mid = torso.a.lerp(torso.b, 0.62);
        if let Some(s) = c.v.project(world(p3(mid.x + x, mid.y, mid.z))) {
            let ink = o.bib.unwrap_or(o.kit.shirt).ink().alpha(l.alpha);
            if c.v.is_3d() {
                c.text(s.p, 0.27 * k * s.k, &who.number.to_string(), ink, Font::Condensed);
            }
        }
    }
    let head = c.v.project(world(p3(0.0, 0.0, 1.95)))?;
    Some((head.p, k * head.k))
}

fn star(c: Pt, r: f32) -> Vec<Pt> {
    (0..10)
        .map(|i| polar(c, if i % 2 == 0 { r } else { r * 0.45 }, -std::f32::consts::FRAC_PI_2 + i as f32 * 0.62832))
        .collect()
}

pub fn badge(out: &mut Vec<Prim>, b: Badge, c: Pt, s: f32, alpha: f32) {
    let mut fill = |pts: Vec<Pt>, color: Color| out.push(Prim::Fill { pts, color: color.alpha(alpha) });
    let quad = |w: f32, h: f32| vec![c + pt(-w, -h), c + pt(w, -h), c + pt(w, h), c + pt(-w, h)];
    let arrow = |d: f32| vec![c + pt(-s * 0.75, d * s * 0.4), c + pt(0.0, -d * s * 0.8), c + pt(s * 0.75, d * s * 0.4)];
    let (white, ink) = (Color::WHITE, Color::BLACK);
    let mut label = None;
    match b {
        Badge::Yellow | Badge::Red => {
            fill(quad(s * 0.68, s * 0.94), white);
            let col = if b == Badge::Yellow { Color::rgb(250, 208, 40) } else { Color::rgb(214, 40, 40) };
            fill(quad(s * 0.52, s * 0.78), col);
        }
        Badge::Goal => {
            fill(circle(c, s * 0.9, 20), ink);
            fill(circle(c, s * 0.74, 20), white);
            fill((0..5).map(|i| polar(c, s * 0.34, -std::f32::consts::FRAC_PI_2 + i as f32 * 1.25664)).collect(), ink);
        }
        Badge::SubIn => {
            fill(circle(c, s, 20), white);
            fill(arrow(1.0), Color::rgb(28, 146, 78));
        }
        Badge::SubOut => {
            fill(circle(c, s, 20), white);
            fill(arrow(-1.0), Color::rgb(206, 48, 44));
        }
        Badge::Injured => {
            fill(circle(c, s * 0.95, 20), white);
            fill(quad(s * 0.6, s * 0.2), Color::rgb(206, 40, 44));
            fill(quad(s * 0.2, s * 0.6), Color::rgb(206, 40, 44));
        }
        Badge::Star => {
            fill(star(c, s * 1.12), ink);
            fill(star(c, s * 0.85), Color::rgb(252, 204, 56));
        }
        Badge::Captain | Badge::Assist => {
            fill(circle(c, s * 0.95, 20), if b == Badge::Captain { Color::rgb(252, 204, 56) } else { white });
            label = Some(if b == Badge::Captain { "C" } else { "A" });
        }
    }
    if let Some(t) = label {
        let color = ink.alpha(alpha);
        out.push(Prim::Text { at: c, size: s * 1.5, text: t.into(), color, font: Font::Condensed, align: 0.5 });
    }
}

/// Slice of a circle between two vertical chords, used for striped discs.
fn chord(c: Pt, r: f32, x0: f32, x1: f32, rot: f32) -> Vec<Pt> {
    let n = 10;
    let edge = |x: f32| (r * r - x * x).max(0.0).sqrt();
    let xs = (0..=n).map(|i| x0 + (x1 - x0) * i as f32 / n as f32);
    let mut p: Vec<Pt> = xs.clone().map(|x| pt(x, -edge(x))).collect();
    p.extend(xs.rev().map(|x| pt(x, edge(x))));
    p.into_iter().map(|q| c + q.rot(rot)).collect()
}

fn token(c: &mut Ctx, p: &Project, b: &Board, who: &Person, l: &Live, scale: f32) -> Option<(Pt, f32)> {
    let s = c.v.project(P3::on(l.pos, 0.0))?;
    let r = b.ground.sport.token() * b.look.token_scale * scale * s.k;
    let (o, _) = outfit(p, who.team, who.number, who.keeper, who.bib);
    let a = l.alpha;
    let (shirt, trim) = (o.kit.shirt.alpha(a), o.kit.trim.alpha(a));
    if b.look.shadows {
        c.fill(circle(s.p + pt(r * 0.08, r * 0.14), r * 1.06, 32), Color([0, 0, 0, 60]).alpha(a));
    }
    let turn = if b.ground.portrait { l.rot - std::f32::consts::FRAC_PI_2 } else { l.rot };
    if b.look.facing {
        let t = [pt(r * 0.72, r * 0.62), pt(r * 1.62, 0.0), pt(r * 0.72, -r * 0.62)];
        c.fill(rotated(s.p, &t, turn, 1.0), trim);
    }
    let mut under = shirt;
    if b.look.token == Token::Shirt {
        let half = [
            pt(0.22, -0.98), pt(0.52, -0.94), pt(1.18, -0.5), pt(0.9, -0.02), pt(0.62, -0.2), pt(0.62, 1.0),
        ];
        let mut j: Vec<Pt> = half.iter().map(|q| s.p + *q * r).collect();
        j.extend(half.iter().rev().map(|q| s.p + pt(-q.x, q.y) * r));
        c.fill(j.clone(), shirt);
        let mut bar = |x0: f32, y0: f32, x1: f32, y1: f32| {
            c.fill([pt(x0, y0), pt(x1, y0), pt(x1, y1), pt(x0, y1)].iter().map(|q| s.p + *q * r).collect(), trim)
        };
        match o.kit.pattern {
            Pattern::Plain => {}
            Pattern::Stripes => [-0.5, -0.1, 0.3].iter().for_each(|x| bar(*x, -0.9, x + 0.2, 0.98)),
            Pattern::Hoops => [-0.5, 0.0, 0.5].iter().for_each(|y| bar(-0.6, *y, 0.6, y + 0.25)),
            Pattern::Halves => {
                bar(0.0, -0.9, 0.6, 0.98);
                under = shirt.mix(trim, 0.5);
            }
            Pattern::Sash => c.fill([pt(-0.6, 0.6), pt(-0.6, 0.98), pt(0.6, -0.5), pt(0.6, -0.9)].iter().map(|q| s.p + *q * r).collect(), trim),
        }
        if let Some(bib) = o.bib {
            let v = [pt(-0.5, -0.9), pt(0.5, -0.9), pt(0.6, 0.85), pt(-0.6, 0.85)];
            c.fill(v.iter().map(|q| s.p + *q * r).collect(), bib.alpha(a));
            under = bib;
        }
        c.out.push(Prim::Line { pts: j, closed: true, width: (r * 0.09).max(1.0), color: trim.mix(Color::BLACK, 0.25).alpha(a) });
    } else {
        let photo = p.teams[who.team].squad.iter().find(|m| m.number == who.number).and_then(|m| m.photo.clone());
        c.fill(circle(s.p, r, 40), o.bib.map_or(trim, |b| b.alpha(a)));
        let ri = r * if o.bib.is_some() { 0.76 } else { 0.88 };
        c.fill(circle(s.p, ri, 40), shirt);
        match o.kit.pattern {
            Pattern::Plain => {}
            Pattern::Stripes => [-0.75, -0.13, 0.49].iter().for_each(|x| c.fill(chord(s.p, ri, x * ri, (x + 0.26) * ri, 0.0), trim)),
            Pattern::Hoops => [-0.75, -0.13, 0.49].iter().for_each(|x| c.fill(chord(s.p, ri, x * ri, (x + 0.26) * ri, std::f32::consts::FRAC_PI_2), trim)),
            Pattern::Halves => {
                c.fill(chord(s.p, ri, 0.0, ri, 0.0), trim);
                under = shirt.mix(trim, 0.5);
            }
            Pattern::Sash => c.fill(chord(s.p, ri, -0.18 * ri, 0.18 * ri, 0.8), trim),
        }
        if let Some(key) = photo {
            c.out.push(Prim::Image { key, c: s.p, half: pt(ri, ri), rot: 0.0, round: true, alpha: a });
            if b.look.numbers {
                let q = s.p + pt(-r * 0.72, r * 0.66);
                c.fill(circle(q, r * 0.44, 20), shirt);
                c.text(q, r * 0.66, &who.number.to_string(), shirt.ink().alpha(a), Font::Condensed);
            }
            return Some((s.p + pt(0.0, r * 1.05), r));
        }
    }
    if b.look.numbers {
        let ink = under.ink().alpha(a);
        if o.kit.pattern != Pattern::Plain && o.bib.is_none() {
            // Numbers on patterned kits need a calm patch behind them.
            c.fill(circle(s.p, r * 0.58, 28), under.alpha(0.92 * a));
        }
        let up = if b.look.token == Token::Shirt { r * 0.08 } else { 0.0 };
        c.text(s.p + pt(0.0, up), r * 1.22, &who.number.to_string(), ink, Font::Condensed);
    }
    Some((s.p + pt(0.0, r * 1.05), r))
}

fn ball(c: &mut Ctx, b: &Board, l: &Live, scale: f32) {
    let kind = b.ground.sport.ball();
    let flat = !c.v.is_3d();
    let real = match kind {
        BallKind::Small => 0.05,
        BallKind::Puck | BallKind::Shuttle => 0.07,
        _ => 0.12,
    };
    let r = scale * if flat { b.ground.sport.token() * 0.52 * b.look.token_scale } else { (real * prop_scale(b.ground.sport, c.v) * 1.5).max(0.09) };
    let Some(g) = c.v.project(P3::on(l.pos, 0.0)) else { return };
    let Some(mut s) = c.v.project(P3::on(l.pos, l.z + if flat { 0.0 } else { r })) else { return };
    // From above, height shows as the ball growing and leaving its shadow.
    let mut rp = r * s.k;
    if flat {
        rp *= 1.0 + (l.z * 0.05).min(0.8);
        s.p.y -= l.z * s.k * 0.35;
    }
    let a = l.alpha;
    let shade = Color([0, 0, 0, 80]).alpha(a);
    if flat {
        c.fill(circle(g.p + pt(rp * 0.12, rp * 0.2), rp, 24), shade);
    } else {
        c.ground(&circle(l.pos, r, 16), shade);
    }
    let roll = l.gait * 1.7;
    let disc = |c: &mut Ctx, k: f32, col: Color| c.fill(circle(s.p, rp * k, 28), col.alpha(a));
    let ink = Color::rgb(28, 32, 38);
    match kind {
        BallKind::Football => {
            disc(c, 1.0, ink);
            disc(c, 0.88, Color::rgb(250, 250, 248));
            c.fill((0..5).map(|i| polar(s.p, rp * 0.36, roll + i as f32 * 1.25664)).collect(), ink.alpha(a));
            for i in 0..5 {
                let q = polar(s.p, rp * 0.7, roll + 0.628 + i as f32 * 1.25664);
                c.fill(circle(q, rp * 0.14, 8), ink.alpha(a));
            }
        }
        BallKind::Orange | BallKind::Volley => {
            let (base, seam) = if kind == BallKind::Orange {
                (Color::rgb(222, 112, 44), ink)
            } else {
                (Color::rgb(250, 214, 80), Color::rgb(38, 86, 158))
            };
            disc(c, 1.0, seam);
            disc(c, 0.9, base);
            for q in [0.0, std::f32::consts::FRAC_PI_2] {
                let pts = vec![polar(s.p, rp * 0.9, roll + q), polar(s.p, -rp * 0.9, roll + q)];
                c.out.push(Prim::Line { pts, closed: false, width: (rp * 0.13).max(0.8), color: seam.alpha(a) });
            }
        }
        BallKind::Puck => {
            disc(c, 1.0, Color::rgb(230, 234, 238));
            disc(c, 0.86, Color::rgb(24, 26, 30));
        }
        BallKind::Small => {
            disc(c, 1.0, ink);
            let lime = matches!(b.ground.sport, Sport::Tennis | Sport::Padel);
            disc(c, 0.86, if lime { Color::rgb(212, 236, 70) } else { Color::rgb(252, 252, 250) });
        }
        BallKind::Oval => {
            let turn = l.rot + if b.ground.portrait { -std::f32::consts::FRAC_PI_2 } else { 0.0 };
            let e = |k: f32| rotated(s.p, &ellipse(pt(0.0, 0.0), rp * 1.35 * k, rp * 0.85 * k, 28), turn, 1.0);
            c.fill(e(1.0), Color::rgb(250, 246, 238).alpha(a));
            c.fill(e(0.86), Color::rgb(142, 78, 44).alpha(a));
            let lace = rotated(s.p, &[pt(-rp * 0.45, 0.0), pt(rp * 0.45, 0.0)], turn, 1.0);
            c.out.push(Prim::Line { pts: lace, closed: false, width: (rp * 0.14).max(0.8), color: Color::WHITE.alpha(a) });
        }
        BallKind::Shuttle => {
            c.fill(rotated(s.p, &[pt(0.0, -0.4), pt(1.3, -0.95), pt(1.3, 0.95), pt(0.0, 0.4)], l.rot + std::f32::consts::PI, rp), Color::WHITE.alpha(a));
            disc(c, 0.55, Color::rgb(210, 60, 50));
        }
    }
}

fn item(c: &mut Ctx, b: &Board, it: Item, color: Color, l: &Live, scale: f32) {
    let k = scale * prop_scale(b.ground.sport, c.v) * if c.v.is_3d() { 1.0 } else { 0.85 };
    let col = color.alpha(l.alpha);
    let dark = color.mix(Color::BLACK, 0.35).alpha(l.alpha);
    let lite = color.mix(Color::WHITE, 0.35).alpha(l.alpha);
    let q = |x: f32, y: f32, z: f32| P3::on(l.pos + pt(x, y).rot(l.rot) * k, z * k);
    let g = |x: f32, y: f32| l.pos + pt(x, y).rot(l.rot) * k;
    let cone = |c: &mut Ctx, r: f32, h: f32, top: f32| {
        let mut pts: Vec<Pt> = vec![];
        for (rad, z) in [(r, 0.0), (top, h)] {
            pts.extend(circle(l.pos, rad * k, 24).iter().filter_map(|p| c.v.project(P3::on(*p, z * k))).map(|s| s.p));
        }
        c.fill(hull(&pts), col);
    };
    let slab = |c: &mut Ctx, w: f32, d: f32, h: f32, top: Color, side: Color| {
        let e = [(-w, -d), (w, -d), (w, d), (-w, d)];
        let mut all: Vec<Pt> = vec![];
        for z in [0.0, h] {
            all.extend(e.iter().filter_map(|(x, y)| c.v.project(q(*x, *y, z))).map(|s| s.p));
        }
        c.fill(hull(&all), side);
        c.face(&e.map(|(x, y)| q(x, y, h)), top);
    };
    match it {
        Item::Cone => {
            c.ground(&[g(-0.24, -0.24), g(0.24, -0.24), g(0.24, 0.24), g(-0.24, 0.24)], dark);
            cone(c, 0.18, 0.5, 0.035);
            let band: Vec<P3> = circle(l.pos, 0.115 * k, 20).iter().map(|p| P3::on(*p, 0.23 * k)).collect();
            c.path(&band, true, 0.05 * k, 1.0, Color::WHITE.alpha(l.alpha));
        }
        Item::Marker => {
            cone(c, 0.2, 0.06, 0.1);
            let hole: Vec<P3> = circle(l.pos, 0.075 * k, 16).iter().map(|p| P3::on(*p, 0.06 * k)).collect();
            c.face(&hole, dark);
        }
        Item::Pole => {
            c.ground(&circle(l.pos, 0.17 * k, 20), dark);
            c.post(q(0.0, 0.0, 0.0), q(0.0, 0.0, 1.7), 0.035 * k, col);
            if !c.v.is_3d() {
                c.ground(&circle(l.pos, 0.09 * k, 16), lite);
            }
        }
        Item::Flag => {
            c.post(q(0.0, 0.0, 0.0), q(0.0, 0.0, 1.5), 0.025 * k, Color::rgb(240, 240, 236).alpha(l.alpha));
            if c.v.is_3d() {
                c.face(&[q(0.0, 0.0, 1.5), q(0.45, 0.0, 1.35), q(0.0, 0.0, 1.15)], col);
            } else {
                c.ground(&[g(0.0, -0.3), g(0.6, 0.0), g(0.0, 0.3)], col);
            }
        }
        Item::Hurdle => {
            for s in [-0.35, 0.35] {
                c.post(q(-0.18, s, 0.02), q(0.18, s, 0.02), 0.025 * k, dark);
                c.post(q(0.0, s, 0.0), q(0.0, s, 0.32), 0.025 * k, col);
            }
            c.post(q(0.0, -0.35, 0.32), q(0.0, 0.35, 0.32), 0.035 * k, col);
        }
        Item::Ladder => {
            for s in [-0.25, 0.25] {
                c.path(&[q(-2.0, s, 0.02), q(2.0, s, 0.02)], false, 0.04 * k, 1.0, dark);
            }
            for i in 0..=8 {
                let x = -2.0 + 0.5 * i as f32;
                c.path(&[q(x, -0.25, 0.02), q(x, 0.25, 0.02)], false, 0.055 * k, 1.2, col);
            }
        }
        Item::Hoop => c.gpath(&circle(l.pos, 0.36 * k, 36), true, 0.05 * k, 1.5, col),
        Item::Mannequin => {
            c.post(q(0.0, -0.2, 0.0), q(0.0, -0.13, 0.75), 0.03 * k, dark);
            c.post(q(0.0, 0.2, 0.0), q(0.0, 0.13, 0.75), 0.03 * k, dark);
            c.post(q(0.0, 0.0, 0.8), q(0.0, 0.0, 1.35), 0.22 * k, col);
            c.post(q(0.0, 0.0, 1.68), q(0.0, 0.0, 1.7), 0.12 * k, col);
            if !c.v.is_3d() {
                let e: Vec<Pt> = ellipse(pt(0.0, 0.0), 0.16, 0.34, 24);
                c.ground(&rotated(l.pos, &e, l.rot, k), col);
                c.ground(&circle(l.pos, 0.13 * k, 18), lite);
            }
        }
        Item::MiniGoal => goal_parts(c, l.pos, l.rot, 1.5 * k, 1.0 * k, 0.7 * k, col),
        Item::Goal => {
            let fixed = b.ground.sport.pitch(b.ground.length, b.ground.width).goals.first().copied();
            let (w, h, d) = match fixed {
                Some(f) if f.kind == GoalKind::Net => (f.width, f.height, f.depth),
                _ => (5.0, 2.0, 1.5),
            };
            goal_parts(c, l.pos, l.rot, w * scale, h * scale, d * scale, col);
        }
        Item::Step => slab(c, 0.22, 0.5, 0.18, lite, col),
        Item::Rebounder => {
            let f = [q(0.25, -0.6, 0.05), q(0.25, 0.6, 0.05), q(-0.25, 0.6, 1.0), q(-0.25, -0.6, 1.0)];
            c.face(&f, Color::WHITE.alpha(0.45 * l.alpha));
            c.path(&f, true, 0.06 * k, 1.5, col);
        }
        Item::Bench => {
            for s in [-1.0, 1.0] {
                c.post(q(0.0, s, 0.0), q(0.0, s, 0.42), 0.05 * k, dark);
            }
            c.face(&[q(-0.18, -1.25, 0.45), q(0.18, -1.25, 0.45), q(0.18, 1.25, 0.45), q(-0.18, 1.25, 0.45)], col);
        }
        Item::Mat => slab(c, 0.5, 0.95, 0.05, col, dark),
    }
}

/// Radius in metres used to select an object on the flat plan.
pub fn reach(b: &Board, o: &Object) -> f32 {
    let t = b.ground.sport.token();
    let k = (t / 0.45).max(0.8) * 0.85 * o.scale;
    match &o.kind {
        Kind::Player { .. } => t * 1.1 * o.scale * b.look.token_scale,
        Kind::Ball => t * 0.5 * o.scale * b.look.token_scale,
        Kind::Item { item, .. } => match item {
            Item::Ladder => 1.1 * k,
            Item::Goal => 2.2 * o.scale,
            Item::Bench | Item::MiniGoal | Item::Mat => 0.8 * k,
            Item::Rebounder | Item::Step => 0.55 * k,
            _ => 0.4 * k,
        },
        Kind::Text { .. } => t * 1.2 * o.scale,
        Kind::Picture { .. } => t * 1.5 * o.scale,
        Kind::Draw { .. } | Kind::Link { .. } => 0.0,
    }
}

/// Corner points of a link: straight between players, or the outer shape when filled.
pub fn link_points(ids: &[Id], closed: bool, live: &LiveMap) -> Vec<Pt> {
    let p: Vec<Pt> = ids.iter().filter_map(|i| live.get(i)).filter(|l| l.alpha > 0.5).map(|l| l.pos).collect();
    if closed && p.len() > 2 { hull(&p) } else { p }
}

/// Everything on top of the ground.
pub fn objects(p: &Project, b: &Board, live: &LiveMap, v: &View, opt: &Opts) -> Vec<Prim> {
    let mut c = Ctx { v, out: vec![] };
    let g = &b.ground;
    let unit = g.sport.token() * 0.17;
    let shown = |o: &&Object| live.get(&o.id).is_some_and(|l| l.alpha > 0.01);
    if b.look.voronoi {
        let mut sites = vec![];
        for o in b.objects.iter().filter(shown) {
            if let Kind::Player { team, keeper, .. } = &o.kind {
                let t = &p.teams[*team];
                let col = if *keeper { t.keeper_kit.shirt } else { t.kit.shirt };
                sites.push((live[&o.id].pos, col));
            }
        }
        let (l, w) = (g.length / 2.0, g.width / 2.0);
        let bounds = [pt(-l, -w), pt(l, -w), pt(l, w), pt(-l, w)];
        let pts: Vec<Pt> = sites.iter().map(|s| s.0).collect();
        for (cell, (_, col)) in voronoi(&pts, &bounds).iter().zip(&sites) {
            c.ground(cell, col.alpha(0.34));
            c.gpath(cell, true, unit * 0.35, 1.0, Color::WHITE.alpha(0.55));
        }
    }
    // Flat layer: areas, links, lines, then runs and trails.
    for o in b.objects.iter().filter(shown) {
        let l = &live[&o.id];
        match &o.kind {
            Kind::Draw { shape, points, stroke } => {
                let (pts, closed) = draw_outline(*shape, points, l, o.scale);
                c.stroke(&pts, closed, stroke, unit, l.alpha);
            }
            Kind::Link { ids, closed, stroke } => {
                let pts = link_points(ids, *closed, live);
                c.stroke(&pts, *closed && pts.len() > 2, stroke, unit, l.alpha);
            }
            Kind::Picture { image, aspect } => {
                if let Some(s) = v.project(P3::on(l.pos, 0.0)) {
                    let h = g.sport.token() * 1.3 * o.scale * s.k;
                    let half = pt(h * aspect.max(0.05), h);
                    let up = if v.is_3d() { pt(0.0, -h) } else { pt(0.0, 0.0) };
                    let rot = if v.is_3d() { 0.0 } else { l.rot };
                    c.out.push(Prim::Image { key: image.clone(), c: s.p + up, half, rot, round: false, alpha: l.alpha });
                }
            }
            _ => {}
        }
    }
    if let Some(frame) = opt.runs.filter(|f| *f > 0 && b.look.runs) {
        for o in b.objects.iter().filter(shown) {
            let path = route(b, frame, o.id);
            let r = g.sport.token();
            if !b.state(frame - 1, o.id).visible || length(&path) < r * 1.2 {
                continue;
            }
            let (color, dash) = match &o.kind {
                Kind::Player { team, .. } => (p.teams[*team].kit.shirt.mix(Color::WHITE, 0.35), Dash::Dashed),
                Kind::Ball => (Color::WHITE, Dash::Dotted),
                _ => continue,
            };
            let to = length(&path) - if matches!(o.kind, Kind::Ball) { r * 0.5 } else { r * 1.1 };
            let st = Stroke { color, width: 0.8, dash, ..Default::default() };
            c.stroke(&slice(&path, 0.0, to), false, &st, unit, 0.85);
            c.gpath(&circle(path[0], r * 0.5, 24), true, unit * 0.5, 1.0, color.alpha(0.6));
        }
    }
    for o in b.objects.iter().filter(shown) {
        let l = &live[&o.id];
        if o.trail && l.trail.len() > 1 {
            let col = match &o.kind {
                Kind::Player { team, .. } => p.teams[*team].kit.shirt.mix(Color::WHITE, 0.25),
                _ => Color::rgb(255, 236, 150),
            };
            let total = length(&l.trail);
            for i in 0..12 {
                let t = i as f32 / 12.0;
                let part = slice(&l.trail, total * t, total * (t + 1.0 / 12.0));
                c.gpath(&part, false, unit * (0.8 + 2.4 * t), 1.0, col.alpha(0.12 + 0.6 * t));
            }
        }
        if let Some(h) = o.highlight {
            let r = reach(b, o).max(g.sport.token()) * 1.05;
            let pulse = 1.0 + 0.12 * (opt.time * 4.0).sin();
            c.ground(&circle(l.pos, r * 1.55 * pulse, 40), h.alpha(0.3 * l.alpha));
            c.gpath(&circle(l.pos, r * 1.55 * pulse, 40), true, unit * 0.9, 1.5, h.alpha(l.alpha));
            if v.is_3d() {
                // A soft beam marks the player from any camera.
                let up = r * 7.0;
                let ring = circle(l.pos, r * 1.2, 24);
                let mut pts: Vec<Pt> = ring.iter().filter_map(|q| v.project(P3::on(*q, 0.0))).map(|s| s.p).collect();
                pts.extend(v.project(P3::on(l.pos, up)).map(|s| s.p));
                c.fill(hull(&pts), h.alpha(0.2 * l.alpha));
            }
        }
    }
    // Standing things, farthest first.
    let pitch = g.sport.pitch(g.length, g.width);
    enum Thing<'a> {
        Goal(crate::sports::Goal),
        Net,
        Obj(&'a Object, &'a Live),
    }
    let (min, max) = visible(b);
    let mut things: Vec<(f32, Thing)> = vec![];
    let depth = |q: Pt| v.project(P3::on(q, 0.0)).map_or(-1.0, |s| s.depth);
    if g.show_goals && g.photo.is_none() {
        for q in &pitch.goals {
            if q.at.x >= min.x && q.at.x <= max.x {
                let back = if q.at.x > 0.0 { 0.3 } else { -0.3 };
                things.push((if v.is_3d() { depth(q.at + pt(back, 0.0)) } else { 9.0 }, Thing::Goal(*q)));
            }
        }
        if pitch.net.is_some() && min.x < 0.0 && max.x > 0.0 {
            things.push((if v.is_3d() { depth(pt(0.0, 0.0)) } else { 8.0 }, Thing::Net));
        }
    }
    for o in b.objects.iter().filter(shown).filter(|o| Some(o.id) != opt.eye) {
        let l = &live[&o.id];
        let layer = match o.kind {
            Kind::Item { .. } => 5.0,
            Kind::Player { .. } => 4.0,
            Kind::Ball => 3.0,
            Kind::Text { .. } => 2.0,
            _ => continue,
        };
        things.push((if v.is_3d() { depth(l.pos) } else { layer }, Thing::Obj(o, l)));
    }
    things.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut labels = vec![];
    for (_, t) in &things {
        match t {
            Thing::Goal(q) => fixed_goal(&mut c, q, g.sport),
            Thing::Net => centre_net(&mut c, g.width / 2.0, pitch.net.unwrap_or(1.0)),
            Thing::Obj(o, l) => match &o.kind {
                Kind::Player { team, number, name, keeper, bib, badges } => {
                    let who = Person { team: *team, number: *number, name, keeper: *keeper, bib: *bib, badges };
                    let at = if v.is_3d() || b.look.token == Token::Body {
                        body(&mut c, p, b, &who, l, o.scale)
                    } else {
                        token(&mut c, p, b, &who, l, o.scale)
                    };
                    let Some((at, r)) = at else { continue };
                    let (at, size) = if v.is_3d() {
                        (at, (r * 0.3).clamp(9.0, 26.0))
                    } else {
                        let r = g.sport.token() * b.look.token_scale * o.scale * v.project(p3(0., 0., 0.)).map_or(1.0, |s| s.k);
                        let base = v.project(P3::on(l.pos, 0.0)).map_or(at, |s| s.p);
                        (base + pt(0.0, r * 1.75), r * 0.95)
                    };
                    for (i, q) in who.badges.iter().enumerate() {
                        let s = size * 0.55;
                        let up = if v.is_3d() { size * 1.4 } else { size * 3.1 };
                        let x = (i as f32 - (who.badges.len() as f32 - 1.0) / 2.0) * s * 2.3;
                        badge(&mut labels, *q, at + pt(x, -up), s, l.alpha);
                    }
                    if b.look.names && !who.name.is_empty() {
                        let w = crate::text::width(who.name, Font::Bold, size);
                        let (hw, hh) = (w / 2.0 + size * 0.2, size * 0.62);
                        let pts = capsule(at + pt(-hw + size * 0.3, 0.0), hh, at + pt(hw - size * 0.3, 0.0), hh);
                        labels.push(Prim::Fill { pts, color: Color([14, 20, 26, 170]).alpha(l.alpha) });
                        labels.push(Prim::Text { at, size, text: who.name.into(), color: Color::WHITE.alpha(l.alpha), font: Font::Bold, align: 0.5 });
                    }
                }
                Kind::Ball => ball(&mut c, b, l, o.scale),
                Kind::Item { item: it, color } => item(&mut c, b, *it, *color, l, o.scale),
                Kind::Text { text, color, back } => {
                    let up = if v.is_3d() { 1.0 } else { 0.0 };
                    let Some(s) = v.project(P3::on(l.pos, up)) else { continue };
                    let size = g.sport.token() * 1.5 * o.scale * s.k;
                    let lines: Vec<&str> = text.lines().collect();
                    let w = lines.iter().map(|t| crate::text::width(t, Font::Bold, size)).fold(0.0, f32::max);
                    let h = lines.len() as f32 * size * 1.2;
                    if let Some(bg) = back {
                        let (x, y) = (w / 2.0 + size * 0.4, h / 2.0 + size * 0.2);
                        let q = vec![s.p + pt(-x, -y), s.p + pt(x, -y), s.p + pt(x, y), s.p + pt(-x, y)];
                        labels.push(Prim::Fill { pts: q, color: bg.alpha(l.alpha) });
                    }
                    for (i, t) in lines.iter().enumerate() {
                        let at = s.p + pt(0.0, (i as f32 + 0.5) * size * 1.2 - h / 2.0);
                        labels.push(Prim::Text { at, size, text: (*t).into(), color: color.alpha(l.alpha), font: Font::Bold, align: 0.5 });
                    }
                }
                _ => {}
            },
        }
    }
    c.out.extend(labels);
    c.out
}

/// A caption bar along the bottom of the picture.
pub fn caption(text: &str, w: f32, h: f32) -> Vec<Prim> {
    if text.trim().is_empty() {
        return vec![];
    }
    let size = (h * 0.036).max(11.0);
    let lines = crate::text::wrap(text, Font::Bold, size, w * 0.8);
    let hh = size * 1.3 * lines.len() as f32 / 2.0 + size * 0.45;
    let widest = lines.iter().map(|l| crate::text::width(l, Font::Bold, size)).fold(0.0, f32::max);
    let (c, hw) = (pt(w / 2.0, h - hh - size), widest / 2.0 + size);
    let q = vec![c + pt(-hw, -hh), c + pt(hw, -hh), c + pt(hw, hh), c + pt(-hw, hh)];
    let mut out = vec![Prim::Fill { pts: q, color: Color([14, 20, 26, 205]) }];
    let n = lines.len() as f32;
    for (i, t) in lines.into_iter().enumerate() {
        let at = c + pt(0.0, (i as f32 - (n - 1.0) / 2.0) * size * 1.3);
        out.push(Prim::Text { at, size, text: t, color: Color::WHITE, font: Font::Bold, align: 0.5 });
    }
    out
}
