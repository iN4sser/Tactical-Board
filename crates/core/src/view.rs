//! Projection from the pitch (metres) to the canvas (pixels): flat plan or 3D camera.
use crate::geom::{Pt, pt};
use crate::model::{Area, Board};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct P3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
pub const fn p3(x: f32, y: f32, z: f32) -> P3 {
    P3 { x, y, z }
}
impl P3 {
    pub fn on(p: Pt, z: f32) -> P3 {
        p3(p.x, p.y, z)
    }
    pub fn flat(self) -> Pt {
        pt(self.x, self.y)
    }
    fn sub(self, o: P3) -> P3 {
        p3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    pub fn lerp(self, o: P3, t: f32) -> P3 {
        p3(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t, self.z + (o.z - self.z) * t)
    }
    fn dot(self, o: P3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    fn cross(self, o: P3) -> P3 {
        p3(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    fn norm(self) -> P3 {
        let l = self.dot(self).sqrt().max(1e-6);
        p3(self.x / l, self.y / l, self.z / l)
    }
}

/// Orbit camera. Angles in radians.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Camera {
    pub target: Pt,
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub fov: f32,
}
impl Default for Camera {
    fn default() -> Self {
        Camera { target: pt(0.0, 0.0), yaw: 0.0, pitch: 0.62, dist: 90.0, fov: 0.7 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Tactical,
    Broadcast,
    BehindLeft,
    BehindRight,
    Corner,
    Top,
}
impl Preset {
    pub const ALL: [Preset; 6] = [
        Preset::Tactical,
        Preset::Broadcast,
        Preset::BehindLeft,
        Preset::BehindRight,
        Preset::Corner,
        Preset::Top,
    ];
    pub fn key(self) -> &'static str {
        ["cam.tactical", "cam.broadcast", "cam.behindleft", "cam.behindright", "cam.corner", "cam.top"]
            [self as usize]
    }
}

impl Camera {
    pub fn preset(p: Preset, b: &Board) -> Camera {
        use std::f32::consts::FRAC_PI_2;
        let (s0, s1) = b.ground.area.span();
        let l = b.ground.length * (s1 - s0);
        let c = pt(b.ground.length * (s0 + s1) / 2.0, 0.0);
        let r = l.max(b.ground.width * 1.3);
        let cam = |target, yaw, pitch, dist, fov| Camera { target, yaw, pitch, dist, fov };
        match p {
            Preset::Tactical => cam(c, 0.0, 0.75, r * 1.12, 0.72),
            Preset::Broadcast => cam(c, 0.0, 0.38, r * 0.92, 0.62),
            Preset::BehindLeft => cam(c + pt(-l * 0.1, 0.0), FRAC_PI_2, 0.4, r * 0.85, 0.72),
            Preset::BehindRight => cam(c + pt(l * 0.1, 0.0), -FRAC_PI_2, 0.4, r * 0.85, 0.72),
            Preset::Corner => cam(c, 0.75, 0.42, r * 1.0, 0.72),
            Preset::Top => cam(c, 0.0, 1.5, r * 1.25, 0.72),
        }
    }

    pub fn eye(&self) -> P3 {
        let (sp, cp) = self.pitch.sin_cos();
        // Yaw 0 looks from the near touchline (positive y) across the pitch.
        let back = pt(0.0, 1.0).rot(self.yaw) * (self.dist * cp);
        P3::on(self.target + back, self.dist * sp)
    }

    pub fn lerp(&self, o: &Camera, t: f32) -> Camera {
        use std::f32::consts::{PI, TAU};
        let m = |a: f32, b: f32| a + (b - a) * t;
        Camera {
            target: self.target.lerp(o.target, t),
            yaw: self.yaw + ((o.yaw - self.yaw + PI).rem_euclid(TAU) - PI) * t,
            pitch: m(self.pitch, o.pitch),
            dist: m(self.dist, o.dist),
            fov: m(self.fov, o.fov),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Flat { mid: Pt, scale: f32, portrait: bool },
    Cam { eye: P3, f: P3, r: P3, u: P3, focal: f32 },
}

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub w: f32,
    pub h: f32,
    kind: Kind,
}

/// A projected point: canvas position, distance from the viewer, and pixels per metre there.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub p: Pt,
    pub depth: f32,
    pub k: f32,
}

const NEAR: f32 = 0.25;

impl View {
    /// Plan view fitted to the canvas, then zoomed around the middle and moved by `pan` pixels.
    pub fn flat(b: &Board, w: f32, h: f32, zoom: f32, pan: Pt) -> View {
        let g = &b.ground;
        let (min, max) = visible(b);
        let size = max - min;
        let (sx, sy) = if g.portrait { (size.y, size.x) } else { (size.x, size.y) };
        let scale = (w / sx).min(h / sy) * zoom;
        let c = min.lerp(max, 0.5);
        let c = if g.portrait { pt(c.y, -c.x) } else { c };
        let mid = pt(w / 2.0, h / 2.0) + pan - c * scale;
        View { w, h, kind: Kind::Flat { mid, scale, portrait: g.portrait } }
    }

    pub fn camera(c: &Camera, w: f32, h: f32) -> View {
        View::look(c.eye(), P3::on(c.target, 0.0), c.fov, w, h)
    }

    /// See the board through a player's eyes.
    pub fn first_person(at: Pt, rot: f32, eye_height: f32, w: f32, h: f32) -> View {
        let to = at + pt(12.0, 0.0).rot(rot);
        View::look(P3::on(at, eye_height), P3::on(to, eye_height * 0.55), 1.15, w, h)
    }

    fn look(eye: P3, to: P3, fov: f32, w: f32, h: f32) -> View {
        let f = to.sub(eye).norm();
        // y points down the page, so the axes are left-handed: right = up × forward.
        let up = if f.z.abs() > 0.999 { p3(0.0, -1.0, 0.0) } else { p3(0.0, 0.0, 1.0) };
        let r = up.cross(f).norm();
        let u = f.cross(r);
        View { w, h, kind: Kind::Cam { eye, f, r, u, focal: h.min(w * 0.75) / 2.0 / (fov / 2.0).tan() } }
    }

    pub fn is_3d(&self) -> bool {
        matches!(self.kind, Kind::Cam { .. })
    }

    /// Is this ground point to the viewer's side of a player facing `rot`?
    pub fn sees_front(&self, at: Pt, rot: f32) -> bool {
        match self.kind {
            Kind::Flat { .. } => true,
            Kind::Cam { eye, .. } => {
                let d = eye.flat() - at;
                let f = pt(1.0, 0.0).rot(rot);
                d.x * f.x + d.y * f.y > 0.0
            }
        }
    }

    pub fn project(&self, p: P3) -> Option<Spot> {
        match self.kind {
            Kind::Flat { mid, scale, portrait } => {
                let q = if portrait { pt(p.y, -p.x) } else { p.flat() };
                Some(Spot { p: mid + q * scale, depth: 100.0 - p.z, k: scale })
            }
            Kind::Cam { eye, f, r, u, focal } => {
                let d = p.sub(eye);
                let z = d.dot(f);
                (z >= NEAR * 0.999).then(|| Spot {
                    p: pt(self.w / 2.0 + d.dot(r) / z * focal, self.h / 2.0 - d.dot(u) / z * focal),
                    depth: z,
                    k: focal / z,
                })
            }
        }
    }

    fn side(&self, p: P3) -> f32 {
        match self.kind {
            Kind::Flat { .. } => 1.0,
            Kind::Cam { eye, f, .. } => p.sub(eye).dot(f) - NEAR,
        }
    }

    /// Project a polygon, cutting away what lies behind the camera.
    pub fn polygon(&self, pts: &[P3]) -> Vec<Pt> {
        let mut out = vec![];
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            let (da, db) = (self.side(a), self.side(b));
            if da >= 0.0 {
                out.extend(self.project(a).map(|s| s.p));
            }
            if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
                out.extend(self.project(a.lerp(b, da / (da - db))).map(|s| s.p));
            }
        }
        out
    }

    pub fn segment(&self, mut a: P3, mut b: P3) -> Option<(Spot, Spot)> {
        let (da, db) = (self.side(a), self.side(b));
        if da < 0.0 && db < 0.0 {
            return None;
        }
        if da < 0.0 {
            a = a.lerp(b, da / (da - db));
        } else if db < 0.0 {
            b = b.lerp(a, db / (db - da));
        }
        Some((self.project(a)?, self.project(b)?))
    }

    /// The ground point under a canvas position. `None` above the horizon.
    pub fn ground(&self, p: Pt) -> Option<Pt> {
        match self.kind {
            Kind::Flat { mid, scale, portrait } => {
                let q = (p - mid) * (1.0 / scale);
                Some(if portrait { pt(-q.y, q.x) } else { q })
            }
            Kind::Cam { eye, f, r, u, focal } => {
                let (a, b) = ((p.x - self.w / 2.0) / focal, (self.h / 2.0 - p.y) / focal);
                let d = p3(
                    f.x + r.x * a + u.x * b,
                    f.y + r.y * a + u.y * b,
                    f.z + r.z * a + u.z * b,
                );
                (d.z < -1e-3).then(|| eye.flat() + d_flat(d) * (eye.z / -d.z))
            }
        }
    }
}

fn d_flat(d: P3) -> Pt {
    pt(d.x, d.y)
}

/// The rectangle of the pitch a board shows, run-off included.
pub fn visible(b: &Board) -> (Pt, Pt) {
    let g = &b.ground;
    if g.photo.is_some() {
        return (pt(-g.length / 2.0, -g.width / 2.0), pt(g.length / 2.0, g.width / 2.0));
    }
    let m = g.sport.pitch(g.length, g.width).margin;
    let (s0, s1) = g.area.span();
    let (x0, x1) = (s0 * g.length, s1 * g.length);
    let inner = if g.area == Area::Full { 0.0 } else { m * 0.35 };
    (
        pt(x0 - if s0 <= -0.5 { m } else { inner }, -g.width / 2.0 - m),
        pt(x1 + if s1 >= 0.5 { m } else { inner }, g.width / 2.0 + m),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sports::Sport;

    #[test]
    fn screen_to_ground_reverses_projection() {
        for portrait in [false, true] {
            let mut b = Board::new(1, "", Sport::Football, false);
            b.ground.portrait = portrait;
            let mut views = vec![View::flat(&b, 900., 600., 1.3, pt(20., -10.))];
            views.extend(Preset::ALL.map(|p| View::camera(&Camera::preset(p, &b), 900., 600.)));
            for v in views {
                for q in [pt(0., 0.), pt(30., -20.), pt(-40., 25.)] {
                    let s = v.project(P3::on(q, 0.0)).unwrap();
                    assert!(v.ground(s.p).unwrap().dist(q) < 0.05, "{q:?} {v:?}");
                }
            }
        }
    }

    #[test]
    fn three_d_is_not_mirrored() {
        let b = Board::new(1, "", Sport::Football, false);
        for p in [Preset::Tactical, Preset::Top] {
            let v = View::camera(&Camera::preset(p, &b), 900., 600.);
            let at = |x, y| v.project(p3(x, y, 0.0)).unwrap().p;
            assert!(at(20., 0.).x > at(-20., 0.).x, "right stays right");
            assert!(at(0., 20.).y > at(0., -20.).y, "near touchline at the bottom");
        }
        // From behind the left goal, the right goal is straight ahead (further away).
        let v = View::camera(&Camera::preset(Preset::BehindLeft, &b), 900., 600.);
        let d = |x| v.project(p3(x, 0.0, 0.0)).unwrap().depth;
        assert!(d(40.) > d(-20.));
    }

    #[test]
    fn whole_pitch_fits_the_canvas() {
        for s in Sport::ALL {
            let b = Board::new(1, "", s, false);
            let v = View::flat(&b, 800., 500., 1.0, pt(0., 0.));
            for q in [pt(-0.5, -0.5), pt(0.5, 0.5)] {
                let p = v.project(p3(q.x * b.ground.length, q.y * b.ground.width, 0.)).unwrap().p;
                assert!(p.x >= 0. && p.x <= 800. && p.y >= 0. && p.y <= 500.);
            }
        }
    }
}
