//! Original 3D figures built from tapered limbs, posed by simple forward kinematics.
use crate::model::{Action, Color, Hair, Kit, Pattern};
use crate::view::{P3, p3};
use std::f32::consts::PI;

/// A limb from `a` to `b` in body space: x forward, y to the figure's left, z up, metres.
#[derive(Clone, Copy, Debug)]
pub struct Limb {
    pub a: P3,
    pub ra: f32,
    pub b: P3,
    pub rb: f32,
    pub color: Color,
}

#[derive(Clone, Copy, Debug)]
pub struct Outfit {
    pub kit: Kit,
    pub skin: Color,
    pub hair: Hair,
    pub hair_color: Color,
    pub bib: Option<Color>,
    pub gloves: bool,
}

/// Joint angles in radians; index 0 is left, 1 is right.
#[derive(Clone, Copy, Debug, Default)]
struct Pose {
    hip: [f32; 2],
    spread: [f32; 2],
    knee: [f32; 2],
    arm: [f32; 2],
    out: [f32; 2],
    elbow: [f32; 2],
    lean: f32,
    roll: f32,
    lift: f32,
}

impl Pose {
    fn mix(self, o: Pose, t: f32) -> Pose {
        let m = |a: f32, b: f32| a + (b - a) * t;
        let v = |a: [f32; 2], b: [f32; 2]| [m(a[0], b[0]), m(a[1], b[1])];
        Pose {
            hip: v(self.hip, o.hip),
            spread: v(self.spread, o.spread),
            knee: v(self.knee, o.knee),
            arm: v(self.arm, o.arm),
            out: v(self.out, o.out),
            elbow: v(self.elbow, o.elbow),
            lean: m(self.lean, o.lean),
            roll: m(self.roll, o.roll),
            lift: m(self.lift, o.lift),
        }
    }
}

const READY: Pose = Pose {
    hip: [0.12, -0.05],
    spread: [0.09, 0.09],
    knee: [0.12, 0.1],
    arm: [0.1, 0.05],
    out: [0.2, 0.2],
    elbow: [0.45, 0.45],
    lean: 0.06,
    roll: 0.0,
    lift: 0.0,
};

fn run(gait: f32, effort: f32) -> Pose {
    let (s, c) = (gait * 2.1).sin_cos();
    let leg = |s: f32, c: f32| (0.85 * s * effort, (0.35 + 0.95 * c.max(0.0)) * effort);
    let (h0, k0) = leg(s, c);
    let (h1, k1) = leg(-s, -c);
    Pose {
        hip: [h0 + 0.1, h1 + 0.1],
        spread: [0.03, 0.03],
        knee: [k0, k1],
        arm: [-0.8 * s * effort, 0.8 * s * effort],
        out: [0.16, 0.16],
        elbow: [1.4 * effort, 1.4 * effort],
        lean: 0.2 * effort,
        roll: 0.0,
        lift: 0.05 * (gait * 4.2).cos().abs() * effort,
    }
}

