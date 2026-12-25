//! The board itself: painting, selecting, moving and drawing, in 2D and 3D.
use crate::app::{App, Tool};
use crate::files::Purpose;
use crate::paint::{c32, paint};
use crate::ui::{self, Icon, chip, icon, raw, t};
use eframe::egui::{self, Color32, Key, PointerButton, Pos2, Rect, Sense, Stroke as Line, pos2, vec2};
use tactical_board_core::anim::{self, Live};
use tactical_board_core::geom::{Pt, inside, path_dist, pt, simplify};
use tactical_board_core::model::*;
use tactical_board_core::scene::{self, LiveMap, Opts};
use tactical_board_core::view::{Camera, P3, Preset, View};

#[derive(Clone, Debug, Default)]
pub enum Drag {
    #[default]
    None,
    /// Last ground position.
    Move(Pt),
    Turn(Id),
    Point(Id, usize),
    Via(Id, usize),
    Box(Pos2),
    Orbit,
    New(Id),
    Stroke(Vec<Pt>),
    /// Corners clicked so far.
    Poly(Vec<Pt>),
    Link(Vec<Id>),
}

impl App {
    pub fn view(&self, w: f32, h: f32, live: &LiveMap) -> View {
        if !self.view3d {
            return View::flat(self.b(), w, h, self.zoom, self.pan);
        }
        if let Some(l) = self.eye.and_then(|e| live.get(&e)) {
            return View::first_person(l.pos, l.rot, 2.0, w, h);
        }
        View::camera(&self.cam, w, h)
    }

    pub fn move_selection(&mut self, d: Pt) {
        let f = self.frame;
        for id in self.sel.clone() {
            let b = self.bm();
            if b.object(id).is_none_or(|o| o.locked) {
                continue;
            }
            if let Some(s) = b.frames[f].states.get_mut(&id) {
                s.pos = s.pos + d;
                s.owner = None;
            }
        }
    }

    fn snap(&self, p: Pt, off: bool) -> Pt {
        if !self.settings.snap || off {
            return p;
        }
        let s = self.b().ground.sport.token() * 0.5;
        pt((p.x / s).round() * s, (p.y / s).round() * s)
    }

    fn hit(&self, v: &View, live: &LiveMap, at: Pt) -> Option<Id> {
        let b = self.b();
        let rank = |o: &Object| match o.kind {
            Kind::Ball => 0,
            Kind::Player { .. } => 1,
            Kind::Text { .. } => 2,
            Kind::Item { .. } | Kind::Picture { .. } => 3,
            _ => 4,
        };
        let mut best: Option<(i32, f32, Id)> = None;
        for o in b.objects.iter().rev() {
            let Some(l) = live.get(&o.id).filter(|l| l.alpha > 0.05) else { continue };
            let d = match &o.kind {
                Kind::Draw { shape, points, stroke } => {
                    let (p, closed) = scene::draw_outline(*shape, points, l, o.scale);
                    let p: Vec<Pt> = p.iter().filter_map(|q| v.project(P3::on(*q, 0.0))).map(|s| s.p).collect();
                    if stroke.fill.is_some() && inside(at, &p) { Some(5.0) } else { Some(path_dist(at, &p, closed)).filter(|d| *d < if self.finger { 18.0 } else { 9.0 }) }
                }
                Kind::Link { ids, closed, .. } => {
                    let p = scene::link_points(ids, *closed, live);
                    let p: Vec<Pt> = p.iter().filter_map(|q| v.project(P3::on(*q, 0.0))).map(|s| s.p).collect();
                    Some(path_dist(at, &p, *closed)).filter(|d| *d < if self.finger { 18.0 } else { 8.0 })
                }
                kind => {
                    let r = scene::reach(b, o);
                    let tall = if v.is_3d() && matches!(kind, Kind::Player { .. }) { 1.4 } else { 0.0 };
                    let Some(s) = v.project(P3::on(l.pos, tall)) else { continue };
                    let mut rp = (r * s.k).max(10.0);
                    if v.is_3d() {
                        rp = rp.max(1.5 * s.k);
                    }
                    let mut d = s.p.dist(at);
                    if let Kind::Text { text, .. } = kind {
                        let size = b.ground.sport.token() * 1.5 * o.scale * s.k;
                        let w = text.lines().map(|t| tactical_board_core::text::width(t, tactical_board_core::text::Font::Bold, size)).fold(0.0, f32::max);
                        let h = text.lines().count() as f32 * size * 0.6;
                        d = if (at.x - s.p.x).abs() < w / 2.0 + 6.0 && (at.y - s.p.y).abs() < h + 6.0 { 0.0 } else { f32::MAX };
                    }
                    if let Kind::Picture { aspect, .. } = kind {
                        rp *= aspect.max(1.0);
                    }
                    Some(d).filter(|d| *d < if self.finger { rp.max(24.0) } else { rp })
                }
            };
            if let Some(d) = d {
                let k = (rank(o), d);
                if best.is_none_or(|b| (k.0, k.1) < (b.0, b.1)) {
                    best = Some((k.0, k.1, o.id));
                }
            }
        }
        best.map(|b| b.2)
    }

