//! Starter projects, so nobody begins with an empty screen. `t` translates keys.
use crate::geom::{Pt, pt};
use crate::model::*;
use crate::sports::Sport;

/// A project with a lineup, an animated move, a drill and a training session.
pub fn demo(sport: Sport, t: impl Fn(&str) -> String) -> Project {
    let mut p = Project::new(&t("sample.name"), sport, [&t("team.home"), &t("team.away")]);
    let (l, w) = sport.default_size();
    let forms = sport.formations();

    let mut line = Board::new(1, &t("sample.lineup"), sport, false);
    // Two different line-ups, except in singles sports, which start with doubles on both sides.
    let singles = forms[0].rows == [1] && !forms[0].keeper;
    p.apply_formation(&mut line, 0, 0, singles as usize);
    p.apply_formation(&mut line, 0, 1, 1.min(forms.len() - 1));
    line.add(Kind::Ball, pt(0.0, 0.0), 0.0, 0);
    p.boards.push(line);

    let net = sport.pitch(l, w).net.is_some();
    p.boards.push(if net { rally(&p, sport, &t) } else { attack(&p, sport, &t) });

    let mut drill = Board::new(3, &t("sample.drill"), sport, false);
    drill.ground.area = Area::RightHalf;
    let u = sport.token();
    let at = |x: f32, y: f32| pt(l * x, w * y);
    let orange = Color::rgb(240, 110, 36);
    for (x, y) in [(0.12, -0.3), (0.12, 0.3), (0.36, -0.3), (0.36, 0.3)] {
        drill.add(Kind::Item { item: Item::Cone, color: orange }, at(x, y), 0.0, 0);
    }
    for i in 0..5 {
        let q = at(0.17 + 0.035 * i as f32, -0.18);
        drill.add(Kind::Item { item: Item::Marker, color: Color::rgb(250, 214, 60) }, q, 0.0, 0);
    }
    let zone = vec![at(0.12, -0.3), at(0.36, 0.3)];
    let area = Stroke {
        color: Color::rgb(250, 214, 60),
        width: 0.7,
        dash: Dash::Dashed,
        end: Tip::None,
        fill: Some(Color([250, 214, 60, 40])),
        ..Default::default()
    };
    drill.add(Kind::Draw { shape: Shape::Rect, points: zone, stroke: area }, pt(0.0, 0.0), 0.0, 0);
    let mut man = |team: usize, n: u16, q: Pt, rot: f32| {
        drill.add(
            Kind::Player { team, number: n, name: String::new(), keeper: false, bib: None, badges: vec![] },
            q, rot, 0,
        )
    };
    let a = man(0, 7, at(0.13, -0.18), 0.0);
    let b = man(0, 10, at(0.2, 0.2), 0.0);
    man(0, 9, at(0.33, 0.08), 3.0);
    man(1, 4, at(0.28, 0.0), 3.1);
    let ball = drill.add(Kind::Ball, at(0.13, -0.18), 0.0, 0);
    drill.frames[0].states.get_mut(&ball).unwrap().owner = Some(a);
    let mut arrow = |pts: Vec<Pt>, dash: Dash, color: Color| {
        let stroke = Stroke { color, dash, width: 1.1, ..Default::default() };
        drill.add(Kind::Draw { shape: Shape::Curve, points: pts, stroke }, pt(0.0, 0.0), 0.0, 0);
    };
    arrow(vec![at(0.15, -0.18), at(0.32, -0.18)], Dash::Wavy, Color::WHITE);
    arrow(vec![at(0.32, -0.16), at(0.27, 0.1), at(0.22, 0.18)], Dash::Solid, Color::WHITE);
    arrow(vec![at(0.23, 0.2), at(0.3, 0.26), at(0.38, 0.12)], Dash::Dashed, Color::rgb(250, 214, 60));
    drill.object_mut(b).unwrap().highlight = Some(Color::rgb(250, 214, 60));
    let text = Kind::Text { text: t("sample.zone"), color: Color::WHITE, back: Some(Color([14, 20, 26, 190])) };
    let id = drill.add(text, at(0.24, -0.36), 0.0, 0);
    drill.object_mut(id).unwrap().scale = 0.8 * (1.0 + u * 0.0);
    drill.notes = t("sample.drill.notes");
    p.boards.push(drill);

    let block = |title: &str, board: Option<Id>, minutes: u32, text: &str, points: &str| Block {
        title: t(title),
        board,
        minutes,
        description: t(text),
        points: t(points),
        equipment: t("sample.equip"),
    };
    p.sessions.push(Session {
        title: t("sample.session"),
        time: "18:00".into(),
        players: 16,
        objective: t("sample.objective"),
        blocks: vec![
            block("sample.b1", None, 15, "sample.b1.text", "sample.b1.points"),
            block("sample.b2", Some(3), 25, "sample.drill.notes", "sample.b2.points"),
            block("sample.b3", Some(2), 30, "sample.b3.text", "sample.b3.points"),
        ],
        ..Default::default()
    });
    p
}