/// `phase` 0..1; the decisive moment (contact, release, full stretch) is at 0.5.
fn act(action: Action, phase: f32) -> Pose {
    let peak = (phase.clamp(0.0, 1.0) * PI).sin();
    let wind = |from: Pose, to: Pose| {
        if phase < 0.3 {
            READY.mix(from, phase / 0.3)
        } else if phase < 0.6 {
            from.mix(to, (phase - 0.3) / 0.3)
        } else {
            to.mix(READY, (phase - 0.6) / 0.4)
        }
    };
    match action {
        Action::Auto => READY,
        Action::Kick => wind(
            Pose { hip: [0.15, -0.9], knee: [0.2, 1.3], arm: [0.7, -0.6], out: [0.7, 0.4], lean: 0.1, ..READY },
            Pose { hip: [-0.1, 1.15], knee: [0.15, 0.1], arm: [-0.6, 0.6], out: [0.8, 0.5], lean: -0.15, ..READY },
        ),
        Action::Header => READY.mix(
            Pose { hip: [-0.3, -0.5], knee: [0.7, 0.9], arm: [0.5, 0.5], out: [0.9, 0.9], lean: 0.25, lift: 0.55, ..READY },
            peak,
        ),
        Action::Throw => wind(
            Pose { hip: [0.5, -0.4], arm: [2.0, -2.6], out: [0.3, 0.6], elbow: [0.4, 1.5], lean: -0.2, ..READY },
            Pose { hip: [0.6, -0.5], arm: [-0.3, 1.5], out: [0.3, 0.1], elbow: [0.6, 0.1], lean: 0.35, ..READY },
        ),
        Action::Shoot => READY.mix(
            Pose { knee: [0.25, 0.25], arm: [2.5, 2.75], out: [0.12, 0.08], elbow: [0.7, 0.35], lean: -0.03, lift: 0.4, ..READY },
            peak,
        ),
        Action::Jump => READY.mix(
            Pose { hip: [-0.1, 0.05], knee: [0.35, 0.3], arm: [2.9, 2.9], out: [0.15, 0.15], elbow: [0.1, 0.1], lift: 0.6, ..READY },
            peak,
        ),
        Action::DiveLeft | Action::DiveRight => {
            let s = if action == Action::DiveLeft { 1.0 } else { -1.0 };
            let p = Pose {
                hip: [0.25, -0.1],
                knee: [0.5, 0.35],
                arm: [2.8, 2.8],
                out: [0.2, 0.2],
                elbow: [0.1, 0.1],
                roll: 1.25 * s,
                lift: 0.35,
                ..READY
            };
            READY.mix(p, peak)
        }
        Action::Block => READY.mix(
            Pose { spread: [0.5, 0.5], knee: [0.35, 0.35], hip: [0.25, 0.25], arm: [0.7, 0.7], out: [1.25, 1.25], elbow: [0.2, 0.2], lean: 0.15, ..READY },
            peak,
        ),
        Action::Slide => READY.mix(
            Pose { hip: [1.55, 1.1], knee: [0.1, 1.3], arm: [-0.9, 0.4], out: [0.6, 0.6], lean: -0.75, lift: -0.72, ..READY },
            peak,
        ),
        // Sitting is a state, not a movement, so it does not come back up.
        Action::Sit => Pose { hip: [1.5, 1.5], knee: [0.35, 0.35], arm: [-0.4, -0.4], out: [0.3, 0.3], elbow: [0.1, 0.1], lean: -0.15, lift: -0.78, ..READY },
        Action::Celebrate => READY.mix(
            Pose { arm: [2.7, 2.7], out: [0.55, 0.55], elbow: [0.2, 0.2], knee: [0.2, 0.2], lean: -0.1, lift: 0.18, ..READY },
            peak.max(0.5),
        ),
    }
}

pub struct Motion {
    pub action: Action,
    pub phase: f32,
    pub gait: f32,
    pub speed: f32,
}