    pub fn board_view(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let size = ui.available_size().max(vec2(80.0, 80.0));
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let (w, h) = (rect.width(), rect.height());
        self.area = rect;
        if self.playing {
            let end = anim::times(self.b()).1;
            self.time += ctx.input(|i| i.stable_dt).min(0.1) * self.speed;
            if self.time > end + if self.looping { 0.5 } else { 0.0 } {
                if self.looping {
                    self.time = 0.0;
                } else {
                    self.time = end;
                    self.playing = false;
                    self.frame = self.b().frames.len() - 1;
                }
            }
            ctx.request_repaint();
        }
        let live = if self.playing { anim::sample(self.b(), self.time) } else { anim::still(self.b(), self.frame) };
        let v = self.view(w, h, &live);
        self.touches(ui, rect);
        if !self.playing && !self.pinch {
            self.interact(ui, &resp, rect, &v, &live);
        }
        if !self.pinch {
            self.navigate(ui, &resp, rect);
        }

        // Edits made above show in the same frame.
        let live = if self.playing { live } else { anim::still(self.b(), self.frame) };
        let v = self.view(w, h, &live);
        let painter = ui.painter_at(rect);
        let now = ctx.input(|i| i.time) as f32;
        if self.b().objects.iter().any(|o| o.highlight.is_some()) {
            ctx.request_repaint_after_secs(0.04);
        }
        let opt = Opts {
            time: now,
            runs: (self.b().animated && !self.playing).then_some(self.frame),
            eye: self.eye.filter(|_| self.view3d),
        };
        paint(&painter, rect.min, &scene::ground(self.b(), &v), &self.tex);
        paint(&painter, rect.min, &scene::objects(&self.project, self.b(), &live, &v, &opt), &self.tex);
        let text = if self.playing { tactical_board_core::video::caption_at(self.b(), self.time) } else { &self.b().frames[self.frame].caption };
        paint(&painter, rect.min, &scene::caption(text, w, h), &self.tex);
        if !self.playing {
            self.overlay(&painter, rect, &v, &live, resp.hover_pos());
        }
        self.view_bar(ui, rect);
    }

    /// Two fingers move and zoom the view. Until both are lifted, neither one edits the board.
    fn touches(&mut self, ui: &egui::Ui, rect: Rect) {
        let (two, any, released, mouse) = ui.input(|i| (i.multi_touch(), i.any_touches(), i.pointer.any_released(), i.pointer.hover_pos().is_some()));
        if any {
            self.finger = true;
        } else if !released {
            self.pinch = false;
            self.finger &= !mouse;
        }
        let Some(m) = two.filter(|m| rect.contains(m.center_pos)) else { return };
        if !self.pinch {
            self.pinch = true;
            self.abandon_drag();
        }
        let d = m.translation_delta;
        if self.view3d {
            self.cam.dist = (self.cam.dist / m.zoom_delta).clamp(4.0, 500.0);
            self.slide(d, rect);
        } else {
            self.zoom_at(m.zoom_delta, m.center_pos, rect);
            self.pan = self.pan + pt(d.x, d.y);
        }
    }

    /// Zoom the flat view and keep the point at `p` in place.
    fn zoom_at(&mut self, k: f32, p: Pos2, rect: Rect) {
        let old = self.zoom;
        self.zoom = (self.zoom * k).clamp(0.4, 12.0);
        let (c, f) = (p - rect.center(), self.zoom / old);
        self.pan = pt(c.x - (c.x - self.pan.x) * f, c.y - (c.y - self.pan.y) * f);
    }

    /// Move the 3D camera over the ground.
    fn slide(&mut self, d: egui::Vec2, rect: Rect) {
        let k = self.cam.dist / rect.height() * 1.2;
        self.cam.target = self.cam.target + pt(-d.x * k, -d.y * k).rot(self.cam.yaw);
    }