/// Three-man move ending in a shot, scaled to any pitch.
fn attack(p: &Project, sport: Sport, t: &impl Fn(&str) -> String) -> Board {
    let (l, w) = sport.default_size();
    let at = |x: f32, y: f32| pt(l * x, w * y);
    let goal = sport.pitch(l, w).goals.last().map_or(l * 0.5, |g| g.at.x);
    let mut b = Board::new(2, &t("sample.move"), sport, true);
    b.look.facing = true;
    let hall = matches!(sport, Sport::Futsal | Sport::Handball | Sport::Basketball | Sport::Volleyball | Sport::Floorball);
    b.look.venue = if hall { Venue::Hall } else { Venue::Stadium };
    let mut man = |team: usize, i: usize, keeper: bool, q: Pt| {
        let m = &p.teams[team].squad[i];
        b.add(
            Kind::Player { team, number: m.number, name: String::new(), keeper, bib: None, badges: vec![] },
            q,
            if team == 0 { 0.0 } else { std::f32::consts::PI },
            0,
        )
    };
    let passer = man(0, 5, false, at(-0.05, 0.05));
    let wing = man(0, 6, false, at(0.05, -0.32));
    let nine = man(0, 8, false, at(0.16, 0.12));
    let d1 = man(1, 3, false, at(0.2, -0.18));
    let d2 = man(1, 4, false, at(0.24, 0.1));
    let gk = man(1, 0, sport.formations()[0].keeper, pt(goal - l * 0.03, 0.0));
    let ball = b.add(Kind::Ball, at(-0.05, 0.05), 0.0, 0);
    b.object_mut(ball).unwrap().trail = true;
    b.object_mut(nine).unwrap().highlight = Some(Color::rgb(250, 214, 60));
    let set = |b: &mut Board, f: usize, id: Id, q: Pt| b.frames[f].states.get_mut(&id).unwrap().pos = q;
    b.frames[0].states.get_mut(&ball).unwrap().owner = Some(passer);
    b.frames[0].hold = 0.6;
    b.frames[0].caption = t("sample.c0");

    b.add_frame(0);
    set(&mut b, 1, wing, at(0.2, -0.36));
    set(&mut b, 1, passer, at(0.02, 0.04));
    set(&mut b, 1, d1, at(0.24, -0.26));
    b.frames[1].states.get_mut(&ball).unwrap().owner = Some(wing);
    b.frames[1].states.get_mut(&passer).unwrap().action = Action::Kick;
    b.frames[1].caption = t("sample.c1");

    b.add_frame(1);
    set(&mut b, 2, wing, at(0.36, -0.3));
    b.frames[2].states.get_mut(&wing).unwrap().via = vec![at(0.28, -0.42)];
    set(&mut b, 2, nine, at(0.34, 0.1));
    b.frames[2].states.get_mut(&nine).unwrap().via = vec![at(0.22, 0.24)];
    set(&mut b, 2, d1, at(0.33, -0.22));
    set(&mut b, 2, d2, at(0.32, -0.02));
    b.frames[2].caption = t("sample.c2");

    b.add_frame(2);
    set(&mut b, 3, nine, at(0.41, 0.02));
    set(&mut b, 3, d2, at(0.39, 0.06));
    set(&mut b, 3, gk, pt(goal - l * 0.025, w * -0.02));
    let s = b.frames[3].states.get_mut(&ball).unwrap();
    s.owner = Some(nine);
    s.loft = w * 0.05;
    b.frames[3].travel = 1.4;
    b.frames[3].states.get_mut(&nine).unwrap().action = Action::Shoot;
    if matches!(sport, Sport::Football | Sport::Futsal | Sport::FieldHockey | Sport::Floorball | Sport::IceHockey | Sport::Gaelic | Sport::Custom) {
        b.frames[3].states.get_mut(&nine).unwrap().action = Action::Kick;
    }
    b.frames[3].caption = t("sample.c3");

    b.add_frame(3);
    let s = b.frames[4].states.get_mut(&ball).unwrap();
    s.owner = None;
    s.pos = pt(goal, w * 0.02);
    b.frames[4].travel = 0.6;
    b.frames[4].hold = 1.0;
    let k = b.frames[4].states.get_mut(&gk).unwrap();
    k.pos = pt(goal - l * 0.02, w * 0.02);
    k.action = Action::DiveLeft;
    b.frames[4].caption = t("sample.c3");
    b
}

