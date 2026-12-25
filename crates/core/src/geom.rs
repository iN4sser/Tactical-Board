//! Plane geometry shared by the scene, the animator and the editor.
use serde::{Deserialize, Serialize};

/// A point on the pitch in metres (origin at the centre spot), or on a canvas in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

pub const fn pt(x: f32, y: f32) -> Pt {
    Pt { x, y }
}

impl std::ops::Add for Pt {
    type Output = Pt;
    fn add(self, o: Pt) -> Pt {
        pt(self.x + o.x, self.y + o.y)
    }
}
impl std::ops::Sub for Pt {
    type Output = Pt;
    fn sub(self, o: Pt) -> Pt {
        pt(self.x - o.x, self.y - o.y)
    }
}
impl std::ops::Mul<f32> for Pt {
    type Output = Pt;
    fn mul(self, k: f32) -> Pt {
        pt(self.x * k, self.y * k)
    }
}

impl Pt {
    pub fn len(self) -> f32 {
        self.x.hypot(self.y)
    }
    pub fn dist(self, o: Pt) -> f32 {
        (self - o).len()
    }
    pub fn lerp(self, o: Pt, t: f32) -> Pt {
        self + (o - self) * t
    }
    pub fn angle(self) -> f32 {
        self.y.atan2(self.x)
    }
    pub fn rot(self, a: f32) -> Pt {
        let (s, c) = a.sin_cos();
        pt(self.x * c - self.y * s, self.x * s + self.y * c)
    }
    pub fn norm(self) -> Pt {
        let l = self.len();
        if l < 1e-6 { pt(0.0, 0.0) } else { self * (1.0 / l) }
    }
    pub fn perp(self) -> Pt {
        pt(-self.y, self.x)
    }
}

pub fn polar(c: Pt, r: f32, a: f32) -> Pt {
    c + pt(a.cos(), a.sin()) * r
}

pub fn circle(c: Pt, r: f32, n: usize) -> Vec<Pt> {
    ellipse(c, r, r, n)
}

pub fn ellipse(c: Pt, rx: f32, ry: f32, n: usize) -> Vec<Pt> {
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            c + pt(a.cos() * rx, a.sin() * ry)
        })
        .collect()
}

pub fn arc(c: Pt, r: f32, a0: f32, a1: f32) -> Vec<Pt> {
    let n = (((a1 - a0).abs() / 0.12).ceil() as usize).max(2);
    (0..=n).map(|i| polar(c, r, a0 + (a1 - a0) * i as f32 / n as f32)).collect()
}

/// Smooth curve through every given point (centripetal-ish Catmull-Rom).
pub fn smooth(p: &[Pt]) -> Vec<Pt> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let n = p.len();
    let mut out = Vec::with_capacity(n * 12);
    for i in 0..n - 1 {
        let a = if i == 0 { p[0] * 2.0 - p[1] } else { p[i - 1] };
        let (b, c) = (p[i], p[i + 1]);
        let d = if i + 2 < n { p[i + 2] } else { p[n - 1] * 2.0 - p[n - 2] };
        for s in 0..12 {
            let t = s as f32 / 12.0;
            let (t2, t3) = (t * t, t * t * t);
            out.push(
                (b * 2.0 + (c - a) * t + (a * 2.0 - b * 5.0 + c * 4.0 - d) * t2
                    + (b * 3.0 - a - c * 3.0 + d) * t3)
                    * 0.5,
            );
        }
    }
    out.push(p[n - 1]);
    out
}

pub fn length(p: &[Pt]) -> f32 {
    p.windows(2).map(|w| w[0].dist(w[1])).sum()
}

/// Position and heading at `dist` along a polyline.
pub fn along(p: &[Pt], dist: f32) -> (Pt, f32) {
    let mut left = dist.max(0.0);
    let mut heading = 0.0;
    for w in p.windows(2) {
        let l = w[0].dist(w[1]);
        if l < 1e-6 {
            continue;
        }
        heading = (w[1] - w[0]).angle();
        if left <= l {
            return (w[0].lerp(w[1], left / l), heading);
        }
        left -= l;
    }
    (p.last().copied().unwrap_or_default(), heading)
}