    /// Zoom, pan and orbit.
    fn navigate(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: Rect) {
        let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
        if resp.hovered() && (scroll != 0.0 || zoom != 1.0) {
            let k = zoom * (scroll * 0.0025).exp();
            if self.view3d {
                self.cam.dist = (self.cam.dist / k).clamp(4.0, 500.0);
            } else {
                self.zoom_at(k, resp.hover_pos().unwrap_or(rect.center()), rect);
            }
        }
        let d = resp.drag_delta();
        let pan = resp.dragged_by(PointerButton::Middle) || resp.dragged_by(PointerButton::Secondary);
        if pan {
            if self.view3d {
                self.slide(d, rect);
            } else {
                self.pan = self.pan + pt(d.x, d.y);
            }
        } else if matches!(self.drag, Drag::Orbit) {
            if let Some(id) = self.eye {
                // Turning the head turns the player.
                let f = self.frame;
                if let Some(s) = self.bm().frames[f].states.get_mut(&id) {
                    s.rot += d.x * 0.006;
                }
            } else {
                self.cam.yaw -= d.x * 0.008;
                self.cam.pitch = (self.cam.pitch + d.y * 0.006).clamp(0.05, 1.5);
            }
        }
    }

    fn put(&mut self, kind: Kind, at: Pt, rot: f32) -> Id {
        let f = self.frame;
        self.bm().add(kind, at, rot, f)
    }

    fn next_number(&self, team: usize) -> (u16, String) {
        let used: Vec<u16> = self.b().objects.iter().filter_map(|o| match o.kind {
            Kind::Player { team: t, number, .. } if t == team => Some(number),
            _ => None,
        }).collect();
        if let Some(m) = self.project.teams[team].squad.iter().find(|m| !used.contains(&m.number)) {
            return (m.number, m.name.clone());
        }
        ((1..999).find(|n| !used.contains(n)).unwrap_or(1), String::new())
    }