/// Serve, set and attack over the net.
fn rally(p: &Project, sport: Sport, t: &impl Fn(&str) -> String) -> Board {
    let (l, w) = sport.default_size();
    let at = |x: f32, y: f32| pt(l * x, w * y);
    let mut b = Board::new(2, &t("sample.rally"), sport, true);
    b.look.facing = true;
    let mut ids = [[0; 2]; 2];
    for (team, side) in [(0usize, -1.0f32), (1, 1.0)] {
        for (i, y) in [-0.22f32, 0.22].into_iter().enumerate() {
            let number = p.teams[team].squad[i].number;
            let kind = Kind::Player { team, number, name: String::new(), keeper: false, bib: None, badges: vec![] };
            let rot = if team == 0 { 0.0 } else { std::f32::consts::PI };
            ids[team][i] = b.add(kind, at(side * if i == 0 { 0.46 } else { 0.2 }, y), rot, 0);
        }
    }
    let ball = b.add(Kind::Ball, at(-0.44, -0.2), 0.0, 0);
    b.object_mut(ball).unwrap().trail = true;
    let height = if sport.pitch(l, w).net.unwrap_or(1.0) > 1.5 { 4.0 } else { 1.8 };
    // Each touch: player who reaches the ball, where, what they do, flight height, seconds.
    let touches = [
        (1, 0, at(0.34, 0.2), Action::Block, height, 1.3, "sample.r1"),
        (1, 1, at(0.12, -0.05), Action::Header, height * 0.8, 1.0, "sample.r2"),
        (0, 1, at(-0.12, 0.25), Action::Throw, height * 0.6, 0.8, "sample.r3"),
        (0, 0, at(-0.3, -0.25), Action::Jump, height * 0.5, 0.9, "sample.r3"),
    ];
    b.frames[0].caption = t("sample.r0");
    b.frames[0].hold = 0.5;
    b.frames[0].states.get_mut(&ids[0][0]).unwrap().action = Action::Throw;
    for (i, (team, who, spot, action, loft, travel, cap)) in touches.into_iter().enumerate() {
        let f = b.add_frame(i);
        b.frames[f].travel = travel;
        b.frames[f].caption = t(cap);
        let id = ids[team][who];
        let back = if team == 0 { -0.03 } else { 0.03 };
        let s = b.frames[f].states.get_mut(&id).unwrap();
        s.pos = spot + pt(l * back, 0.0);
        s.action = action;
        let s = b.frames[f].states.get_mut(&ball).unwrap();
        s.pos = spot;
        s.loft = loft;
    }
    b.frames[4].hold = 0.8;
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sport_has_a_working_sample() {
        for s in Sport::ALL {
            let p = demo(s, |k| k.to_string());
            assert_eq!(p.boards.len(), 3);
            assert!(p.boards[1].frames.len() > 3 && crate::anim::times(&p.boards[1]).1 > 3.0);
            let q = Project::from_json(&p.to_json()).unwrap();
            assert_eq!(p, q, "{s:?}");
        }
    }
}
