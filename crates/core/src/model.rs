//! The project file: boards, squads and training sessions. Saved as JSON (`.tboard`).
use crate::geom::{Pt, pt};
use crate::sports::Sport;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

pub const FILE_EXT: &str = "tboard";
pub const FORMAT: u32 = 1;
pub type Id = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Color(pub [u8; 4]);

impl Color {
    pub const WHITE: Color = Color([255, 255, 255, 255]);
    pub const BLACK: Color = Color([20, 26, 30, 255]);
    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color([r, g, b, 255])
    }
    pub const fn from3(c: [u8; 3]) -> Color {
        Color([c[0], c[1], c[2], 255])
    }
    pub fn alpha(self, a: f32) -> Color {
        let mut c = self.0;
        c[3] = (c[3] as f32 * a.clamp(0.0, 1.0)) as u8;
        Color(c)
    }
    pub fn mix(self, o: Color, t: f32) -> Color {
        let m = |i: usize| (self.0[i] as f32 + (o.0[i] as f32 - self.0[i] as f32) * t) as u8;
        Color([m(0), m(1), m(2), m(3)])
    }
    pub fn luma(self) -> f32 {
        (0.299 * self.0[0] as f32 + 0.587 * self.0[1] as f32 + 0.114 * self.0[2] as f32) / 255.0
    }
    /// Black or white, whichever reads better on this colour.
    pub fn ink(self) -> Color {
        if self.luma() > 0.6 { Color::BLACK } else { Color::WHITE }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pattern {
    #[default]
    Plain,
    Stripes,
    Hoops,
    Halves,
    Sash,
}
impl Pattern {
    pub const ALL: [Pattern; 5] =
        [Pattern::Plain, Pattern::Stripes, Pattern::Hoops, Pattern::Halves, Pattern::Sash];
    pub fn key(self) -> &'static str {
        ["kit.plain", "kit.stripes", "kit.hoops", "kit.halves", "kit.sash"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kit {
    pub shirt: Color,
    pub trim: Color,
    pub shorts: Color,
    pub socks: Color,
    pub pattern: Pattern,
}
impl Default for Kit {
    fn default() -> Self {
        Kit {
            shirt: Color::rgb(196, 48, 43),
            trim: Color::WHITE,
            shorts: Color::WHITE,
            socks: Color::rgb(196, 48, 43),
            pattern: Pattern::Plain,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hair {
    #[default]
    Short,
    Long,
    Tied,
    Bald,
    Hijab,
}
impl Hair {
    pub const ALL: [Hair; 5] = [Hair::Short, Hair::Long, Hair::Tied, Hair::Bald, Hair::Hijab];
    pub fn key(self) -> &'static str {
        ["hair.short", "hair.long", "hair.tied", "hair.bald", "hair.hijab"][self as usize]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Member {
    pub number: u16,
    pub name: String,
    pub position: String,
    pub notes: String,
    pub skin: Color,
    pub hair: Hair,
    pub hair_color: Color,
    pub height: f32,
    /// Key into [`Project::images`].
    pub photo: Option<String>,
}
impl Default for Member {
    fn default() -> Self {
        Member {
            number: 1,
            name: String::new(),
            position: String::new(),
            notes: String::new(),
            skin: Color::rgb(205, 154, 112),
            hair: Hair::Short,
            hair_color: Color::rgb(52, 36, 28),
            height: 1.8,
            photo: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Team {
    pub name: String,
    pub kit: Kit,
    pub keeper_kit: Kit,
    pub logo: Option<String>,
    pub coach: String,
    pub squad: Vec<Member>,
}

impl Team {
    pub fn new(name: &str, kit: Kit, keeper: Color, size: u16) -> Team {
        let skins = [[205, 154, 112], [240, 200, 165], [122, 80, 54], [168, 116, 80], [84, 54, 40]];
        Team {
            name: name.into(),
            kit,
            keeper_kit: Kit { shirt: keeper, trim: Color::BLACK, shorts: keeper, socks: keeper, ..kit },
            squad: (1..=size)
                .map(|n| Member {
                    number: n,
                    skin: Color::from3(skins[(n as usize * 7) % 5]),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Badge {
    Captain,
    Goal,
    Assist,
    Yellow,
    Red,
    SubIn,
    SubOut,
    Injured,
    Star,
}
impl Badge {
    pub const ALL: [Badge; 9] = [
        Badge::Captain,
        Badge::Goal,
        Badge::Assist,
        Badge::Yellow,
        Badge::Red,
        Badge::SubIn,
        Badge::SubOut,
        Badge::Injured,
        Badge::Star,
    ];
    pub fn key(self) -> &'static str {
        [
            "badge.captain",
            "badge.goal",
            "badge.assist",
            "badge.yellow",
            "badge.red",
            "badge.subin",
            "badge.subout",
            "badge.injured",
            "badge.star",
        ][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Item {
    Cone,
    Marker,
    Pole,
    Flag,
    Hurdle,
    Ladder,
    Hoop,
    Mannequin,
    MiniGoal,
    Goal,
    Step,
    Rebounder,
    Bench,
    Mat,
}
impl Item {
    pub const ALL: [Item; 14] = [
        Item::Cone,
        Item::Marker,
        Item::Pole,
        Item::Flag,
        Item::Hurdle,
        Item::Ladder,
        Item::Hoop,
        Item::Mannequin,
        Item::MiniGoal,
        Item::Goal,
        Item::Step,
        Item::Rebounder,
        Item::Bench,
        Item::Mat,
    ];
    pub fn key(self) -> &'static str {
        [
            "item.cone",
            "item.marker",
            "item.pole",
            "item.flag",
            "item.hurdle",
            "item.ladder",
            "item.hoop",
            "item.mannequin",
            "item.minigoal",
            "item.goal",
            "item.step",
            "item.rebounder",
            "item.bench",
            "item.mat",
        ][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
    Wavy,
    Double,
}
impl Dash {
    pub const ALL: [Dash; 5] = [Dash::Solid, Dash::Dashed, Dash::Dotted, Dash::Wavy, Dash::Double];
    pub fn key(self) -> &'static str {
        ["dash.solid", "dash.dashed", "dash.dotted", "dash.wavy", "dash.double"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tip {
    #[default]
    None,
    Arrow,
    Bar,
    Dot,
}
impl Tip {
    pub const ALL: [Tip; 4] = [Tip::None, Tip::Arrow, Tip::Bar, Tip::Dot];
    pub fn key(self) -> &'static str {
        ["tip.none", "tip.arrow", "tip.bar", "tip.dot"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stroke {
    pub color: Color,
    /// Multiple of the board's base line width.
    pub width: f32,
    pub dash: Dash,
    pub start: Tip,
    pub end: Tip,
    pub fill: Option<Color>,
}
impl Default for Stroke {
    fn default() -> Self {
        Stroke {
            color: Color::WHITE,
            width: 1.0,
            dash: Dash::Solid,
            start: Tip::None,
            end: Tip::Arrow,
            fill: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shape {
    Line,
    Curve,
    Polygon,
    Rect,
    Ellipse,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Player {
        team: usize,
        number: u16,
        #[serde(default)]
        name: String,
        #[serde(default)]
        keeper: bool,
        #[serde(default)]
        bib: Option<Color>,
        #[serde(default)]
        badges: Vec<Badge>,
    },
    Ball,
    Item {
        item: Item,
        color: Color,
    },
    /// Points are relative to the object's position. Rect and ellipse use two opposite corners.
    Draw {
        shape: Shape,
        points: Vec<Pt>,
        stroke: Stroke,
    },
    Text {
        text: String,
        color: Color,
        #[serde(default)]
        back: Option<Color>,
    },
    /// A picture the coach imported as their own item.
    Picture {
        image: String,
        aspect: f32,
    },
    /// A line or filled area that follows players.
    Link {
        ids: Vec<Id>,
        closed: bool,
        stroke: Stroke,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    /// Runs when moving, stands when still.
    #[default]
    Auto,
    Kick,
    Header,
    Throw,
    Shoot,
    Jump,
    DiveLeft,
    DiveRight,
    Block,
    Slide,
    Sit,
    Celebrate,
}
impl Action {
    pub const ALL: [Action; 12] = [
        Action::Auto,
        Action::Kick,
        Action::Header,
        Action::Throw,
        Action::Shoot,
        Action::Jump,
        Action::DiveLeft,
        Action::DiveRight,
        Action::Block,
        Action::Slide,
        Action::Sit,
        Action::Celebrate,
    ];
    pub fn key(self) -> &'static str {
        [
            "act.auto",
            "act.kick",
            "act.header",
            "act.throw",
            "act.shoot",
            "act.jump",
            "act.diveleft",
            "act.diveright",
            "act.block",
            "act.slide",
            "act.sit",
            "act.celebrate",
        ][self as usize]
    }
}

/// Where an object is, and what it does, in one animation frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub pos: Pt,
    /// Radians; 0 looks to the right.
    pub rot: f32,
    pub visible: bool,
    /// Points the object passes on its way from the previous frame.
    pub via: Vec<Pt>,
    pub action: Action,
    /// Player carrying the ball.
    pub owner: Option<Id>,
    /// Highest point of the ball's flight into this frame, in metres.
    pub loft: f32,
}
impl Default for State {
    fn default() -> Self {
        State {
            pos: pt(0.0, 0.0),
            rot: 0.0,
            visible: true,
            via: vec![],
            action: Action::Auto,
            owner: None,
            loft: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: Id,
    pub kind: Kind,
    #[serde(default = "one")]
    pub scale: f32,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub highlight: Option<Color>,
    #[serde(default)]
    pub trail: bool,
}
fn one() -> f32 {
    1.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Frame {
    /// Seconds to move from the previous frame into this one.
    pub travel: f32,
    /// Seconds to stay still once there.
    pub hold: f32,
    pub caption: String,
    pub states: BTreeMap<Id, State>,
}
impl Default for Frame {
    fn default() -> Self {
        Frame { travel: 2.0, hold: 0.0, caption: String::new(), states: BTreeMap::new() }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Area {
    #[default]
    Full,
    LeftHalf,
    RightHalf,
    LeftThird,
    MiddleThird,
    RightThird,
}
impl Area {
    pub const ALL: [Area; 6] =
        [Area::Full, Area::LeftHalf, Area::RightHalf, Area::LeftThird, Area::MiddleThird, Area::RightThird];
    pub fn key(self) -> &'static str {
        ["area.full", "area.left", "area.right", "area.left3", "area.mid3", "area.right3"][self as usize]
    }
    /// Fraction of the pitch length shown, from -0.5 to 0.5.
    pub fn span(self) -> (f32, f32) {
        let t = 1.0 / 6.0;
        [(-0.5, 0.5), (-0.5, 0.0), (0.0, 0.5), (-0.5, -t), (-t, t), (t, 0.5)][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mowing {
    Plain,
    #[default]
    Stripes,
    Checks,
    Rings,
}
impl Mowing {
    pub const ALL: [Mowing; 4] = [Mowing::Plain, Mowing::Stripes, Mowing::Checks, Mowing::Rings];
    pub fn key(self) -> &'static str {
        ["mow.plain", "mow.stripes", "mow.checks", "mow.rings"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Token {
    #[default]
    Disc,
    Shirt,
    Body,
}
impl Token {
    pub const ALL: [Token; 3] = [Token::Disc, Token::Shirt, Token::Body];
    pub fn key(self) -> &'static str {
        ["token.disc", "token.shirt", "token.body"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Venue {
    #[default]
    Open,
    Stadium,
    Park,
    Hall,
}
impl Venue {
    pub const ALL: [Venue; 4] = [Venue::Open, Venue::Stadium, Venue::Park, Venue::Hall];
    pub fn key(self) -> &'static str {
        ["venue.open", "venue.stadium", "venue.park", "venue.hall"][self as usize]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ground {
    pub sport: Sport,
    pub length: f32,
    pub width: f32,
    pub area: Area,
    pub portrait: bool,
    pub grass: Color,
    pub grass2: Color,
    pub border: Color,
    pub lines: Color,
    pub mowing: Mowing,
    pub show_lines: bool,
    pub show_goals: bool,
    /// Training grid: columns and rows, 0 for none.
    pub grid: (u8, u8),
    /// Photo to draw on instead of a pitch (key into project images) and its aspect ratio.
    pub photo: Option<(String, f32)>,
}
impl Default for Ground {
    fn default() -> Self {
        Ground::new(Sport::Football)
    }
}
impl Ground {
    pub fn new(sport: Sport) -> Ground {
        let (length, width) = sport.default_size();
        let [a, b, c] = sport.surface().map(Color::from3);
        Ground {
            sport,
            length,
            width,
            area: Area::Full,
            portrait: false,
            grass: a,
            grass2: b,
            border: c,
            lines: if sport == Sport::IceHockey { Color::rgb(200, 45, 55) } else { Color::WHITE },
            mowing: if a == b { Mowing::Plain } else { Mowing::Stripes },
            show_lines: true,
            show_goals: true,
            grid: (0, 0),
            photo: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub token: Token,
    pub token_scale: f32,
    pub names: bool,
    pub numbers: bool,
    pub facing: bool,
    /// Colour the area each player reaches first.
    pub voronoi: bool,
    /// Show the runs from the previous frame as dashed arrows.
    pub runs: bool,
    pub venue: Venue,
    pub blocky: bool,
    pub shadows: bool,
    /// Ease in and out of each move.
    pub ease: bool,
}
impl Default for Look {
    fn default() -> Self {
        Look {
            token: Token::Disc,
            token_scale: 1.0,
            names: true,
            numbers: true,
            facing: false,
            voronoi: false,
            runs: true,
            venue: Venue::Open,
            blocky: false,
            shadows: true,
            ease: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Board {
    pub id: Id,
    pub name: String,
    pub animated: bool,
    pub ground: Ground,
    pub look: Look,
    /// Back to front.
    pub objects: Vec<Object>,
    pub frames: Vec<Frame>,
    pub notes: String,
}
impl Default for Board {
    fn default() -> Self {
        Board {
            id: 1,
            name: String::new(),
            animated: false,
            ground: Ground::default(),
            look: Look::default(),
            objects: vec![],
            frames: vec![Frame::default()],
            notes: String::new(),
        }
    }
}

impl Board {
    pub fn new(id: Id, name: &str, sport: Sport, animated: bool) -> Board {
        Board { id, name: name.into(), animated, ground: Ground::new(sport), ..Default::default() }
    }

    pub fn object(&self, id: Id) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }
    pub fn object_mut(&mut self, id: Id) -> Option<&mut Object> {
        self.objects.iter_mut().find(|o| o.id == id)
    }
    fn next_id(&self) -> Id {
        self.objects.iter().map(|o| o.id).max().unwrap_or(0) + 1
    }

    /// Add an object at the same place in every frame. It is hidden before `from`.
    pub fn add(&mut self, kind: Kind, pos: Pt, rot: f32, from: usize) -> Id {
        let id = self.next_id();
        self.objects.push(Object { id, kind, scale: 1.0, locked: false, highlight: None, trail: false });
        for (i, f) in self.frames.iter_mut().enumerate() {
            f.states.insert(id, State { pos, rot, visible: i >= from, ..Default::default() });
        }
        id
    }

    pub fn remove(&mut self, ids: &[Id]) {
        self.objects.retain(|o| !ids.contains(&o.id));
        for o in &mut self.objects {
            if let Kind::Link { ids: l, .. } = &mut o.kind {
                l.retain(|i| !ids.contains(i));
            }
        }
        let dead: Vec<Id> = self
            .objects
            .iter()
            .filter(|o| matches!(&o.kind, Kind::Link { ids, .. } if ids.len() < 2))
            .map(|o| o.id)
            .collect();
        self.objects.retain(|o| !dead.contains(&o.id));
        for f in &mut self.frames {
            f.states.retain(|k, _| !ids.contains(k) && !dead.contains(k));
            for s in f.states.values_mut() {
                if s.owner.is_some_and(|o| ids.contains(&o)) {
                    s.owner = None;
                }
            }
        }
    }

    /// Copy the current frame and insert it after itself.
    pub fn add_frame(&mut self, after: usize) -> usize {
        let mut f = self.frames[after].clone();
        f.caption.clear();
        for s in f.states.values_mut() {
            s.via.clear();
            s.action = Action::Auto;
            s.loft = 0.0;
        }
        f.travel = 2.0;
        self.frames.insert(after + 1, f);
        after + 1
    }

    pub fn state(&self, frame: usize, id: Id) -> State {
        self.frames.get(frame).and_then(|f| f.states.get(&id)).cloned().unwrap_or_default()
    }

    /// Objects copied with all their frame states, for the clipboard.
    pub fn copy(&self, ids: &[Id], frame: usize) -> Vec<(Object, State)> {
        self.objects
            .iter()
            .filter(|o| ids.contains(&o.id))
            .map(|o| (o.clone(), self.state(frame, o.id)))
            .collect()
    }

    pub fn paste(&mut self, clip: &[(Object, State)], shift: Pt) -> Vec<Id> {
        let mut map = BTreeMap::new();
        for (o, s) in clip {
            let id = self.next_id();
            map.insert(o.id, id);
            self.objects.push(Object { id, locked: false, ..o.clone() });
            for f in &mut self.frames {
                let st = State { pos: s.pos + shift, via: vec![], owner: None, ..s.clone() };
                f.states.insert(id, st);
            }
        }
        for o in &mut self.objects {
            if map.values().any(|v| *v == o.id)
                && let Kind::Link { ids, .. } = &mut o.kind
            {
                *ids = ids.iter().filter_map(|i| map.get(i).copied()).collect();
            }
        }
        // A copied link whose players were not copied has nothing to follow.
        let empty: Vec<Id> = self
            .objects
            .iter()
            .filter(|o| matches!(&o.kind, Kind::Link { ids, .. } if ids.len() < 2))
            .map(|o| o.id)
            .collect();
        self.remove(&empty);
        map.into_values().filter(|i| !empty.contains(i)).collect()
    }

    /// Repair anything a hand-edited or damaged file could contain.
    pub fn sanitize(&mut self) {
        if self.frames.is_empty() {
            self.frames.push(Frame::default());
        }
        if !self.animated {
            self.frames.truncate(1);
        }
        let fix = |v: &mut f32, lo: f32, hi: f32, d: f32| {
            *v = if v.is_finite() { v.clamp(lo, hi) } else { d };
        };
        fix(&mut self.ground.length, 3.0, 400.0, 40.0);
        fix(&mut self.ground.width, 3.0, 400.0, 30.0);
        fix(&mut self.look.token_scale, 0.3, 4.0, 1.0);
        let mut seen = std::collections::BTreeSet::new();
        self.objects.retain(|o| seen.insert(o.id));
        for o in &mut self.objects {
            fix(&mut o.scale, 0.1, 20.0, 1.0);
            if let Kind::Player { team, .. } = &mut o.kind {
                *team = (*team).min(1);
            }
        }
        for f in &mut self.frames {
            fix(&mut f.travel, 0.1, 60.0, 2.0);
            fix(&mut f.hold, 0.0, 60.0, 0.0);
            f.states.retain(|k, _| seen.contains(k));
            for id in &seen {
                f.states.entry(*id).or_default();
            }
            for s in f.states.values_mut() {
                fix(&mut s.pos.x, -1000.0, 1000.0, 0.0);
                fix(&mut s.pos.y, -1000.0, 1000.0, 0.0);
                fix(&mut s.rot, -1000.0, 1000.0, 0.0);
                fix(&mut s.loft, 0.0, 60.0, 0.0);
                s.via.retain(|p| p.x.is_finite() && p.y.is_finite());
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Block {
    pub title: String,
    pub board: Option<Id>,
    pub minutes: u32,
    pub description: String,
    pub points: String,
    pub equipment: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub title: String,
    pub date: String,
    pub time: String,
    pub place: String,
    pub players: u32,
    pub objective: String,
    pub notes: String,
    pub blocks: Vec<Block>,
}
impl Session {
    pub fn minutes(&self) -> u32 {
        self.blocks.iter().map(|b| b.minutes).sum()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Match {
    pub competition: String,
    pub date: String,
    pub score: (u16, u16),
    pub notes: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub format: u32,
    pub name: String,
    pub author: String,
    pub tags: String,
    pub sport: Sport,
    pub teams: [Team; 2],
    pub boards: Vec<Board>,
    pub sessions: Vec<Session>,
    pub game: Match,
    /// PNG or JPEG data, base64.
    pub images: BTreeMap<String, Arc<str>>,
}
impl Default for Project {
    fn default() -> Self {
        Project::new("", Sport::Football, ["A", "B"])
    }
}

#[derive(Debug)]
pub enum LoadError {
    Damaged(String),
    /// Written by a newer version of the app.
    Newer(u32),
}
impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Damaged(e) => write!(f, "{e}"),
            LoadError::Newer(v) => write!(f, "file format {v}"),
        }
    }
}

impl Project {
    pub fn new(name: &str, sport: Sport, teams: [&str; 2]) -> Project {
        let size = sport
            .formations()
            .iter()
            .map(|f| f.rows.iter().map(|r| *r as u16).sum::<u16>() + f.keeper as u16)
            .max()
            .unwrap_or(5);
        let blue = Kit {
            shirt: Color::rgb(28, 84, 160),
            shorts: Color::rgb(24, 40, 78),
            socks: Color::rgb(28, 84, 160),
            ..Kit::default()
        };
        Project {
            format: FORMAT,
            name: name.into(),
            author: String::new(),
            tags: String::new(),
            sport,
            teams: [
                Team::new(teams[0], Kit::default(), Color::rgb(240, 196, 60), size + 5),
                Team::new(teams[1], blue, Color::rgb(120, 200, 140), size + 5),
            ],
            boards: vec![],
            sessions: vec![],
            game: Match::default(),
            images: BTreeMap::new(),
        }
    }

    pub fn next_board_id(&self) -> Id {
        self.boards.iter().map(|b| b.id).max().unwrap_or(0) + 1
    }

    /// Place a formation for one side, reusing that side's players already on the board.
    pub fn apply_formation(&self, board: &mut Board, frame: usize, team: usize, index: usize) {
        let g = &board.ground;
        let forms = g.sport.formations();
        let Some(form) = forms.get(index) else { return };
        let spots = g.sport.place(form, g.length, g.width);
        let flip = if team == 0 { 1.0 } else { -1.0 };
        let rot = if team == 0 { 0.0 } else { std::f32::consts::PI };
        let existing: Vec<Id> = board
            .objects
            .iter()
            .filter(|o| matches!(o.kind, Kind::Player { team: t, .. } if t == team))
            .map(|o| o.id)
            .collect();
        for (i, p) in spots.iter().enumerate() {
            let pos = pt(p.x * flip, p.y * flip);
            if let Some(id) = existing.get(i) {
                if let Some(s) = board.frames[frame].states.get_mut(id) {
                    s.pos = pos;
                    s.rot = rot;
                    s.visible = true;
                }
            } else {
                let m = self.teams[team].squad.get(i);
                board.add(
                    Kind::Player {
                        team,
                        number: m.map_or(i as u16 + 1, |m| m.number),
                        name: m.map_or(String::new(), |m| m.name.clone()),
                        keeper: form.keeper && i == 0,
                        bib: None,
                        badges: vec![],
                    },
                    pos,
                    rot,
                    0,
                );
            }
        }
        board.remove(&existing[spots.len().min(existing.len())..]);
    }

    pub fn to_json(&self) -> String {
        let mut p = self.clone();
        p.format = FORMAT;
        p.drop_unused_images();
        serde_json::to_string(&p).expect("project always serializes")
    }

    pub fn from_json(text: &str) -> Result<Project, LoadError> {
        let v: serde_json::Value =
            serde_json::from_str(text).map_err(|e| LoadError::Damaged(e.to_string()))?;
        let format = v.get("format").and_then(|f| f.as_u64()).unwrap_or(0) as u32;
        if format == 0 {
            return Err(LoadError::Damaged("not a Tactical Board project".into()));
        }
        if format > FORMAT {
            return Err(LoadError::Newer(format));
        }
        let mut p: Project =
            serde_json::from_value(v).map_err(|e| LoadError::Damaged(e.to_string()))?;
        let mut seen = std::collections::BTreeSet::new();
        for b in &mut p.boards {
            while !seen.insert(b.id) {
                b.id += 1;
            }
            b.sanitize();
        }
        Ok(p)
    }

    pub fn add_image(&mut self, bytes: &[u8]) -> Result<(String, f32), String> {
        use base64::Engine;
        let mut r = image::ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|e| e.to_string())?;
        let mut lim = image::Limits::default();
        lim.max_image_width = Some(12000);
        lim.max_image_height = Some(12000);
        r.limits(lim);
        let img = r.decode().map_err(|e| e.to_string())?;
        // Large photos make projects slow to save and share; 1920 px is plenty for a board.
        let img = if img.width().max(img.height()) > 1920 {
            img.resize(1920, 1920, image::imageops::FilterType::Triangle)
        } else {
            img
        };
        let aspect = img.width() as f32 / img.height().max(1) as f32;
        let mut out = std::io::Cursor::new(vec![]);
        if img.color().has_alpha() {
            img.write_to(&mut out, image::ImageFormat::Png)
        } else {
            image::DynamicImage::ImageRgb8(img.to_rgb8()).write_to(&mut out, image::ImageFormat::Jpeg)
        }
        .map_err(|e| e.to_string())?;
        let n = (1..).find(|n| !self.images.contains_key(&format!("img{n}"))).unwrap();
        let key = format!("img{n}");
        self.images.insert(key.clone(), base64::engine::general_purpose::STANDARD.encode(out.into_inner()).into());
        Ok((key, aspect))
    }

    pub fn image(&self, key: &str) -> Option<image::RgbaImage> {
        use base64::Engine;
        let b = base64::engine::general_purpose::STANDARD.decode(self.images.get(key)?.as_bytes()).ok()?;
        Some(image::load_from_memory(&b).ok()?.to_rgba8())
    }

    fn drop_unused_images(&mut self) {
        let mut used = std::collections::BTreeSet::new();
        for t in &self.teams {
            used.extend(t.logo.clone());
            used.extend(t.squad.iter().filter_map(|m| m.photo.clone()));
        }
        for b in &self.boards {
            used.extend(b.ground.photo.clone().map(|p| p.0));
            for o in &b.objects {
                if let Kind::Picture { image, .. } = &o.kind {
                    used.insert(image.clone());
                }
            }
        }
        self.images.retain(|k, _| used.contains(k));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Project {
        let mut p = Project::new("Test", Sport::Football, ["Home", "Away"]);
        let mut b = Board::new(1, "Kick-off", Sport::Football, true);
        p.apply_formation(&mut b, 0, 0, 0);
        p.apply_formation(&mut b, 0, 1, 1);
        b.add(Kind::Ball, pt(0.0, 0.0), 0.0, 0);
        b.add_frame(0);
        p.boards.push(b);
        p
    }

    #[test]
    fn project_survives_save_and_load() {
        let p = sample();
        assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    }

    #[test]
    fn rejects_foreign_newer_and_truncated_files() {
        assert!(matches!(Project::from_json("{}"), Err(LoadError::Damaged(_))));
        assert!(matches!(Project::from_json("{\"format\":99}"), Err(LoadError::Newer(99))));
        let j = sample().to_json();
        assert!(matches!(Project::from_json(&j[..j.len() / 2]), Err(LoadError::Damaged(_))));
    }

    #[test]
    fn changing_formation_moves_players_instead_of_adding_more() {
        let p = sample();
        let mut b = p.boards[0].clone();
        p.apply_formation(&mut b, 0, 0, 6);
        let home = |b: &Board| {
            b.objects.iter().filter(|o| matches!(o.kind, Kind::Player { team: 0, .. })).count()
        };
        assert_eq!(home(&b), 11);
        p.apply_formation(&mut b, 0, 0, 14);
        assert_eq!(home(&b), 5);
    }

    #[test]
    fn removing_a_player_releases_the_ball_and_links() {
        let mut b = sample().boards[0].clone();
        let ball = b.objects.last().unwrap().id;
        b.frames[0].states.get_mut(&ball).unwrap().owner = Some(1);
        let link =
            b.add(Kind::Link { ids: vec![1, 2], closed: false, stroke: Stroke::default() }, pt(0., 0.), 0.0, 0);
        b.remove(&[1]);
        assert_eq!(b.state(0, ball).owner, None);
        assert!(b.object(link).is_none());
        assert!(!b.frames[0].states.contains_key(&link));
    }

    #[test]
    fn paste_gives_new_ids_and_rewires_links() {
        let mut b = sample().boards[0].clone();
        let link =
            b.add(Kind::Link { ids: vec![1, 2], closed: false, stroke: Stroke::default() }, pt(0., 0.), 0.0, 0);
        let clip = b.copy(&[1, 2, link], 0);
        let new = b.paste(&clip, pt(2.0, 2.0));
        assert_eq!(new.len(), 3);
        let Kind::Link { ids, .. } = &b.object(new[2]).unwrap().kind else { panic!() };
        assert_eq!(ids, &new[..2]);
        assert_eq!(b.state(1, new[0]).pos, b.state(0, 1).pos + pt(2.0, 2.0));
    }

    #[test]
    fn sanitize_repairs_hostile_values() {
        let mut p = sample();
        p.boards[0].frames[0].states.get_mut(&1).unwrap().pos.x = 1e30;
        p.boards[0].frames[1].states.remove(&2);
        p.boards[0].ground.length = 0.0;
        let q = Project::from_json(&p.to_json()).unwrap();
        assert!(q.boards[0].state(0, 1).pos.x <= 1000.0);
        assert!(q.boards[0].frames[1].states.contains_key(&2));
        assert!(q.boards[0].ground.length >= 3.0);
    }

    #[test]
    fn unused_images_are_not_saved() {
        let mut p = sample();
        let mut png = std::io::Cursor::new(vec![]);
        image::RgbaImage::new(4, 2).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let (a, ratio) = p.add_image(png.get_ref()).unwrap();
        let (b, _) = p.add_image(png.get_ref()).unwrap();
        assert_eq!(ratio, 2.0);
        p.teams[0].logo = Some(a.clone());
        let q = Project::from_json(&p.to_json()).unwrap();
        assert!(q.image(&a).is_some() && !q.images.contains_key(&b));
        assert!(p.add_image(b"not an image").is_err());
    }
}