    fn interact(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: Rect, v: &View, live: &LiveMap) {
        let (shift, esc, enter) = ui.input(|i| (i.modifiers.shift, i.key_pressed(Key::Escape), i.key_pressed(Key::Enter)));
        let local = |p: Pos2| pt(p.x - rect.min.x, p.y - rect.min.y);
        if esc {
            if matches!(self.drag, Drag::None) {
                self.sel.clear();
                self.tool = Tool::Select;
                self.eye = None;
            }
            self.drag = Drag::None;
        }
        // The press position, not the position after the drag threshold, decides what was grabbed.
        let origin = ui.input(|i| i.pointer.press_origin()).filter(|p| rect.contains(*p));
        let hover = resp.hover_pos().or(resp.interact_pointer_pos());
        let token = self.b().ground.sport.token();
        let f = self.frame;

        if resp.drag_started_by(PointerButton::Primary)
            && let Some(o) = origin
            && let Some(g) = v.ground(local(o))
        {
            let start = self.snap(g, shift);
            self.drag = match self.tool {
                Tool::Select => self.grab(v, live, local(o), g, shift, o),
                Tool::Player(team) => {
                    let (number, name) = self.next_number(team);
                    let rot = if team == 0 { 0.0 } else { std::f32::consts::PI };
                    let id = self.put(Kind::Player { team, number, name, keeper: false, bib: None, badges: vec![] }, start, rot);
                    Drag::New(id)
                }
                Tool::Item(item) => {
                    let color = self.item_color;
                    Drag::New(self.put(Kind::Item { item, color }, start, 0.0))
                }
                Tool::Line | Tool::Curve | Tool::Rect | Tool::Ellipse | Tool::Pen => Drag::Stroke(vec![start]),
                Tool::Polygon | Tool::Link | Tool::Ball | Tool::Text => std::mem::take(&mut self.drag),
            };
        } else if resp.drag_started_by(PointerButton::Primary) && self.view3d {
            self.drag = Drag::Orbit;
        }

        if resp.dragged_by(PointerButton::Primary)
            && let Some(p) = resp.interact_pointer_pos()
            && let Some(g) = v.ground(local(p))
        {
            match &mut self.drag {
                Drag::Move(last) => {
                    let d = g - *last;
                    *last = g;
                    self.move_selection(d);
                }
                Drag::Turn(id) => {
                    let id = *id;
                    if let Some(s) = self.bm().frames[f].states.get_mut(&id) {
                        let a = (g - s.pos).angle();
                        s.rot = if shift { (a / 0.2618).round() * 0.2618 } else { a };
                    }
                }
                Drag::New(id) => {
                    let id = *id;
                    if let Some(s) = self.bm().frames[f].states.get_mut(&id)
                        && g.dist(s.pos) > token * 0.8
                    {
                        let rot = (g - s.pos).angle();
                        for fr in &mut self.bm().frames {
                            fr.states.get_mut(&id).expect("object has a state").rot = rot;
                        }
                    }
                }
                Drag::Point(id, i) => {
                    let (id, i) = (*id, *i);
                    let g = self.snap(g, shift);
                    let l = &live[&id];
                    if let Some(o) = self.bm().object_mut(id) {
                        let k = o.scale;
                        if let Kind::Draw { points, .. } = &mut o.kind
                            && let Some(q) = points.get_mut(i)
                        {
                            *q = (g - l.pos).rot(-l.rot) * (1.0 / k);
                        }
                    }
                }
                Drag::Via(id, i) => {
                    let (id, i) = (*id, *i);
                    if let Some(q) = self.bm().frames[f].states.get_mut(&id).and_then(|s| s.via.get_mut(i)) {
                        *q = g;
                    }
                }
                Drag::Stroke(pts) => {
                    let start = pts[0];
                    if self.tool == Tool::Pen {
                        if pts.last().is_none_or(|l| l.dist(g) > token * 0.15) {
                            pts.push(g);
                        }
                    } else {
                        let mut g = g;
                        if self.settings.snap {
                            let s = token * 0.5;
                            g = pt((g.x / s).round() * s, (g.y / s).round() * s);
                        }
                        if shift {
                            // Perfect shapes: straight 45° lines, squares and circles.
                            let d = g - start;
                            g = start + if matches!(self.tool, Tool::Rect | Tool::Ellipse) {
                                let m = d.x.abs().max(d.y.abs());
                                pt(m.copysign(d.x), m.copysign(d.y))
                            } else {
                                let a = (d.angle() / std::f32::consts::FRAC_PI_4).round() * std::f32::consts::FRAC_PI_4;
                                pt(d.len(), 0.0).rot(a)
                            };
                        }
                        pts.truncate(1);
                        pts.push(g);
                    }
                }
                _ => {}
            }
        }

        if resp.drag_stopped() {
            match std::mem::take(&mut self.drag) {
                Drag::Stroke(p) => self.finish_stroke(p, token),
                Drag::Box(a) => {
                    if let Some(b) = resp.interact_pointer_pos() {
                        let area = Rect::from_two_pos(a, b);
                        if !shift {
                            self.sel.clear();
                        }
                        for o in &self.project.boards[self.board].objects {
                            let l = &live[&o.id];
                            let Some(s) = v.project(P3::on(l.pos, 0.0)) else { continue };
                            let mut c = pos2(s.p.x + rect.min.x, s.p.y + rect.min.y);
                            if let Kind::Draw { shape, points, .. } = &o.kind {
                                let (p, _) = scene::draw_outline(*shape, points, l, o.scale);
                                let n = p.len().max(1) as f32;
                                let m = p.iter().fold(pt(0.0, 0.0), |a, q| a + *q) * (1.0 / n);
                                if let Some(s) = v.project(P3::on(m, 0.0)) {
                                    c = pos2(s.p.x + rect.min.x, s.p.y + rect.min.y);
                                }
                            }
                            let ok = !o.locked && l.alpha > 0.1 && !matches!(o.kind, Kind::Link { .. });
                            if ok && area.contains(c) && !self.sel.contains(&o.id) {
                                self.sel.push(o.id);
                            }
                        }
                    }
                }
                Drag::Move(_) => self.settle(shift),
                Drag::New(id) => self.sel = vec![id],
                d @ (Drag::Poly(_) | Drag::Link(_)) => self.drag = d,
                _ => {}
            }
        }

        let double = resp.double_clicked();
        if (enter || double) && matches!(self.drag, Drag::Poly(_) | Drag::Link(_)) {
            self.finish_clicks(double);
            return;
        }
        if resp.clicked_by(PointerButton::Primary)
            && let Some(p) = resp.interact_pointer_pos()
        {
            let hit = self.hit(v, live, local(p));
            let Some(g) = v.ground(local(p)).map(|g| self.snap(g, shift)) else { return };
            match self.tool {
                Tool::Select => match hit {
                    Some(id) if shift => {
                        if let Some(i) = self.sel.iter().position(|s| *s == id) {
                            self.sel.remove(i);
                        } else {
                            self.sel.push(id);
                        }
                    }
                    Some(id) => self.sel = vec![id],
                    None if !shift => self.sel.clear(),
                    None => {}
                },
                Tool::Player(team) => {
                    let (number, name) = self.next_number(team);
                    let rot = if team == 0 { 0.0 } else { std::f32::consts::PI };
                    self.put(Kind::Player { team, number, name, keeper: false, bib: None, badges: vec![] }, g, rot);
                }
                Tool::Ball => {
                    let id = self.put(Kind::Ball, g, 0.0);
                    self.attach(id);
                    self.sel = vec![id];
                    self.tool = Tool::Select;
                }
                Tool::Item(item) => {
                    let color = self.item_color;
                    self.put(Kind::Item { item, color }, g, 0.0);
                }
                Tool::Text => {
                    let kind = Kind::Text { text: raw("obj.text"), color: self.ink.color, back: Some(Color([14, 20, 26, 190])) };
                    let id = self.put(kind, g, 0.0);
                    self.sel = vec![id];
                    self.tool = Tool::Select;
                }
                Tool::Polygon => {
                    let mut pts = if let Drag::Poly(p) = &self.drag { p.clone() } else { vec![] };
                    if pts.len() > 2 && pts[0].dist(g) < token * 0.8 {
                        self.drag = Drag::Poly(pts);
                        self.finish_clicks(false);
                    } else {
                        pts.push(g);
                        self.drag = Drag::Poly(pts);
                    }
                }
                Tool::Link => {
                    let mut ids = if let Drag::Link(i) = &self.drag { i.clone() } else { vec![] };
                    let player = hit.filter(|i| self.b().object(*i).is_some_and(|o| matches!(o.kind, Kind::Player { .. } | Kind::Item { .. } | Kind::Ball)));
                    if let Some(id) = player {
                        if ids.len() > 2 && ids[0] == id {
                            ids.push(id);
                            self.drag = Drag::Link(ids);
                            self.finish_clicks(false);
                        } else {
                            if !ids.contains(&id) {
                                ids.push(id);
                            }
                            self.drag = Drag::Link(ids);
                        }
                    }
                }
                _ => {}
            }
        }
        // Double-click a handle on a run to remove it.
        if double
            && self.tool == Tool::Select
            && let (Some(p), [id]) = (hover, self.sel.as_slice())
        {
            let id = *id;
            let near = self.b().state(f, id).via.iter().position(|q| v.project(P3::on(*q, 0.0)).is_some_and(|s| s.p.dist(local(p)) < 12.0));
            if let Some(i) = near
                && let Some(s) = self.bm().frames[f].states.get_mut(&id)
            {
                s.via.remove(i);
            }
        }
        if resp.hovered() {
            let c = if self.tool == Tool::Select { egui::CursorIcon::Default } else { egui::CursorIcon::Crosshair };
            ui.ctx().set_cursor_icon(c);
        }
    }