/// Limbs of a 1.8 m figure standing at the origin.
pub fn figure(m: &Motion, o: &Outfit) -> Vec<Limb> {
    let running = (m.speed / 3.0).clamp(0.0, 1.0);
    let pose = if m.action == Action::Auto {
        READY.mix(run(m.gait, 0.55 + 0.45 * running), if m.speed > 0.2 { 1.0 } else { 0.0 })
    } else {
        act(m.action, m.phase)
    };
    let pelvis = 0.93;
    // Upper body leans around the pelvis; the whole figure rolls and lifts.
    let place = |p: P3, upper: bool| {
        let mut q = p;
        if upper {
            let (s, c) = pose.lean.sin_cos();
            let (x, z) = (q.x, q.z - pelvis);
            q = p3(x * c + z * s, q.y, pelvis - x * s + z * c);
        }
        let (s, c) = pose.roll.sin_cos();
        let (y, z) = (q.y, q.z - 0.5);
        p3(q.x, y * c + z * s, (0.5 - y * s + z * c + pose.lift).max(0.05))
    };
    let mut out = vec![];
    let mut limb = |a: P3, ra: f32, b: P3, rb: f32, color: Color, upper: bool| {
        out.push(Limb { a: place(a, upper), ra, b: place(b, upper), rb, color });
    };
    let k = &o.kit;
    let boots = Color::rgb(34, 36, 40);
    for (i, side) in [1.0f32, -1.0].into_iter().enumerate() {
        let dir = |ang: f32, spread: f32, len: f32| {
            let (s, c) = ang.sin_cos();
            p3(s * len, side * spread.sin() * len, -c * spread.cos() * len)
        };
        let add = |a: P3, b: P3| p3(a.x + b.x, a.y + b.y, a.z + b.z);
        let hip = p3(0.0, side * 0.1, pelvis);
        let knee = add(hip, dir(pose.hip[i], pose.spread[i], 0.44));
        let shin = pose.hip[i] - pose.knee[i];
        let ankle = add(knee, dir(shin, pose.spread[i], 0.43));
        let mid = hip.lerp(knee, 0.62);
        limb(mid, 0.075, knee, 0.058, o.skin, false);
        limb(hip, 0.105, mid, 0.098, k.shorts, false);
        limb(knee.lerp(ankle, 0.12), 0.06, ankle, 0.045, k.socks, false);
        let toe = add(ankle, p3(0.17 * shin.cos(), 0.0, 0.17 * shin.sin() - 0.03));
        limb(ankle, 0.05, toe, 0.042, boots, false);

        let sh = p3(0.0, side * 0.2, 1.42);
        let elbow = add(sh, dir(pose.arm[i], pose.out[i], 0.28));
        let hand = add(elbow, dir(pose.arm[i] + pose.elbow[i], pose.out[i] * 0.6, 0.26));
        limb(elbow, 0.042, hand, 0.036, o.skin, true);
        let sleeve = if k.pattern == Pattern::Plain { k.shirt } else { k.trim };
        limb(sh, 0.07, sh.lerp(elbow, 0.8), 0.06, sleeve, true);
        let (r, c) = if o.gloves { (0.068, Color::rgb(235, 238, 240)) } else { (0.045, o.skin) };
        limb(hand, r, hand, r, c, true);
    }
    limb(p3(0.0, 0.0, 0.95), 0.135, p3(0.0, 0.0, 1.0), 0.14, k.shorts, false);
    limb(p3(0.0, 0.0, 1.05), 0.14, p3(0.0, 0.0, 1.36), 0.185, k.shirt, true);
    let deco = |c: Color| c;
    if o.bib.is_none() {
        for f in [1.0f32, -1.0] {
            let x = f * 0.125;
            match k.pattern {
                Pattern::Plain => {}
                Pattern::Stripes => {
                    for y in [-0.09, 0.0, 0.09] {
                        limb(p3(x, y, 1.05), 0.022, p3(x * 1.2, y * 1.2, 1.42), 0.024, deco(k.trim), true);
                    }
                }
                Pattern::Hoops => {
                    for z in [1.08, 1.21, 1.34] {
                        limb(p3(x * 1.05, -0.09, z), 0.03, p3(x * 1.05, 0.09, z), 0.03, deco(k.trim), true);
                    }
                }
                Pattern::Halves => {
                    limb(p3(x * 0.6, 0.075, 1.06), 0.075, p3(x * 0.7, 0.09, 1.38), 0.09, deco(k.trim), true)
                }
                Pattern::Sash => {
                    limb(p3(x, 0.09, 1.06), 0.03, p3(x * 1.2, -0.11, 1.4), 0.03, deco(k.trim), true)
                }
            }
        }
    } else if let Some(b) = o.bib {
        limb(p3(0.0, 0.0, 1.07), 0.155, p3(0.0, 0.0, 1.36), 0.2, b, true);
    }
    limb(p3(0.0, 0.0, 1.46), 0.055, p3(0.01, 0.0, 1.56), 0.052, o.skin, true);
    limb(p3(0.02, 0.0, 1.62), 0.088, p3(0.015, 0.0, 1.69), 0.1, o.skin, true);
    let h = o.hair_color;
    match o.hair {
        Hair::Bald => {}
        Hair::Short => limb(p3(-0.035, 0.0, 1.69), 0.095, p3(-0.005, 0.0, 1.735), 0.096, h, true),
        Hair::Long => {
            limb(p3(-0.03, 0.0, 1.69), 0.1, p3(-0.005, 0.0, 1.735), 0.1, h, true);
            limb(p3(-0.07, 0.0, 1.68), 0.09, p3(-0.1, 0.0, 1.44), 0.055, h, true);
        }
        Hair::Tied => {
            limb(p3(-0.035, 0.0, 1.69), 0.096, p3(-0.005, 0.0, 1.735), 0.097, h, true);
            limb(p3(-0.13, 0.0, 1.73), 0.045, p3(-0.18, 0.0, 1.58), 0.025, h, true);
        }
        Hair::Hijab => {
            limb(p3(-0.03, 0.0, 1.67), 0.112, p3(-0.012, 0.0, 1.73), 0.108, h, true);
            limb(p3(-0.02, 0.0, 1.5), 0.1, p3(-0.03, 0.0, 1.64), 0.1, h, true);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outfit() -> Outfit {
        Outfit {
            kit: Kit::default(),
            skin: Color::WHITE,
            hair: Hair::Short,
            hair_color: Color::BLACK,
            bib: None,
            gloves: false,
        }
    }

    #[test]
    fn every_pose_is_human_sized_and_above_ground() {
        for action in Action::ALL {
            for i in 0..=20 {
                let m = Motion { action, phase: i as f32 / 20.0, gait: i as f32, speed: i as f32 * 0.4 };
                for l in figure(&m, &outfit()) {
                    for p in [l.a, l.b] {
                        assert!(p.z >= 0.0 && p.z < 3.2, "{action:?} {p:?}");
                        assert!(p.x.abs() < 1.6 && p.y.abs() < 1.6, "{action:?} {p:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn dives_go_to_the_named_side() {
        let head = |a| {
            let m = Motion { action: a, phase: 0.5, gait: 0.0, speed: 0.0 };
            figure(&m, &outfit()).last().unwrap().a
        };
        assert!(head(Action::DiveLeft).y > 0.5 && head(Action::DiveRight).y < -0.5);
    }
}