/// The part of a polyline between two distances.
pub fn slice(p: &[Pt], from: f32, to: f32) -> Vec<Pt> {
    let total = length(p);
    let (from, to) = (from.clamp(0.0, total), to.clamp(0.0, total));
    if to - from < 1e-5 {
        return vec![];
    }
    let mut out = vec![along(p, from).0];
    let mut d = 0.0;
    for w in p.windows(2) {
        d += w[0].dist(w[1]);
        if d > from + 1e-4 && d < to - 1e-4 {
            out.push(w[1]);
        }
    }
    out.push(along(p, to).0);
    out
}

/// Zig-zag wave along a path: the usual symbol for dribbling or skating with the puck.
pub fn wavy(p: &[Pt], amp: f32, wave: f32) -> Vec<Pt> {
    let total = length(p);
    let n = ((total / wave * 12.0) as usize).clamp(2, 2000);
    (0..=n)
        .map(|i| {
            let d = total * i as f32 / n as f32;
            let (c, h) = along(p, d);
            let fade = (d / wave).min((total - d) / wave).clamp(0.0, 1.0);
            c + pt(0.0, (d / wave * std::f32::consts::TAU).sin() * amp * fade).rot(h)
        })
        .collect()
}

pub fn offset(p: &[Pt], by: f32) -> Vec<Pt> {
    (0..p.len())
        .map(|i| {
            let a = p[i.saturating_sub(1)];
            let b = p[(i + 1).min(p.len() - 1)];
            p[i] + (b - a).norm().perp() * by
        })
        .collect()
}

/// Ramer-Douglas-Peucker, used to clean up freehand strokes.
pub fn simplify(p: &[Pt], eps: f32) -> Vec<Pt> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let (a, b) = (p[0], p[p.len() - 1]);
    let (mut far, mut idx) = (0.0, 0);
    for (i, q) in p.iter().enumerate().take(p.len() - 1).skip(1) {
        let d = seg_dist(*q, a, b);
        if d > far {
            (far, idx) = (d, i);
        }
    }
    if far <= eps {
        return vec![a, b];
    }
    let mut l = simplify(&p[..=idx], eps);
    l.pop();
    l.extend(simplify(&p[idx..], eps));
    l
}

pub fn seg_dist(p: Pt, a: Pt, b: Pt) -> f32 {
    let d = b - a;
    let l2 = d.x * d.x + d.y * d.y;
    if l2 < 1e-9 {
        return p.dist(a);
    }
    let t = (((p.x - a.x) * d.x + (p.y - a.y) * d.y) / l2).clamp(0.0, 1.0);
    p.dist(a + d * t)
}

pub fn path_dist(p: Pt, path: &[Pt], closed: bool) -> f32 {
    let mut best = path.windows(2).map(|w| seg_dist(p, w[0], w[1])).fold(f32::MAX, f32::min);
    if closed && path.len() > 2 {
        best = best.min(seg_dist(p, path[path.len() - 1], path[0]));
    }
    best
}

pub fn inside(p: Pt, poly: &[Pt]) -> bool {
    let mut c = false;
    let mut j = poly.len().wrapping_sub(1);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            c = !c;
        }
        j = i;
    }
    c
}

pub fn area(p: &[Pt]) -> f32 {
    (0..p.len())
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            a.x * b.y - b.x * a.y
        })
        .sum::<f32>()
        * 0.5
}

/// Ear clipping. Returns index triples; tolerates self-intersecting input by stopping early.
pub fn triangulate(p: &[Pt]) -> Vec<[usize; 3]> {
    let mut idx: Vec<usize> = (0..p.len()).collect();
    if area(p) < 0.0 {
        idx.reverse();
    }
    let cross = |a: Pt, b: Pt, c: Pt| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let mut out = vec![];
    while idx.len() > 3 {
        let n = idx.len();
        let ear = (0..n).find(|&i| {
            let (ia, ib, ic) = (idx[(i + n - 1) % n], idx[i], idx[(i + 1) % n]);
            let (a, b, c) = (p[ia], p[ib], p[ic]);
            cross(a, b, c) > 0.0
                && idx.iter().all(|&k| {
                    k == ia || k == ib || k == ic || {
                        let q = p[k];
                        !(cross(a, b, q) >= 0.0 && cross(b, c, q) >= 0.0 && cross(c, a, q) >= 0.0)
                    }
                })
        });
        // Degenerate remainder (duplicate or collinear points): drop a vertex and carry on.
        let i = ear.unwrap_or(0);
        if ear.is_some() {
            out.push([idx[(i + n - 1) % n], idx[i], idx[(i + 1) % n]]);
        }
        idx.remove(i);
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

/// Keep the part of a convex polygon where `(p - o) · n <= 0`.
fn clip_half(poly: &[Pt], o: Pt, n: Pt) -> Vec<Pt> {
    let side = |p: Pt| (p.x - o.x) * n.x + (p.y - o.y) * n.y;
    let mut out = vec![];
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (da, db) = (side(a), side(b));
        if da <= 0.0 {
            out.push(a);
        }
        if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
            out.push(a.lerp(b, da / (da - db)));
        }
    }
    out
}