    /// Decide what a press with the select tool starts.
    fn grab(&mut self, v: &View, live: &LiveMap, at: Pt, g: Pt, shift: bool, screen: Pos2) -> Drag {
        let f = self.frame;
        if let [id] = self.sel[..]
            && self.b().object(id).is_some_and(|o| !o.locked)
        {
            for (h, p) in self.handles(id, live) {
                if v.project(P3::on(p, 0.0)).is_some_and(|s| s.p.dist(at) < if self.finger { 22.0 } else { 12.0 }) {
                    if let Drag::Via(id, i) = h {
                        // Dragging a midpoint inserts a new bend.
                        let n = self.b().state(f, id).via.len();
                        if i >= 1000 {
                            let i = (i - 1000).min(n);
                            self.bm().frames[f].states.get_mut(&id).expect("selected object").via.insert(i, g);
                            return Drag::Via(id, i);
                        }
                    }
                    return h;
                }
            }
        }
        match self.hit(v, live, at) {
            Some(id) => {
                if !self.sel.contains(&id) {
                    if !shift {
                        self.sel.clear();
                    }
                    self.sel.push(id);
                }
                let locked = self.b().object(id).is_none_or(|o| o.locked);
                if locked { Drag::None } else {
                    // A carried ball starts from where it is shown, not from its old spot.
                    for id in self.sel.clone() {
                        let shown = live[&id].pos;
                        if let Some(s) = self.bm().frames[f].states.get_mut(&id)
                            && s.owner.take().is_some()
                        {
                            s.pos = shown;
                        }
                    }
                    Drag::Move(g)
                }
            }
            None if self.view3d => Drag::Orbit,
            None => Drag::Box(screen),
        }
    }

