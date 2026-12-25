//! Playing areas, markings and formations. Dimensions are metres, from each sport's rules of play.
use crate::geom::{Pt, arc, circle, pt};
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, PI};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sport {
    #[default]
    Football,
    Futsal,
    Handball,
    Basketball,
    Volleyball,
    BeachVolleyball,
    IceHockey,
    FieldHockey,
    Floorball,
    Rugby,
    AmericanFootball,
    Gaelic,
    Lacrosse,
    Tennis,
    Padel,
    Badminton,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BallKind {
    Football,
    Orange,
    Volley,
    Puck,
    Small,
    Oval,
    Shuttle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GoalKind {
    Net,
    Hoop,
    Uprights,
    GaaPosts,
}

#[derive(Clone, Copy, Debug)]
pub struct Goal {
    /// Middle of the goal mouth. Positive x goals face the other way.
    pub at: Pt,
    pub width: f32,
    pub height: f32,
    pub depth: f32,
    pub kind: GoalKind,
}

#[derive(Clone, Debug)]
pub enum Mark {
    Path(Vec<Pt>, bool),
    Dot(Pt, f32),
    Fill(Vec<Pt>, [u8; 4]),
}

#[derive(Clone, Debug)]
pub struct Pitch {
    pub length: f32,
    pub width: f32,
    pub margin: f32,
    pub line: f32,
    pub marks: Vec<Mark>,
    pub goals: Vec<Goal>,
    /// Height of a centre net, if the sport has one.
    pub net: Option<f32>,
    /// Outline of surfaces that are not rectangular, such as an ice rink.
    pub edge: Option<Vec<Pt>>,
}

fn rounded(l: f32, w: f32, r: f32) -> Vec<Pt> {
    let mut p = arc(pt(l - r, w - r), r, 0.0, FRAC_PI_2);
    p.extend(arc(pt(-l + r, w - r), r, FRAC_PI_2, PI));
    p.extend(arc(pt(-l + r, -w + r), r, PI, PI + FRAC_PI_2));
    p.extend(arc(pt(l - r, -w + r), r, PI + FRAC_PI_2, PI * 2.0));
    p
}

/// `rows` are lines of players from the back to the front.
#[derive(Clone, Copy, Debug)]
pub struct Formation {
    pub name: &'static str,
    pub keeper: bool,
    pub rows: &'static [u8],
}

const fn f(name: &'static str, keeper: bool, rows: &'static [u8]) -> Formation {
    Formation { name, keeper, rows }
}

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<Pt> {
    vec![pt(x0, y0), pt(x1, y0), pt(x1, y1), pt(x0, y1)]
}

struct M(Vec<Mark>);
impl M {
    fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.0.push(Mark::Path(vec![pt(x0, y0), pt(x1, y1)], false));
    }
    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.0.push(Mark::Path(rect(x0, y0, x1, y1), true));
    }
    fn circle(&mut self, x: f32, y: f32, r: f32) {
        self.0.push(Mark::Path(circle(pt(x, y), r, 72), true));
    }
    fn dot(&mut self, x: f32, y: f32, r: f32) {
        self.0.push(Mark::Dot(pt(x, y), r));
    }
    fn open(&mut self, p: Vec<Pt>) {
        self.0.push(Mark::Path(p, false));
    }
    /// Mirror an open path to both ends.
    fn both(&mut self, p: Vec<Pt>) {
        self.0.push(Mark::Path(p.iter().map(|q| pt(-q.x, q.y)).collect(), false));
        self.open(p);
    }
    fn dash_x(&mut self, x: f32, y0: f32, y1: f32, on: f32, off: f32) {
        let mut y = y0;
        while y < y1 {
            self.line(x, y, x, (y + on).min(y1));
            y += on + off;
        }
    }
}

/// The D-shaped area used by handball, futsal and field hockey, on the right-hand end.
fn d_area(x: f32, half_post: f32, r: f32) -> Vec<Pt> {
    let mut p = arc(pt(x, half_post), r, FRAC_PI_2, PI);
    p.extend(arc(pt(x, -half_post), r, PI, PI + FRAC_PI_2));
    p
}