/// Voronoi cells clipped to a convex boundary: the area each player reaches first.
pub fn voronoi(sites: &[Pt], bounds: &[Pt]) -> Vec<Vec<Pt>> {
    sites
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut cell = bounds.to_vec();
            for (j, o) in sites.iter().enumerate() {
                let gap = s.dist(*o);
                if i == j || gap < 1e-3 {
                    continue;
                }
                cell = clip_half(&cell, s.lerp(*o, 0.5), *o - *s);
                if cell.is_empty() {
                    break;
                }
            }
            cell
        })
        .collect()
}

pub fn hull(points: &[Pt]) -> Vec<Pt> {
    let mut p = points.to_vec();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    if p.len() < 3 {
        return p;
    }
    let cross = |o: Pt, a: Pt, b: Pt| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let mut h: Vec<Pt> = vec![];
    for pass in 0..2 {
        let start = h.len();
        let iter: Box<dyn Iterator<Item = &Pt>> =
            if pass == 0 { Box::new(p.iter()) } else { Box::new(p.iter().rev()) };
        for q in iter {
            while h.len() >= start + 2 && cross(h[h.len() - 2], h[h.len() - 1], *q) <= 0.0 {
                h.pop();
            }
            h.push(*q);
        }
        h.pop();
    }
    h
}

/// Clip a segment to an axis-aligned box.
pub fn clip_seg(a: Pt, b: Pt, min: Pt, max: Pt) -> Option<(Pt, Pt)> {
    let d = b - a;
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (p, q) in [
        (-d.x, a.x - min.x),
        (d.x, max.x - a.x),
        (-d.y, a.y - min.y),
        (d.y, max.y - a.y),
    ] {
        if p.abs() < 1e-9 {
            if q < 0.0 {
                return None;
            }
        } else if p < 0.0 {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    (t0 <= t1).then(|| (a.lerp(b, t0), a.lerp(b, t1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voronoi_cells_cover_the_pitch_and_contain_their_player() {
        let b = [pt(-50., -30.), pt(50., -30.), pt(50., 30.), pt(-50., 30.)];
        let s = [pt(-20., 0.), pt(10., 5.), pt(30., -12.), pt(0., 25.)];
        let cells = voronoi(&s, &b);
        let sum: f32 = cells.iter().map(|c| area(c).abs()).sum();
        assert!((sum - 6000.0).abs() < 1.0, "{sum}");
        for (c, p) in cells.iter().zip(s) {
            assert!(inside(p, c));
        }
    }

    #[test]
    fn triangulation_keeps_area_of_concave_shape() {
        let l = [pt(0., 0.), pt(4., 0.), pt(4., 1.), pt(1., 1.), pt(1., 4.), pt(0., 4.)];
        for shape in [l.to_vec(), l.iter().rev().copied().collect()] {
            let sum: f32 =
                triangulate(&shape).iter().map(|t| area(&t.map(|i| shape[i])).abs()).sum();
            assert!((sum - 7.0).abs() < 1e-3, "{sum}");
        }
    }

    #[test]
    fn along_and_slice_follow_distance() {
        let p = [pt(0., 0.), pt(10., 0.), pt(10., 10.)];
        assert_eq!(along(&p, 15.0).0, pt(10., 5.));
        assert!((length(&slice(&p, 4.0, 13.0)) - 9.0).abs() < 1e-3);
        assert!(slice(&p, 5.0, 5.0).is_empty());
    }

    #[test]
    fn smooth_passes_through_points() {
        let p = [pt(0., 0.), pt(5., 5.), pt(10., 0.)];
        let s = smooth(&p);
        assert!(s.iter().any(|q| q.dist(p[1]) < 1e-3));
        assert_eq!(s.last(), Some(&p[2]));
    }

    #[test]
    fn hull_drops_inner_points() {
        assert_eq!(hull(&[pt(0., 0.), pt(4., 0.), pt(4., 4.), pt(0., 4.), pt(2., 2.)]).len(), 4);
    }
}