    /// Draggable handles of the selected object, in metres.
    fn handles(&self, id: Id, live: &LiveMap) -> Vec<(Drag, Pt)> {
        let b = self.b();
        let (Some(o), Some(l)) = (b.object(id), live.get(&id)) else { return vec![] };
        let mut out = vec![];
        match &o.kind {
            Kind::Draw { points, .. } if points.len() <= 24 => {
                for (i, q) in points.iter().enumerate() {
                    out.push((Drag::Point(id, i), l.pos + (*q * o.scale).rot(l.rot)));
                }
            }
            Kind::Draw { .. } | Kind::Link { .. } | Kind::Text { .. } | Kind::Ball => {}
            _ => {
                let r = scene::reach(b, o) + b.ground.sport.token() * 1.1;
                out.push((Drag::Turn(id), l.pos + pt(r, 0.0).rot(l.rot)));
            }
        }
        if b.animated && self.frame > 0 && !matches!(o.kind, Kind::Draw { .. } | Kind::Link { .. }) {
            let route = anim::route(b, self.frame, id);
            let (Some(a), Some(z)) = (route.first(), route.last()) else { return out };
            if tactical_board_core::geom::length(&route) > b.ground.sport.token() * 2.0 {
                let via = b.state(self.frame, id).via;
                for (i, q) in via.iter().enumerate() {
                    out.push((Drag::Via(id, i), *q));
                }
                let mut all = vec![*a];
                all.extend(&via);
                all.push(*z);
                for i in 0..all.len() - 1 {
                    out.push((Drag::Via(id, 1000 + i), all[i].lerp(all[i + 1], 0.5)));
                }
            }
        }
        out
    }

    fn settle(&mut self, shift: bool) {
        let f = self.frame;
        if self.settings.snap && !shift {
            for id in self.sel.clone() {
                let q = self.snap(self.b().state(f, id).pos, false);
                if self.b().object(id).is_some_and(|o| !o.locked)
                    && let Some(s) = self.bm().frames[f].states.get_mut(&id)
                {
                    s.pos = q;
                }
            }
        }
        for id in self.sel.clone() {
            self.attach(id);
        }
    }

    /// A ball dropped on a player belongs to that player.
    fn attach(&mut self, id: Id) {
        let f = self.frame;
        let b = self.b();
        if !b.object(id).is_some_and(|o| matches!(o.kind, Kind::Ball)) {
            return;
        }
        let at = b.state(f, id).pos;
        let r = b.ground.sport.token() * b.look.token_scale * 1.3;
        let owner = b
            .objects
            .iter()
            .filter(|o| matches!(o.kind, Kind::Player { .. }))
            .map(|o| (o.id, b.state(f, o.id)))
            .filter(|(_, s)| s.visible && s.pos.dist(at) < r)
            .min_by(|a, b| a.1.pos.dist(at).total_cmp(&b.1.pos.dist(at)))
            .map(|(i, _)| i);
        if let Some(s) = self.bm().frames[f].states.get_mut(&id) {
            s.owner = owner;
        }
    }

    fn finish_stroke(&mut self, p: Vec<Pt>, token: f32) {
        if p.len() < 2 || tactical_board_core::geom::length(&p) < token * 0.5 {
            return;
        }
        let (shape, points) = match self.tool {
            Tool::Rect => (Shape::Rect, p),
            Tool::Ellipse => (Shape::Ellipse, p),
            Tool::Pen => (Shape::Curve, simplify(&p, token * 0.12)),
            Tool::Curve => {
                // A gentle bow; its middle handle can be dragged afterwards.
                let (a, b) = (p[0], p[1]);
                let mid = a.lerp(b, 0.5) + (b - a).perp() * -0.18;
                (Shape::Curve, vec![a, mid, b])
            }
            _ => (Shape::Line, p),
        };
        self.add_drawing(shape, points);
        if self.tool != Tool::Pen {
            self.tool = Tool::Select;
        } else {
            self.sel.clear();
        }
    }

    fn add_drawing(&mut self, shape: Shape, points: Vec<Pt>) {
        let base = points[0];
        let points = points.iter().map(|q| *q - base).collect();
        let stroke = self.ink;
        let id = self.put(Kind::Draw { shape, points, stroke }, base, 0.0);
        self.sel = vec![id];
    }