impl Sport {
    pub const ALL: [Sport; 17] = [
        Sport::Football,
        Sport::Futsal,
        Sport::Handball,
        Sport::Basketball,
        Sport::Volleyball,
        Sport::BeachVolleyball,
        Sport::IceHockey,
        Sport::FieldHockey,
        Sport::Floorball,
        Sport::Rugby,
        Sport::AmericanFootball,
        Sport::Gaelic,
        Sport::Lacrosse,
        Sport::Tennis,
        Sport::Padel,
        Sport::Badminton,
        Sport::Custom,
    ];

    /// Translation key.
    pub fn key(self) -> &'static str {
        match self {
            Sport::Football => "sport.football",
            Sport::Futsal => "sport.futsal",
            Sport::Handball => "sport.handball",
            Sport::Basketball => "sport.basketball",
            Sport::Volleyball => "sport.volleyball",
            Sport::BeachVolleyball => "sport.beach",
            Sport::IceHockey => "sport.icehockey",
            Sport::FieldHockey => "sport.fieldhockey",
            Sport::Floorball => "sport.floorball",
            Sport::Rugby => "sport.rugby",
            Sport::AmericanFootball => "sport.american",
            Sport::Gaelic => "sport.gaelic",
            Sport::Lacrosse => "sport.lacrosse",
            Sport::Tennis => "sport.tennis",
            Sport::Padel => "sport.padel",
            Sport::Badminton => "sport.badminton",
            Sport::Custom => "sport.custom",
        }
    }

    pub fn ball(self) -> BallKind {
        match self {
            Sport::Basketball => BallKind::Orange,
            Sport::Volleyball | Sport::BeachVolleyball | Sport::Handball | Sport::Gaelic => BallKind::Volley,
            Sport::IceHockey => BallKind::Puck,
            Sport::FieldHockey | Sport::Floorball | Sport::Lacrosse | Sport::Tennis | Sport::Padel => {
                BallKind::Small
            }
            Sport::Rugby | Sport::AmericanFootball => BallKind::Oval,
            Sport::Badminton => BallKind::Shuttle,
            _ => BallKind::Football,
        }
    }

    /// Default surface: main colour, alternate stripe colour, run-off colour.
    pub fn surface(self) -> [[u8; 3]; 3] {
        match self {
            Sport::Futsal => [[43, 108, 164], [43, 108, 164], [31, 79, 122]],
            Sport::Handball => [[58, 126, 178], [58, 126, 178], [201, 122, 62]],
            Sport::Basketball => [[205, 150, 95], [205, 150, 95], [126, 58, 44]],
            Sport::Volleyball => [[214, 122, 66], [214, 122, 66], [50, 112, 128]],
            Sport::BeachVolleyball => [[226, 200, 148], [226, 200, 148], [214, 186, 132]],
            Sport::IceHockey => [[236, 243, 247], [236, 243, 247], [196, 208, 216]],
            Sport::FieldHockey => [[38, 104, 158], [38, 104, 158], [44, 124, 88]],
            Sport::Floorball => [[70, 132, 140], [70, 132, 140], [52, 100, 108]],
            Sport::Tennis => [[52, 104, 160], [52, 104, 160], [58, 122, 88]],
            Sport::Padel => [[40, 98, 168], [40, 98, 168], [58, 66, 78]],
            Sport::Badminton => [[44, 122, 92], [44, 122, 92], [36, 96, 74]],
            _ => [[62, 134, 78], [55, 123, 71], [48, 110, 64]],
        }
    }

    pub fn default_size(self) -> (f32, f32) {
        match self {
            Sport::Football => (105.0, 68.0),
            Sport::Futsal | Sport::Handball | Sport::Floorball => (40.0, 20.0),
            Sport::Basketball => (28.0, 15.0),
            Sport::Volleyball => (18.0, 9.0),
            Sport::BeachVolleyball => (16.0, 8.0),
            Sport::IceHockey => (60.0, 30.0),
            Sport::FieldHockey => (91.4, 55.0),
            Sport::Rugby => (100.0, 70.0),
            Sport::AmericanFootball => (109.7, 48.8),
            Sport::Gaelic => (140.0, 85.0),
            Sport::Lacrosse => (100.6, 54.9),
            Sport::Tennis => (23.77, 10.97),
            Sport::Padel => (20.0, 10.0),
            Sport::Badminton => (13.4, 6.1),
            Sport::Custom => (40.0, 30.0),
        }
    }

    /// Player token radius in metres that stays readable on this pitch.
    pub fn token(self) -> f32 {
        let (l, w) = self.default_size();
        (l.max(w * 1.5) * 0.0165).clamp(0.24, 2.0)
    }

    pub fn formations(self) -> &'static [Formation] {
        match self {
            Sport::Football => {
                const F: &[Formation] = &[
                    f("4-3-3", true, &[4, 3, 3]),
                    f("4-4-2", true, &[4, 4, 2]),
                    f("4-2-3-1", true, &[4, 2, 3, 1]),
                    f("4-1-4-1", true, &[4, 1, 4, 1]),
                    f("4-3-1-2", true, &[4, 3, 1, 2]),
                    f("4-5-1", true, &[4, 5, 1]),
                    f("3-5-2", true, &[3, 5, 2]),
                    f("3-4-3", true, &[3, 4, 3]),
                    f("3-4-2-1", true, &[3, 4, 2, 1]),
                    f("5-3-2", true, &[5, 3, 2]),
                    f("5-4-1", true, &[5, 4, 1]),
                    f("9v9 3-2-3", true, &[3, 2, 3]),
                    f("8v8 3-3-1", true, &[3, 3, 1]),
                    f("7v7 2-3-1", true, &[2, 3, 1]),
                    f("5v5 2-2", true, &[2, 2]),
                ];
                F
            }
            Sport::Futsal => {
                const F: &[Formation] = &[
                    f("1-2-1", true, &[1, 2, 1]),
                    f("2-2", true, &[2, 2]),
                    f("3-1", true, &[3, 1]),
                    f("4-0", true, &[4]),
                    f("1-1-2", true, &[1, 1, 2]),
                ];
                F
            }
            Sport::Handball => {
                const F: &[Formation] = &[
                    f("6-0", true, &[6]),
                    f("5-1", true, &[5, 1]),
                    f("4-2", true, &[4, 2]),
                    f("3-2-1", true, &[3, 2, 1]),
                    f("3-3", true, &[3, 3]),
                ];
                F
            }
            Sport::Basketball => {
                const F: &[Formation] = &[
                    f("2-3", false, &[3, 2]),
                    f("3-2", false, &[2, 3]),
                    f("1-3-1", false, &[1, 3, 1]),
                    f("2-1-2", false, &[2, 1, 2]),
                    f("1-2-2", false, &[2, 2, 1]),
                    f("3x3", false, &[1, 2]),
                ];
                F
            }
            Sport::Volleyball => {
                const F: &[Formation] = &[
                    f("6-6", false, &[3, 3]),
                    f("5-1", false, &[2, 1, 3]),
                    f("4-2", false, &[1, 2, 3]),
                    f("W", false, &[2, 3, 1]),
                ];
                F
            }
            Sport::BeachVolleyball | Sport::Padel | Sport::Tennis | Sport::Badminton => {
                const F: &[Formation] = &[
                    f("1", false, &[1]),
                    f("2", false, &[2]),
                    f("1-1", false, &[1, 1]),
                ];
                F
            }
            Sport::IceHockey | Sport::Floorball => {
                const F: &[Formation] = &[
                    f("2-3", true, &[2, 3]),
                    f("2-1-2", true, &[2, 1, 2]),
                    f("1-2-2", true, &[2, 2, 1]),
                    f("1-3-1", true, &[1, 3, 1]),
                    f("4v5 box", true, &[2, 2]),
                ];
                F
            }
            Sport::FieldHockey => {
                const F: &[Formation] = &[
                    f("4-3-3", true, &[4, 3, 3]),
                    f("3-3-3-1", true, &[1, 3, 3, 3]),
                    f("5-3-2", true, &[2, 3, 5]),
                    f("4-4-2", true, &[4, 4, 2]),
                    f("Hockey5s", true, &[2, 2]),
                ];
                F
            }
            Sport::Rugby => {
                const F: &[Formation] = &[
                    f("XV", false, &[1, 2, 3, 1, 3, 2, 3]),
                    f("XIII", false, &[1, 2, 3, 1, 3, 3]),
                    f("7s", false, &[1, 3, 3]),
                ];
                F
            }
            Sport::AmericanFootball => {
                const F: &[Formation] = &[
                    f("I-form", false, &[1, 1, 1, 8]),
                    f("Shotgun", false, &[2, 2, 7]),
                    f("4-3", false, &[4, 3, 4]),
                    f("3-4", false, &[4, 4, 3]),
                    f("Nickel", false, &[5, 2, 4]),
                ];
                F
            }
            Sport::Gaelic => {
                const F: &[Formation] = &[
                    f("15", true, &[3, 3, 2, 3, 3]),
                    f("13", true, &[3, 2, 2, 2, 3]),
                ];
                F
            }
            Sport::Lacrosse => {
                const F: &[Formation] = &[
                    f("3-3-3", true, &[3, 3, 3]),
                    f("4-2-3", true, &[4, 2, 3]),
                    f("Sixes", true, &[2, 3]),
                ];
                F
            }
            Sport::Custom => {
                const F: &[Formation] = &[
                    f("1-2-1", true, &[1, 2, 1]),
                    f("5", false, &[2, 1, 2]),
                    f("3", false, &[1, 2]),
                ];
                F
            }
        }
    }

    /// Starting positions for a team attacking to the right, given the real pitch size.
    pub fn place(self, form: &Formation, length: f32, width: f32) -> Vec<Pt> {
        let mut out = vec![];
        let half = length / 2.0;
        if form.keeper {
            let line = self.pitch(length, width).goals.first().map_or(-half, |g| g.at.x);
            out.push(pt(line + length * 0.03, 0.0));
        }
        // Net sports and basketball fill the half; invasion games start a little off the goal line.
        let (back, front) = if form.keeper { (-0.72, -0.12) } else { (-0.78, -0.2) };
        let n = form.rows.len();
        for (r, &count) in form.rows.iter().enumerate() {
            let k = if n == 1 { 0.35 } else { r as f32 / (n - 1) as f32 };
            let x = half * (back + (front - back) * k);
            for i in 0..count {
                let u = if count == 1 { 0.0 } else { i as f32 / (count - 1) as f32 * 2.0 - 1.0 };
                let spread = match count {
                    1 => 0.0,
                    2 => 0.22,
                    3 => 0.31,
                    _ => 0.38,
                };
                // Wide players sit slightly higher, as teams usually line up.
                let push = if count >= 4 { u.abs().powi(2) * half * 0.05 } else { 0.0 };
                out.push(pt(x + push, u * spread * width));
            }
        }
        out
    }

    pub fn pitch(self, length: f32, width: f32) -> Pitch {
        let (l, w) = (length / 2.0, width / 2.0);
        let mut m = M(vec![]);
        let mut goals = vec![];
        let mut net = None;
        let mut edge = None;
        let (mut margin, mut line) = (length * 0.045, 0.12);
        let goal = |x: f32, width: f32, height: f32, depth: f32, kind: GoalKind| {
            [
                Goal { at: pt(-x, 0.0), width, height, depth, kind },
                Goal { at: pt(x, 0.0), width, height, depth, kind },
            ]
        };
        if !matches!(self, Sport::IceHockey | Sport::Floorball) {
            m.rect(-l, -w, l, w);
        }
        match self {
            Sport::Football => {
                m.line(0.0, -w, 0.0, w);
                m.circle(0.0, 0.0, 9.15);
                m.dot(0.0, 0.0, 0.25);
                for s in [-1.0, 1.0] {
                    m.rect(s * l, -20.16, s * (l - 16.5), 20.16);
                    m.rect(s * l, -9.16, s * (l - 5.5), 9.16);
                    m.dot(s * (l - 11.0), 0.0, 0.25);
                    for t in [-1.0f32, 1.0] {
                        let quarter = arc(pt(0.0, 0.0), 1.0, 0.0, FRAC_PI_2);
                        m.open(quarter.iter().map(|p| pt(s * (l - p.x), t * (w - p.y))).collect());
                    }
                }
                let a = (5.5f32 / 9.15).acos();
                m.both(arc(pt(l - 11.0, 0.0), 9.15, PI - a, PI + a));
                goals.extend(goal(l, 7.32, 2.44, 2.0, GoalKind::Net));
            }
            Sport::Futsal => {
                line = 0.08;
                m.line(0.0, -w, 0.0, w);
                m.circle(0.0, 0.0, 3.0);
                m.dot(0.0, 0.0, 0.1);
                m.both(d_area(l, 1.5, 6.0));
                for s in [-1.0, 1.0] {
                    m.dot(s * (l - 6.0), 0.0, 0.1);
                    m.dot(s * (l - 10.0), 0.0, 0.1);
                    for t in [-1.0, 1.0] {
                        m.line(s * 5.0, t * w, s * 5.0, t * (w - 0.4));
                        m.line(s * 10.0, t * w, s * 10.0, t * (w - 0.4));
                    }
                }
                goals.extend(goal(l, 3.0, 2.0, 1.0, GoalKind::Net));
            }
            Sport::Handball => {
                line = 0.08;
                m.line(0.0, -w, 0.0, w);
                m.circle(0.0, 0.0, 2.0);
                m.both(d_area(l, 1.5, 6.0));
                // Nine-metre line is dashed: 15 cm on, 15 cm off, scaled up to stay visible.
                let nine: Vec<Pt> = d_area(l, 1.5, 9.0).into_iter().filter(|p| p.y.abs() <= w).collect();
                let total = crate::geom::length(&nine);
                let mut d = 0.0;
                while d < total {
                    m.both(crate::geom::slice(&nine, d, d + 0.5));
                    d += 1.0;
                }
                for s in [-1.0, 1.0] {
                    m.line(s * (l - 7.0), -0.5, s * (l - 7.0), 0.5);
                    m.line(s * (l - 4.0), -0.075, s * (l - 4.0), 0.075);
                }
                goals.extend(goal(l, 3.0, 2.0, 1.0, GoalKind::Net));
            }
            Sport::Basketball => {
                line = 0.06;
                margin = 1.6;
                m.line(0.0, -w, 0.0, w);
                m.circle(0.0, 0.0, 1.8);
                for s in [-1.0, 1.0] {
                    m.rect(s * l, -2.45, s * (l - 5.8), 2.45);
                    m.circle(s * (l - 5.8), 0.0, 1.8);
                    for t in [-1.0, 1.0] {
                        for d in [1.75, 2.95, 3.8, 4.65] {
                            m.line(s * (l - d), t * 2.45, s * (l - d), t * 2.6);
                        }
                    }
                }
                let hoop = pt(l - 1.575, 0.0);
                let a = ((w - 0.9) / 6.75f32).asin();
                let mut three = vec![pt(l, w - 0.9)];
                three.extend(arc(hoop, 6.75, PI - a, PI + a));
                three.push(pt(l, -(w - 0.9)));
                m.both(three);
                m.both(arc(hoop, 1.25, FRAC_PI_2, PI + FRAC_PI_2));
                goals.extend(goal(l - 1.575, 1.8, 3.05, 1.2, GoalKind::Hoop));
            }
            Sport::Volleyball | Sport::BeachVolleyball => {
                line = 0.06;
                margin = 3.0;
                if self == Sport::Volleyball {
                    m.line(0.0, -w, 0.0, w);
                    m.line(-3.0, -w, -3.0, w);
                    m.line(3.0, -w, 3.0, w);
                }
                net = Some(2.43);
            }
            Sport::IceHockey => {
                line = 0.1;
                margin = 1.5;
                let red = [200, 45, 55, 255];
                let blue = [35, 90, 170, 255];
                m.0.push(Mark::Fill(rect(-0.15, -w, 0.15, w), red));
                for s in [-1.0f32, 1.0] {
                    let b = s * (l - 22.86).max(l * 0.24);
                    m.0.push(Mark::Fill(rect(b - 0.15, -w, b + 0.15, w), blue));
                    let g = s * (l - 4.0);
                    let hw = w - (8.5 - (8.5f32.powi(2) - 4.5f32.powi(2)).sqrt());
                    m.0.push(Mark::Fill(rect(g - 0.05, -hw, g + 0.05, hw), red));
                    let c = arc(pt(g, 0.0), 1.83, FRAC_PI_2, FRAC_PI_2 + s * PI);
                    m.0.push(Mark::Fill(c, [150, 200, 235, 200]));
                    for t in [-1.0, 1.0] {
                        m.circle(s * (l - 10.0), t * 6.7, 4.5);
                        m.dot(s * (l - 10.0), t * 6.7, 0.3);
                        m.dot(s * (l - 24.4).max(l * 0.18), t * 6.7, 0.3);
                    }
                }
                m.circle(0.0, 0.0, 4.5);
                m.dot(0.0, 0.0, 0.2);
                let rink = rounded(l, w, 8.5f32.min(w).min(l));
                m.0.push(Mark::Path(rink.clone(), true));
                edge = Some(rink);
                goals.extend(goal(l - 4.0, 1.83, 1.22, 1.0, GoalKind::Net));
            }
            Sport::FieldHockey => {
                line = 0.1;
                m.line(0.0, -w, 0.0, w);
                for s in [-1.0, 1.0] {
                    m.line(s * (l - 22.9), -w, s * (l - 22.9), w);
                    m.dot(s * (l - 6.4), 0.0, 0.15);
                }
                m.both(d_area(l, 1.83, 14.63));
                let outer = d_area(l, 1.83, 19.63);
                let total = crate::geom::length(&outer);
                let mut d = 0.0;
                while d < total {
                    m.both(crate::geom::slice(&outer, d, d + 0.6));
                    d += 2.4;
                }
                goals.extend(goal(l, 3.66, 2.14, 1.2, GoalKind::Net));
            }
            Sport::Floorball => {
                line = 0.07;
                margin = 1.2;
                let rink = rounded(l, w, 2.0f32.min(w).min(l));
                m.0.push(Mark::Path(rink.clone(), true));
                edge = Some(rink);
                m.line(0.0, -w, 0.0, w);
                m.dot(0.0, 0.0, 0.12);
                for s in [-1.0, 1.0] {
                    let g = l - 2.85;
                    m.rect(s * g, -2.5, s * (g - 4.0), 2.5);
                    m.rect(s * (g + 0.65), -1.25, s * (g - 0.35), 1.25);
                    for t in [-1.0, 1.0] {
                        m.dot(s * (l - 3.5), t * (w - 1.5), 0.12);
                        m.dot(0.0, t * (w - 1.5), 0.12);
                    }
                }
                goals.extend(goal(l - 2.85, 1.6, 1.15, 0.65, GoalKind::Net));
            }
            Sport::Rugby => {
                margin = 13.0;
                m.line(0.0, -w, 0.0, w);
                m.rect(-l - 10.0, -w, l + 10.0, w);
                for s in [-1.0, 1.0] {
                    m.line(s * (l - 22.0), -w, s * (l - 22.0), w);
                    m.dash_x(s * 10.0, -w, w, 3.0, 3.0);
                    m.dash_x(s * (l - 5.0), -w + 5.0, w - 5.0, 1.5, 4.0);
                    for t in [-1.0, 1.0] {
                        for d in [5.0, 15.0] {
                            for k in 0..9 {
                                let x = -l + 5.0 + k as f32 * (length - 10.0) / 8.0;
                                m.line(x - 1.5, t * (w - d), x + 1.5, t * (w - d));
                            }
                        }
                    }
                }
                goals.extend(goal(l, 5.6, 8.0, 0.0, GoalKind::Uprights));
            }
            Sport::AmericanFootball => {
                let g = l - 9.144;
                for s in [-1.0, 1.0] {
                    m.line(s * g, -w, s * g, w);
                }
                for i in 1..20 {
                    let x = -g + i as f32 * (2.0 * g / 20.0);
                    m.line(x, -w, x, w);
                }
                for i in 1..100 {
                    let x = -g + i as f32 * (2.0 * g / 100.0);
                    for y in [w - 0.6, w - 21.6 + 0.6, -(w - 21.6), -w] {
                        m.line(x, y, x, y + 0.6);
                    }
                }
                goals.extend(goal(l, 5.64, 9.0, 0.0, GoalKind::Uprights));
            }
            Sport::Gaelic => {
                m.line(-5.0, 0.0, 5.0, 0.0);
                m.line(0.0, -5.0, 0.0, 5.0);
                for s in [-1.0, 1.0] {
                    for d in [13.0, 20.0, 45.0, 65.0] {
                        if d < l {
                            m.line(s * (l - d), -w, s * (l - d), w);
                        }
                    }
                    m.rect(s * l, -7.0, s * (l - 4.5), 7.0);
                    m.rect(s * l, -9.5, s * (l - 13.0), 9.5);
                    m.dot(s * (l - 11.0), 0.0, 0.25);
                }
                m.both(arc(pt(l - 20.0, 0.0), 13.0, FRAC_PI_2, PI + FRAC_PI_2));
                goals.extend(goal(l, 6.5, 7.0, 1.6, GoalKind::GaaPosts));
            }
            Sport::Lacrosse => {
                m.line(0.0, -w, 0.0, w);
                m.dot(0.0, 0.0, 0.25);
                for s in [-1.0, 1.0] {
                    let g = l - 13.7;
                    m.circle(s * g, 0.0, 2.74);
                    m.rect(s * l, -18.3, s * (l - 32.0), 18.3);
                    for t in [-1.0, 1.0] {
                        m.line(s * 9.1, t * (w - 9.1), s * -9.1, t * (w - 9.1));
                    }
                }
                goals.extend(goal(l - 13.7, 1.83, 1.83, 1.8, GoalKind::Net));
            }
            Sport::Tennis => {
                line = 0.05;
                margin = 5.0;
                let sw = w - 1.37;
                m.line(-l, -sw, l, -sw);
                m.line(-l, sw, l, sw);
                m.line(-6.4, -sw, -6.4, sw);
                m.line(6.4, -sw, 6.4, sw);
                m.line(-6.4, 0.0, 6.4, 0.0);
                m.line(-l, 0.0, -l + 0.2, 0.0);
                m.line(l, 0.0, l - 0.2, 0.0);
                net = Some(0.98);
            }
            Sport::Padel => {
                line = 0.05;
                margin = 1.5;
                m.line(-6.95, -w, -6.95, w);
                m.line(6.95, -w, 6.95, w);
                m.line(-7.15, 0.0, 7.15, 0.0);
                net = Some(0.9);
            }
            Sport::Badminton => {
                line = 0.04;
                margin = 1.5;
                let sw = w - 0.46;
                m.line(-l, -sw, l, -sw);
                m.line(-l, sw, l, sw);
                for s in [-1.0, 1.0] {
                    m.line(s * 1.98, -w, s * 1.98, w);
                    m.line(s * (l - 0.76), -w, s * (l - 0.76), w);
                    m.line(s * 1.98, 0.0, s * l, 0.0);
                }
                net = Some(1.55);
            }
            Sport::Custom => {}
        }
        Pitch { length, width, margin, line, marks: m.0, goals, net, edge }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markings_stay_on_the_playing_area() {
        for s in Sport::ALL {
            let (l, w) = s.default_size();
            let p = s.pitch(l, w);
            let (mx, my) = (l / 2.0 + p.margin + 0.1, w / 2.0 + p.margin + 0.1);
            for m in &p.marks {
                let pts = match m {
                    Mark::Path(p, _) | Mark::Fill(p, _) => p.clone(),
                    Mark::Dot(c, _) => vec![*c],
                };
                for q in pts {
                    assert!(q.x.is_finite() && q.x.abs() <= mx && q.y.abs() <= my, "{s:?} {q:?}");
                }
            }
        }
    }

    #[test]
    fn formations_place_players_in_their_own_half() {
        for s in Sport::ALL {
            let (l, w) = s.default_size();
            assert!(!s.formations().is_empty());
            for f in s.formations() {
                let p = s.place(f, l, w);
                let want = f.rows.iter().map(|r| *r as usize).sum::<usize>() + f.keeper as usize;
                assert_eq!(p.len(), want, "{s:?} {}", f.name);
                assert!(p.iter().all(|q| q.x < 0.0 && q.x >= -l / 2.0 && q.y.abs() <= w / 2.0));
            }
        }
    }

    #[test]
    fn football_formations_named_like_4_4_2_have_eleven_players() {
        for f in Sport::Football.formations().iter().filter(|f| !f.name.contains('v')) {
            assert_eq!(f.rows.iter().map(|r| *r as u32).sum::<u32>() + 1, 11, "{}", f.name);
        }
    }
}
