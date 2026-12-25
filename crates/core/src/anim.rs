//! Turns frames into motion: where every object is at time `t`.
use crate::geom::{Pt, along, length, pt, slice, smooth};
use crate::model::{Action, Board, Id, Kind, State};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Live {
    pub pos: Pt,
    pub rot: f32,
    /// Height above the ground, for the ball.
    pub z: f32,
    pub alpha: f32,
    pub action: Action,
    /// Progress of the action, 0 to 1.
    pub phase: f32,
    /// Metres travelled, drives the running cycle.
    pub gait: f32,
    /// Metres per second.
    pub speed: f32,
    pub trail: Vec<Pt>,
}

/// Start time of each frame's arrival, and the total length in seconds.
pub fn times(b: &Board) -> (Vec<f32>, f32) {
    let mut t = 0.0;
    let mut at = vec![];
    for (i, f) in b.frames.iter().enumerate() {
        if i > 0 {
            t += f.travel;
        }
        at.push(t);
        t += f.hold;
    }
    (at, t)
}

/// Where a ball sits when `owner` has it: just in front of the player's feet.
fn carried(b: &Board, owner: &State) -> Pt {
    owner.pos + pt(b.ground.sport.token() * 0.75, 0.0).rot(owner.rot)
}

fn resolve(b: &Board, frame: usize, s: &State) -> Pt {
    match s.owner {
        Some(o) if b.object(o).is_some() => carried(b, &b.state(frame, o)),
        _ => s.pos,
    }
}

/// The path an object takes into `frame`.
pub fn route(b: &Board, frame: usize, id: Id) -> Vec<Pt> {
    if frame == 0 {
        return vec![];
    }
    let (a, z) = (b.state(frame - 1, id), b.state(frame, id));
    let mut p = vec![resolve(b, frame - 1, &a)];
    p.extend(&z.via);
    p.push(resolve(b, frame, &z));
    smooth(&p)
}

fn turn(a: f32, b: f32, t: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    a + ((b - a + PI).rem_euclid(TAU) - PI) * t
}

/// A still picture of one frame, used while editing.
pub fn still(b: &Board, frame: usize) -> BTreeMap<Id, Live> {
    let frame = frame.min(b.frames.len() - 1);
    b.objects
        .iter()
        .map(|o| {
            let s = b.state(frame, o.id);
            let live = Live {
                pos: resolve(b, frame, &s),
                rot: s.rot,
                z: 0.0,
                alpha: if s.visible { 1.0 } else { 0.0 },
                action: s.action,
                phase: 0.6,
                gait: 0.0,
                speed: 0.0,
                trail: if o.trail { route(b, frame, o.id) } else { vec![] },
            };
            (o.id, live)
        })
        .collect()
}