    fn finish_clicks(&mut self, double: bool) {
        match std::mem::take(&mut self.drag) {
            Drag::Poly(mut p) => {
                // The second click of a double-click repeats the last corner.
                if double && p.len() > 1 && p[p.len() - 1].dist(p[p.len() - 2]) < self.b().ground.sport.token() * 0.3 {
                    p.pop();
                }
                if p.len() > 2 {
                    self.add_drawing(Shape::Polygon, p);
                    self.tool = Tool::Select;
                }
            }
            Drag::Link(mut ids) => {
                let closed = ids.len() > 3 && ids.first() == ids.last();
                if closed {
                    ids.pop();
                }
                if ids.len() > 1 {
                    let mut stroke = self.ink;
                    if closed && stroke.fill.is_none() {
                        stroke.fill = Some(stroke.color.alpha(0.22));
                    }
                    let id = self.put(Kind::Link { ids, closed, stroke }, pt(0.0, 0.0), 0.0);
                    self.sel = vec![id];
                    self.tool = Tool::Select;
                }
            }
            _ => {}
        }
    }

    /// Selection marks, handles and drawing previews: shown on screen, never exported.
    fn overlay(&self, p: &egui::Painter, rect: Rect, v: &View, live: &LiveMap, hover: Option<Pos2>) {
        let accent = Color32::from_rgb(255, 128, 66);
        let b = self.b();
        let at = |q: Pt| v.project(P3::on(q, 0.0)).map(|s| pos2(s.p.x + rect.min.x, s.p.y + rect.min.y));
        let ring = |c: Pt, r: f32, col: Color32| {
            let pts: Vec<Pos2> = tactical_board_core::geom::circle(c, r, 40).into_iter().filter_map(at).collect();
            if pts.len() > 30 {
                p.add(egui::Shape::closed_line(pts.clone(), Line::new(4.0, Color32::from_black_alpha(90))));
                p.add(egui::Shape::closed_line(pts, Line::new(2.0, col)));
            }
        };
        for id in &self.sel {
            let (Some(o), Some(l)) = (b.object(*id), live.get(id)) else { continue };
            match &o.kind {
                Kind::Draw { shape, points, .. } => {
                    let (q, closed) = scene::draw_outline(*shape, points, l, o.scale);
                    let mut q: Vec<Pos2> = q.into_iter().filter_map(at).collect();
                    if closed && let Some(f) = q.first().copied() {
                        q.push(f);
                    }
                    p.add(egui::Shape::line(q, Line::new(1.5, accent)));
                }
                Kind::Link { ids, .. } => ids.iter().filter_map(|i| live.get(i)).for_each(|l| ring(l.pos, b.ground.sport.token() * 1.25, accent)),
                _ => ring(l.pos, scene::reach(b, o) * 1.18, accent),
            }
        }
        if let [id] = self.sel[..]
            && self.tool == Tool::Select
            && b.object(id).is_some_and(|o| !o.locked)
        {
            for (h, q) in self.handles(id, live) {
                let Some(c) = at(q) else { continue };
                match h {
                    Drag::Turn(_) => {
                        if let Some(o) = at(live[&id].pos) {
                            p.line_segment([o, c], Line::new(1.5, accent));
                        }
                        p.circle(c, 6.0, accent, Line::new(1.5, Color32::WHITE));
                    }
                    Drag::Via(_, i) if i >= 1000 => {
                        p.circle(c, 4.0, Color32::from_white_alpha(140), Line::new(1.0, accent));
                    }
                    _ => {
                        p.circle(c, 5.5, Color32::WHITE, Line::new(2.0, accent));
                    }
                }
            }
        }
        let ink = Line::new(2.0, c32(self.ink.color));
        match &self.drag {
            Drag::Stroke(q) if q.len() > 1 => {
                let l = Live { pos: pt(0.0, 0.0), rot: 0.0, z: 0.0, alpha: 1.0, action: Action::Auto, phase: 0.0, gait: 0.0, speed: 0.0, trail: vec![] };
                let (shape, pts) = match self.tool {
                    Tool::Rect => (Shape::Rect, q.clone()),
                    Tool::Ellipse => (Shape::Ellipse, q.clone()),
                    Tool::Curve => (Shape::Curve, vec![q[0], q[0].lerp(q[1], 0.5) + (q[1] - q[0]).perp() * -0.18, q[1]]),
                    _ => (Shape::Line, q.clone()),
                };
                let (o, closed) = scene::draw_outline(shape, &pts, &l, 1.0);
                let o: Vec<Pos2> = o.into_iter().filter_map(at).collect();
                p.add(if closed { egui::Shape::closed_line(o, ink) } else { egui::Shape::line(o, ink) });
            }
            Drag::Poly(q) => {
                let mut o: Vec<Pos2> = q.iter().copied().filter_map(at).collect();
                o.iter().for_each(|c| { p.circle(*c, 4.5, Color32::WHITE, Line::new(2.0, accent)); });
                o.extend(hover);
                p.add(egui::Shape::line(o, ink));
            }
            Drag::Link(ids) => {
                let mut o: Vec<Pos2> = ids.iter().filter_map(|i| live.get(i)).filter_map(|l| at(l.pos)).collect();
                ids.iter().filter_map(|i| live.get(i)).for_each(|l| ring(l.pos, b.ground.sport.token() * 1.25, accent));
                o.extend(hover);
                p.add(egui::Shape::line(o, ink));
            }
            Drag::Box(a) => {
                if let Some(h) = p.ctx().input(|i| i.pointer.interact_pos()) {
                    let r = Rect::from_two_pos(*a, h);
                    p.rect(r, 0.0, accent.gamma_multiply(0.15), Line::new(1.0, accent), egui::StrokeKind::Inside);
                }
            }
            _ => {}
        }
    }

    /// Floating controls in the corner of the board.
    fn view_bar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let at = if ui::rtl() { rect.right_top() + vec2(-10.0, 10.0) } else { rect.left_top() + vec2(10.0, 10.0) };
        let pivot = if ui::rtl() { egui::Align2::RIGHT_TOP } else { egui::Align2::LEFT_TOP };
        let area = egui::Area::new(egui::Id::unique("view-bar")).fixed_pos(at).pivot(pivot).constrain(false).order(egui::Order::Middle);
        area.show(&ctx, |ui| {
            let p = ui::pal(ui);
            egui::Frame::new().fill(p.panel).corner_radius(7).inner_margin(4).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if self.b().ground.photo.is_none() {
                        for (on, s) in [(false, "2D"), (true, "3D")] {
                            if chip(ui, s, self.view3d == on).clicked() {
                                self.view3d = on;
                                self.eye = None;
                            }
                        }
                    }
                    if self.view3d {
                        ui.menu_button(t("cam.title"), |ui| {
                            ui::col(ui, |ui| {
                                for q in Preset::ALL {
                                    if ui.button(t(q.key())).clicked() {
                                        self.cam = Camera::preset(q, self.b());
                                        self.eye = None;
                                        ui.close();
                                    }
                                }
                                let who = self.sel.first().copied().filter(|i| self.b().object(*i).is_some_and(|o| matches!(o.kind, Kind::Player { .. })));
                                let r = ui.add_enabled(who.is_some(), egui::Button::new(t("cam.player")));
                                if r.on_disabled_hover_text(t("cam.player_hint")).clicked() {
                                    self.eye = who;
                                    ui.close();
                                }
                            });
                        });
                    }
                    if icon(ui, Icon::Fit, "ui.fit", false).clicked() {
                        self.eye = None;
                        self.fit();
                    }
                    if icon(ui, Icon::Present, if self.present { "ui.present_end" } else { "ui.present" }, self.present).clicked() {
                        let on = !self.present;
                        self.set_present(&ctx, on);
                    }
                    if self.present {
                        for (i, tool, tip) in [(Icon::Select, Tool::Select, "tool.select"), (Icon::Pen, Tool::Pen, "tool.pen")] {
                            if icon(ui, i, tip, self.tool == tool).clicked() {
                                self.set_tool(tool);
                            }
                        }
                        if self.b().animated && icon(ui, if self.playing { Icon::Pause } else { Icon::Play }, "ui.play", self.playing).clicked() {
                            self.toggle_play();
                        }
                        let n = self.project.boards.len();
                        if n > 1 {
                            if icon(ui, Icon::Prev, "ui.prev", false).clicked() {
                                self.show_board((self.board + n - 1) % n);
                            }
                            if icon(ui, Icon::Next, "ui.next", false).clicked() {
                                self.show_board((self.board + 1) % n);
                            }
                        }
                    }
                });
            });
        });
    }

    pub fn add_picture(&mut self, ctx: &egui::Context) {
        crate::files::open(Purpose::Picture, &self.tx, ctx);
    }
}