/// Every object's position at time `t` seconds.
pub fn sample(b: &Board, t: f32) -> BTreeMap<Id, Live> {
    let (at, total) = times(b);
    let t = t.clamp(0.0, total);
    // `to` is the frame being entered; before the first arrival it is frame 0.
    let to = at.iter().position(|a| t < *a).unwrap_or(b.frames.len());
    if to == 0 || to == b.frames.len() || t <= at[to - 1] + b.frames[to - 1].hold {
        let cur = to.saturating_sub(1).min(b.frames.len() - 1);
        let mut m = still(b, cur);
        for (id, l) in &mut m {
            l.phase = 1.0;
            if l.action != Action::Auto {
                // Finish the action during the hold, then come back to rest.
                l.phase = (1.0 + (t - at[cur]) / 0.6).min(2.0) - 1.0;
                l.phase = 0.5 + l.phase * 0.5;
            }
            if !b.object(*id).is_some_and(|o| o.trail) {
                l.trail.clear();
            }
        }
        return m;
    }
    let from = to - 1;
    let span = b.frames[to].travel.max(0.01);
    let raw = ((t - (at[to] - span)) / span).clamp(0.0, 1.0);
    // Ease only where the move really starts or stops, so runs across frames stay fluent.
    let starts = from == 0 || b.frames[from].hold > 0.0;
    let stops = to + 1 == b.frames.len() || b.frames[to].hold > 0.0;
    let k = match (b.look.ease, starts, stops) {
        (true, true, true) => raw * raw * (3.0 - 2.0 * raw),
        (true, true, false) => raw * raw * (2.0 - raw),
        (true, false, true) => raw + raw * raw - raw.powi(3),
        _ => raw,
    };
    let mut out = BTreeMap::new();
    for o in &b.objects {
        let (s0, s1) = (b.state(from, o.id), b.state(to, o.id));
        let path = route(b, to, o.id);
        let total = length(&path);
        let (pos, heading) = if total > 0.01 {
            // Average the direction over a short stretch so hairpin turns look natural.
            let (d, w) = (total * k, b.ground.sport.token() * 1.5);
            let ahead = along(&path, d + w).0 - along(&path, d - w).0;
            (along(&path, d).0, if ahead.len() > 0.05 { ahead.angle() } else { along(&path, d).1 })
        } else {
            (path[0], s0.rot)
        };
        let moving = total > b.ground.sport.token() * 0.6;
        let is_player = matches!(o.kind, Kind::Player { .. });
        let rot = if is_player && moving {
            // Look where you run, but blend from and into the chosen body orientation.
            let into = turn(s0.rot, heading, (raw * 5.0).min(1.0));
            turn(into, s1.rot, ((raw - 0.8) * 5.0).clamp(0.0, 1.0))
        } else {
            turn(s0.rot, s1.rot, k)
        };
        let alpha = match (s0.visible, s1.visible) {
            (true, true) => 1.0,
            (false, false) => 0.0,
            (false, true) => raw,
            (true, false) => 1.0 - raw,
        };
        let acting = s1.action != Action::Auto && raw > 0.65;
        out.insert(
            o.id,
            Live {
                pos,
                rot,
                z: 4.0 * s1.loft * raw * (1.0 - raw),
                alpha,
                action: if acting { s1.action } else { Action::Auto },
                phase: if acting { (raw - 0.65) / 0.35 * 0.5 } else { 0.0 },
                gait: total * k,
                speed: total / span,
                trail: if o.trail { slice(&path, 0.0, total * k) } else { vec![] },
            },
        );
    }
    // A ball carried through the whole move follows the player's real, turning body.
    for o in &b.objects {
        let (a, z) = (b.state(from, o.id).owner, b.state(to, o.id).owner);
        if let (Some(a), Some(z)) = (a, z)
            && a == z
            && let Some(p) = out.get(&a).cloned()
            && let Some(l) = out.get_mut(&o.id)
        {
            let touch = 0.75 + 0.25 * (p.gait * 0.8).sin().abs();
            l.pos = p.pos + pt(b.ground.sport.token() * touch, 0.0).rot(p.rot);
            l.z = 0.0;
            if o.trail {
                l.trail = slice(&route(b, to, a), 0.0, p.gait);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sports::Sport;

    fn run() -> (Board, Id, Id) {
        let mut b = Board::new(1, "", Sport::Football, true);
        let player = Kind::Player {
            team: 0,
            number: 9,
            name: String::new(),
            keeper: false,
            bib: None,
            badges: vec![],
        };
        let p = b.add(player, pt(0., 0.), 0.0, 0);
        let ball = b.add(Kind::Ball, pt(0., 0.), 0.0, 0);
        b.add_frame(0);
        b.add_frame(1);
        b.frames[1].states.get_mut(&p).unwrap().pos = pt(20., 0.);
        b.frames[2].states.get_mut(&p).unwrap().pos = pt(20., 20.);
        b.frames[1].hold = 1.0;
        (b, p, ball)
    }

    #[test]
    fn frames_are_reached_on_time_and_held() {
        let (b, p, _) = run();
        assert_eq!(times(&b), (vec![0.0, 2.0, 5.0], 5.0));
        assert_eq!(sample(&b, 0.0)[&p].pos, pt(0., 0.));
        for t in [2.0, 2.5, 3.0] {
            assert!(sample(&b, t)[&p].pos.dist(pt(20., 0.)) < 1e-3, "t={t}");
        }
        assert!(sample(&b, 99.0)[&p].pos.dist(pt(20., 20.)) < 1e-3);
    }

    #[test]
    fn motion_never_jumps() {
        let (mut b, p, ball) = run();
        b.frames[2].states.get_mut(&p).unwrap().via = vec![pt(35., 5.), pt(10., 12.)];
        for f in &mut b.frames {
            f.states.get_mut(&ball).unwrap().owner = Some(p);
        }
        for id in [p, ball] {
            let mut last = sample(&b, 0.0)[&id].pos;
            for i in 1..=500 {
                let q = sample(&b, i as f32 * 0.01)[&id].pos;
                assert!(q.dist(last) < 0.9, "object {id} jumped {} at {i}", q.dist(last));
                last = q;
            }
        }
    }

    #[test]
    fn carried_ball_stays_with_the_player_and_a_pass_flies() {
        let (mut b, p, ball) = run();
        b.frames[0].states.get_mut(&ball).unwrap().owner = Some(p);
        b.frames[1].states.get_mut(&ball).unwrap().owner = Some(p);
        let s = b.frames[2].states.get_mut(&ball).unwrap();
        s.pos = pt(50., 0.);
        s.loft = 5.0;
        let m = sample(&b, 1.0);
        assert!(m[&p].pos.dist(m[&ball].pos) < 2.5);
        assert!((sample(&b, 4.0)[&ball].z - 5.0).abs() < 0.01);
        assert!(sample(&b, 5.0)[&ball].pos.dist(pt(50., 0.)) < 1e-3);
    }

    #[test]
    fn hidden_objects_fade_in() {
        let (mut b, _, _) = run();
        let id = b.add(Kind::Ball, pt(1., 1.), 0.0, 1);
        assert_eq!(sample(&b, 0.0)[&id].alpha, 0.0);
        assert!((sample(&b, 1.0)[&id].alpha - 0.5).abs() < 0.01);
        assert_eq!(sample(&b, 2.0)[&id].alpha, 1.0);
    }
}
