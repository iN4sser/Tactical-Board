//! Side panels of the board page: tools, board list, properties and timeline.
use crate::app::{App, Tool};
use crate::files::{self, Purpose};
use crate::paint::paint;
use crate::ui::{self, Icon, chip, col, edit, field, hint, icon, icon_sized, pal, pick, row, section, segments, show, swatches, t, wrap_row};
use eframe::egui::{self, Frame, Margin, Sense, Stroke as Line, vec2};
use tactical_board_core::anim;
use tactical_board_core::geom::{Pt, pt};
use tactical_board_core::model::*;
use tactical_board_core::scene::{self, Opts};
use tactical_board_core::sports::Sport;
use tactical_board_core::view::View;

fn num(ui: &mut egui::Ui, v: &mut f32, range: std::ops::RangeInclusive<f32>, speed: f32, unit: &str) -> egui::Response {
    ui.add(egui::DragValue::new(v).range(range).speed(speed).max_decimals(1).suffix(unit.to_string()))
}

impl App {
    pub fn board_page(&mut self, root: &mut egui::Ui) {
        let p = ui::palette(self.settings.dark);
        let side = |l: bool, id: &'static str| if l != ui::rtl() { egui::Panel::left(id) } else { egui::Panel::right(id) };
        let fr = |m: Margin| Frame::new().fill(p.panel).inner_margin(m);
        side(true, "tools").frame(fr(Margin::symmetric(5, 6))).exact_size(44.0).resizable(false).show(root, |ui| {
            egui::ScrollArea::vertical().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| self.tool_rail(ui));
        });
        side(true, "boards").frame(fr(Margin::symmetric(8, 8))).default_size(150.0).size_range(120.0..=260.0).show(root, |ui| self.board_list(ui));
        side(false, "props").frame(fr(Margin::symmetric(12, 8))).default_size(270.0).size_range(240.0..=380.0).show(root, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 4.0);
                col(ui, |ui| self.properties(ui));
            });
        });
        if self.b().animated {
            egui::Panel::bottom("time").frame(fr(Margin::symmetric(10, 8))).resizable(false).show(root, |ui| self.timeline(ui));
        }
        egui::CentralPanel::default().frame(Frame::new().fill(p.back)).show(root, |ui| self.board_view(ui));
    }

    fn tool_rail(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 3.0;
        let item = if let Tool::Item(i) = self.tool { i } else { Item::Cone };
        let tools = [
            (Icon::Select, Tool::Select, "tool.select"),
            (Icon::Player, Tool::Player(0), "tool.home"),
            (Icon::Player, Tool::Player(1), "tool.away"),
            (Icon::Ball, Tool::Ball, "tool.ball"),
            (Icon::Item, Tool::Item(item), "tool.item"),
            (Icon::Line, Tool::Line, "tool.line"),
            (Icon::Curve, Tool::Curve, "tool.curve"),
            (Icon::Pen, Tool::Pen, "tool.pen"),
            (Icon::Rect, Tool::Rect, "tool.rect"),
            (Icon::Ellipse, Tool::Ellipse, "tool.ellipse"),
            (Icon::Polygon, Tool::Polygon, "tool.polygon"),
            (Icon::Link, Tool::Link, "tool.link"),
            (Icon::Text, Tool::Text, "tool.text"),
        ];
        for (i, tool, tip) in tools {
            let on = self.tool == tool;
            let r = icon_sized(ui, i, tip, on, vec2(34.0, 33.0), 8.5);
            if let Tool::Player(n) = tool {
                // The two player tools carry their team colours.
                let k = self.project.teams[n].kit;
                ui::paint_icon(ui.painter(), i, r.rect.center(), 8.5, crate::paint::c32(k.shirt));
            }
            if r.clicked() {
                self.set_tool(tool);
            }
        }
        if icon_sized(ui, Icon::Picture, "tool.picture", false, vec2(34.0, 33.0), 8.5).clicked() {
            self.add_picture(ui.ctx());
        }
    }

    fn board_list(&mut self, ui: &mut egui::Ui) {
        col(ui, |ui| {
            let mut new = None;
            ui.spacing_mut().item_spacing.y = 5.0;
            for (key, animated) in [("ui.add_static", false), ("ui.add_animated", true)] {
                let b = egui::Button::new(t(key)).min_size(vec2(ui.available_width(), 26.0));
                if ui.add(b).clicked() {
                    new = Some(animated);
                }
            }
            if let Some(animated) = new {
                let id = self.project.next_board_id();
                let mut b = Board::new(id, &format!("{} {id}", ui::raw("ui.board")), self.b().ground.sport, animated);
                b.ground = Ground { photo: None, ..self.b().ground.clone() };
                if self.b().ground.photo.is_some() {
                    b.ground = Ground::new(b.ground.sport);
                }
                b.look = self.b().look.clone();
                self.project.boards.push(b);
                self.show_board(self.project.boards.len() - 1);
            }
            ui.add_space(4.0);
            let mut act: Option<(usize, u8)> = None;
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let w = ui.available_width() - 6.0;
                for i in 0..self.project.boards.len() {
                    let b = &self.project.boards[i];
                    let size = vec2(w, w * 0.62);
                    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
                    let p = pal(ui);
                    if ui.is_rect_visible(rect) {
                        let painter = ui.painter_at(rect);
                        let v = View::flat(b, rect.width(), rect.height(), 1.0, pt(0.0, 0.0));
                        paint(&painter, rect.min, &scene::ground(b, &v), &self.tex);
                        let live = anim::still(b, 0);
                        paint(&painter, rect.min, &scene::objects(&self.project, b, &live, &v, &Opts::default()), &self.tex);
                        let on = i == self.board;
                        let line = if on { Line::new(3.0, p.accent) } else { Line::new(1.0, p.line) };
                        ui.painter().rect_stroke(rect, 3.0, line, egui::StrokeKind::Outside);
                        if b.animated {
                            let c = rect.right_bottom() - vec2(13.0, 13.0);
                            painter.circle_filled(c, 9.0, egui::Color32::from_black_alpha(170));
                            ui::paint_icon(&painter, Icon::Play, c, 4.5, egui::Color32::WHITE);
                        }
                    }
                    let name = b.name.clone();
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                    if r.clicked() {
                        act = Some((i, 0));
                    }
                    r.context_menu(|ui| {
                        col(ui, |ui| {
                            for (k, key) in [(1, "ui.duplicate"), (2, "ui.up"), (3, "ui.down"), (4, "ui.delete")] {
                                if ui.button(t(key)).clicked() {
                                    act = Some((i, k));
                                    ui.close();
                                }
                            }
                        });
                    });
                    let shown: String = name.chars().take(26).collect();
                    ui.add(egui::Label::new(egui::RichText::new(show(&shown)).size(13.0)).truncate());
                    ui.add_space(3.0);
                }
            });
            match act {
                Some((i, 0)) => self.show_board(i),
                Some((i, 1)) => self.duplicate_board(i),
                Some((i, 2)) if i > 0 => {
                    self.project.boards.swap(i, i - 1);
                    self.show_board(i - 1);
                }
                Some((i, 3)) if i + 1 < self.project.boards.len() => {
                    self.project.boards.swap(i, i + 1);
                    self.show_board(i + 1);
                }
                Some((i, 4)) => self.delete_board(i),
                _ => {}
            }
        });
    }

    fn duplicate_board(&mut self, i: usize) {
        let mut b = self.project.boards[i].clone();
        b.id = self.project.next_board_id();
        b.name = format!("{} 2", b.name);
        self.project.boards.insert(i + 1, b);
        self.show_board(i + 1);
    }
    fn delete_board(&mut self, i: usize) {
        let id = self.project.boards.remove(i).id;
        for b in self.project.sessions.iter_mut().flat_map(|s| &mut s.blocks) {
            if b.board == Some(id) {
                b.board = None;
            }
        }
        if self.project.boards.is_empty() {
            let b = Board::new(1, &ui::raw("ui.board"), self.project.sport, false);
            self.project.boards.push(b);
        }
        self.show_board(i.saturating_sub(1));
        self.say(t("msg.board_deleted"), false);
    }

    fn properties(&mut self, ui: &mut egui::Ui) {
        if self.tool != Tool::Select {
            self.tool_options(ui);
        } else if self.sel.is_empty() {
            self.board_options(ui);
        } else {
            self.object_options(ui);
        }
    }

    fn tool_options(&mut self, ui: &mut egui::Ui) {
        let key = match self.tool {
            Tool::Player(0) => "tool.home",
            Tool::Player(_) => "tool.away",
            Tool::Ball => "tool.ball",
            Tool::Item(_) => "tool.item",
            Tool::Line => "tool.line",
            Tool::Curve => "tool.curve",
            Tool::Pen => "tool.pen",
            Tool::Polygon => "tool.polygon",
            Tool::Rect => "tool.rect",
            Tool::Ellipse => "tool.ellipse",
            Tool::Text => "tool.text",
            Tool::Link => "tool.link",
            Tool::Select => "tool.select",
        };
        ui::heading(ui, &ui::raw(key));
        hint(ui, match self.tool {
            Tool::Player(_) => "help.player",
            Tool::Ball => "help.ball",
            Tool::Item(_) => "help.item",
            Tool::Polygon => "help.polygon",
            Tool::Link => "help.link",
            Tool::Text => "help.text",
            Tool::Pen => "help.pen",
            _ => "help.draw",
        });
        ui.add_space(4.0);
        if let Tool::Item(cur) = self.tool {
            wrap_row(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for i in Item::ALL {
                    if chip(ui, &t(i.key()), i == cur).clicked() {
                        self.tool = Tool::Item(i);
                    }
                }
            });
            ui.add_space(4.0);
            swatches(ui, &mut self.item_color);
        }
        if let Tool::Player(team) = self.tool {
            self.formation_buttons(ui, team);
        }
        if self.tool.draws() {
            stroke_options(ui, &mut self.ink, !matches!(self.tool, Tool::Polygon | Tool::Rect | Tool::Ellipse));
        }
        ui.add_space(6.0);
        ui::check(ui, &mut self.settings.snap, t("ui.snap"));
    }

    fn formation_buttons(&mut self, ui: &mut egui::Ui, team: usize) {
        let c = pal(ui).soft;
        ui.label(egui::RichText::new(t("ui.formation")).size(13.0).color(c));
        let forms = self.b().ground.sport.formations();
        let mut hit = None;
        wrap_row(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for (i, f) in forms.iter().enumerate() {
                if chip(ui, f.name, false).clicked() {
                    hit = Some(i);
                }
            }
        });
        if let Some(i) = hit {
            let mut b = self.b().clone();
            self.project.apply_formation(&mut b, self.frame, team, i);
            *self.bm() = b;
        }
    }

    fn board_options(&mut self, ui: &mut egui::Ui) {
        let (ctx, tx) = (ui.ctx().clone(), self.tx.clone());
        edit(ui, &mut self.bm().name, 1, &t("ui.name"));
        if !self.b().animated && ui.button(t("ui.make_animated")).clicked() {
            self.bm().animated = true;
            let n = self.bm().add_frame(0);
            self.go_frame(n);
        }
        section(ui, "ui.pitch", true, |ui| {
            let mut sport = self.b().ground.sport;
            field(ui, "ui.sport", |ui| {
                pick(ui, "sport", &mut sport, &Sport::ALL, |s| t(s.key()));
            });
            if sport != self.b().ground.sport {
                self.change_sport(sport);
            }
            let g = &mut self.bm().ground;
            if g.photo.is_none() {
                field(ui, "ui.area", |ui| {
                    pick(ui, "area", &mut g.area, &Area::ALL, |a| t(a.key()));
                });
                field(ui, "ui.size", |ui| {
                    num(ui, &mut g.length, 3.0..=200.0, 0.2, " m");
                    num(ui, &mut g.width, 3.0..=200.0, 0.2, " m");
                });
                field(ui, "ui.surface", |ui| {
                    pick(ui, "mow", &mut g.mowing, &Mowing::ALL, |a| t(a.key()));
                });
                field(ui, "ui.colors", |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (c, tip) in [(&mut g.grass, "ui.surface"), (&mut g.grass2, "ui.stripe"), (&mut g.lines, "ui.lines"), (&mut g.border, "ui.border")] {
                        ui::color(ui, c).on_hover_text(t(tip));
                    }
                });
                wrap_row(ui, |ui| {
                    ui::check(ui, &mut g.show_lines, t("ui.lines"));
                    ui::check(ui, &mut g.show_goals, t("ui.goals"));
                });
                field(ui, "ui.grid", |ui| {
                    ui.add(egui::DragValue::new(&mut g.grid.0).range(0..=20));
                    ui.label("×");
                    ui.add(egui::DragValue::new(&mut g.grid.1).range(0..=20));
                });
            }
            ui::check(ui, &mut g.portrait, t("ui.portrait"));
            wrap_row(ui, |ui| {
                if g.photo.is_none() {
                    if ui.button(t("ui.photo_board")).on_hover_text(t("help.photo")).clicked() {
                        files::open(Purpose::Photo, &tx, &ctx);
                    }
                    if ui.button(t("ui.reset_pitch")).clicked() {
                        *g = Ground::new(g.sport);
                    }
                } else if ui.button(t("ui.photo_remove")).clicked() {
                    *g = Ground::new(g.sport);
                }
            });
        });
        section(ui, "ui.lineups", true, |ui| {
            for team in 0..2 {
                let k = self.project.teams[team].kit;
                let name = self.project.teams[team].name.clone();
                row(ui, |ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                    ui.painter().rect_filled(r, 3.0, crate::paint::c32(k.shirt));
                    ui::strong(ui, &name);
                });
                ui.push_id(team, |ui| col(ui, |ui| self.formation_buttons(ui, team)));
            }
        });
        section(ui, "ui.look", false, |ui| {
            let l = &mut self.bm().look;
            segments(ui, &mut l.token, &Token::ALL.map(|a| (a, t(a.key()))));
            field(ui, "ui.size", |ui| {
                ui.add(egui::Slider::new(&mut l.token_scale, 0.5..=2.5).show_value(false));
            });
            for (v, key) in [
                (&mut l.numbers, "ui.numbers"),
                (&mut l.names, "ui.names"),
                (&mut l.facing, "ui.facing"),
                (&mut l.shadows, "ui.shadows"),
                (&mut l.runs, "ui.runs"),
                (&mut l.ease, "ui.ease"),
            ] {
                ui::check(ui, v, t(key));
            }
        });
        section(ui, "ui.effects", false, |ui| {
            ui::check(ui, &mut self.bm().look.voronoi, t("ui.voronoi"));
            hint(ui, "help.voronoi");
            hint(ui, "help.effects");
        });
        section(ui, "ui.scene3d", false, |ui| {
            let l = &mut self.bm().look;
            field(ui, "ui.venue", |ui| {
                pick(ui, "venue", &mut l.venue, &Venue::ALL, |a| t(a.key()));
            });
            ui::check(ui, &mut l.blocky, t("ui.blocky"));
        });
        section(ui, "notes", false, |ui| {
            edit(ui, &mut self.bm().notes, 5, "");
        });
    }

    fn change_sport(&mut self, sport: Sport) {
        let b = self.bm();
        let (kx, ky) = {
            let (l, w) = sport.default_size();
            (l / b.ground.length, w / b.ground.width)
        };
        let old = std::mem::replace(&mut b.ground, Ground::new(sport));
        (b.ground.area, b.ground.portrait) = (old.area, old.portrait);
        // Keep the idea of the board: positions keep their place relative to the pitch.
        let fit = |p: &mut Pt| *p = pt(p.x * kx, p.y * ky);
        for s in b.frames.iter_mut().flat_map(|f| f.states.values_mut()) {
            fit(&mut s.pos);
            s.via.iter_mut().for_each(fit);
        }
        for o in &mut b.objects {
            if let Kind::Draw { points, .. } = &mut o.kind {
                points.iter_mut().for_each(fit);
            }
        }
        self.fit();
    }

    fn object_options(&mut self, ui: &mut egui::Ui) {
        let ids = self.sel.clone();
        let n = ids.len();
        ui::heading(ui, &if n == 1 { ui::raw(kind_key(&self.b().object(ids[0]).expect("selected").kind)) } else { ui::raw("obj.many").replace("{}", &n.to_string()) });
        let mut act = 0;
        row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let locked = ids.iter().all(|i| self.b().object(*i).is_some_and(|o| o.locked));
            for (k, i, key, on) in [
                (1, Icon::Copy, "ui.duplicate", false),
                (2, Icon::Up, "ui.front", false),
                (3, Icon::Down, "ui.back", false),
                (4, if locked { Icon::Lock } else { Icon::Unlock }, if locked { "ui.unlock" } else { "ui.lock" }, locked),
                (5, Icon::Trash, "ui.delete", false),
            ] {
                if icon(ui, i, key, on).clicked() {
                    act = k;
                }
            }
            if act == 4 {
                for i in &ids {
                    self.bm().object_mut(*i).expect("selected").locked = !locked;
                }
            }
        });
        let f = self.frame;
        match act {
            1 => {
                let clip = self.b().copy(&ids, f);
                let s = self.b().ground.sport.token() * 1.5;
                self.sel = self.bm().paste(&clip, pt(s, s));
                return;
            }
            2 | 3 => {
                let b = self.bm();
                let (mut a, mut z): (Vec<_>, Vec<_>) = b.objects.drain(..).partition(|o| ids.contains(&o.id) == (act == 3));
                a.append(&mut z);
                b.objects = a;
            }
            5 => {
                self.delete_selection();
                return;
            }
            _ => {}
        }
        if n > 1 {
            section(ui, "ui.align", true, |ui| self.align_buttons(ui, &ids));
        }
        if n == 1 {
            self.single_options(ui, ids[0]);
        }
        let all_players = ids.iter().all(|i| self.b().object(*i).is_some_and(|o| matches!(o.kind, Kind::Player { .. })));
        if all_players {
            section(ui, "obj.bib", n > 1, |ui| {
                let first = match &self.b().object(ids[0]).expect("selected").kind {
                    Kind::Player { bib, .. } => *bib,
                    _ => None,
                };
                let mut on = first.is_some();
                let mut c = first.unwrap_or(Color::rgb(250, 214, 60));
                ui::check(ui, &mut on, t("obj.wear_bib"));
                if on {
                    swatches(ui, &mut c);
                }
                let new = on.then_some(c);
                if new != first {
                    for i in &ids {
                        if let Kind::Player { bib, .. } = &mut self.bm().object_mut(*i).expect("selected").kind {
                            *bib = new;
                        }
                    }
                }
            });
        }
        let still = ids.iter().any(|i| self.b().object(*i).is_some_and(|o| matches!(o.kind, Kind::Draw { .. } | Kind::Link { .. } | Kind::Text { .. })));
        if !still {
            section(ui, "ui.effects", true, |ui| {
                let o = self.b().object(ids[0]).expect("selected");
                let (mut hl, mut trail) = (o.highlight.is_some(), o.trail);
                let mut c = o.highlight.unwrap_or(Color::rgb(250, 214, 60));
                let before = (o.highlight, trail);
                ui::check(ui, &mut hl, t("obj.highlight"));
                if hl {
                    swatches(ui, &mut c);
                }
                if self.b().animated {
                    ui::check(ui, &mut trail, t("obj.trail"));
                }
                let new = (hl.then_some(c), trail);
                if new != before {
                    for i in &ids {
                        let o = self.bm().object_mut(*i).expect("selected");
                        (o.highlight, o.trail) = new;
                    }
                }
            });
        }
        section(ui, "obj.in_frame", self.b().animated, |ui| {
            let s = self.b().state(f, ids[0]);
            let mut vis = s.visible;
            if ui::check(ui, &mut vis, t("obj.visible")).changed() {
                for i in &ids {
                    self.bm().frames[f].states.get_mut(i).expect("selected").visible = vis;
                }
            }
            if all_players {
                let mut a = s.action;
                field(ui, "obj.action", |ui| {
                    pick(ui, "action", &mut a, &Action::ALL, |a| t(a.key()));
                });
                if a != s.action {
                    for i in &ids {
                        self.bm().frames[f].states.get_mut(i).expect("selected").action = a;
                    }
                }
            }
        });
    }

    fn align_buttons(&mut self, ui: &mut egui::Ui, ids: &[Id]) {
        let f = self.frame;
        let mut act = 0;
        wrap_row(ui, |ui| {
            for (k, key) in [(1, "ui.align_col"), (2, "ui.align_row"), (3, "ui.spread_x"), (4, "ui.spread_y")] {
                if ui.button(t(key)).clicked() {
                    act = k;
                }
            }
        });
        if act == 0 {
            return;
        }
        let ids: Vec<Id> = ids.iter().copied().filter(|i| self.b().object(*i).is_some_and(|o| !o.locked && !matches!(o.kind, Kind::Link { .. }))).collect();
        let mut at: Vec<(Id, Pt)> = ids.iter().map(|i| (*i, self.b().state(f, *i).pos)).collect();
        if at.len() < 2 {
            return;
        }
        let n = at.len() as f32;
        let mean = at.iter().fold(pt(0.0, 0.0), |a, q| a + q.1) * (1.0 / n);
        match act {
            1 => at.iter_mut().for_each(|q| q.1.x = mean.x),
            2 => at.iter_mut().for_each(|q| q.1.y = mean.y),
            _ => {
                let key = |p: &Pt| if act == 3 { p.x } else { p.y };
                at.sort_by(|a, b| key(&a.1).total_cmp(&key(&b.1)));
                let (a, z) = (key(&at[0].1), key(&at[at.len() - 1].1));
                for (i, q) in at.iter_mut().enumerate() {
                    let v = a + (z - a) * i as f32 / (n - 1.0);
                    if act == 3 { q.1.x = v } else { q.1.y = v }
                }
            }
        }
        for (i, p) in at {
            self.bm().frames[f].states.get_mut(&i).expect("selected").pos = p;
        }
    }

    fn single_options(&mut self, ui: &mut egui::Ui, id: Id) {
        let f = self.frame;
        let animated = self.b().animated;
        let (teams, bi) = (self.project.teams.clone(), self.board);
        let b = &mut self.project.boards[bi];
        let owner_name = b.state(f, id).owner.and_then(|o| b.object(o)).and_then(|o| match &o.kind {
            Kind::Player { number, team, .. } => Some(format!("{} {}", teams[*team].name, number)),
            _ => None,
        });
        let o = b.object_mut(id).expect("selected");
        let mut scale = o.scale;
        match &mut o.kind {
            Kind::Player { team, number, name, keeper, badges, .. } => {
                let names = [teams[0].name.clone(), teams[1].name.clone()];
                segments(ui, team, &[(0, show(&names[0])), (1, show(&names[1]))]);
                // Choosing from the squad fills in number and name together.
                let squad = &teams[*team].squad;
                field(ui, "obj.from_squad", |ui| {
                    egui::ComboBox::from_id_salt("squad").selected_text(number.to_string()).show_ui(ui, |ui| {
                        for m in squad {
                            if ui.selectable_label(m.number == *number, format!("{}  {}", m.number, show(&m.name))).clicked() {
                                *number = m.number;
                                *name = m.name.clone();
                            }
                        }
                    });
                });
                field(ui, "member.number", |ui| {
                    ui.add(egui::DragValue::new(number).range(0..=999));
                });
                ui::labelled(ui, "member.name", name, 1);
                ui::check(ui, keeper, t("obj.keeper"));
                let c = pal(ui).soft;
                ui.label(egui::RichText::new(t("obj.badges")).size(13.0).color(c));
                wrap_row(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
                    for q in Badge::ALL {
                        let count = badges.iter().filter(|b| **b == q).count();
                        let (rect, r) = ui.allocate_exact_size(vec2(27.0, 27.0), Sense::click());
                        let p = pal(ui);
                        ui.painter().rect_filled(rect, 4.0, if count > 0 { p.accent.gamma_multiply(0.35) } else { p.raised });
                        let mut prims = vec![];
                        scene::badge(&mut prims, q, pt(13.5, 13.5), 7.5, 1.0);
                        paint(ui.painter(), rect.min, &prims, &self.tex);
                        let label = t(q.key());
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                        // Goals and assists can be repeated; other badges are on or off.
                        let many = matches!(q, Badge::Goal | Badge::Assist | Badge::Yellow);
                        if r.clicked() {
                            if count == 0 || (many && count < 5) { badges.push(q) } else { badges.retain(|b| *b != q) }
                            badges.sort();
                        } else if r.secondary_clicked() {
                            badges.retain(|b| *b != q);
                        }
                        r.on_hover_text(label);
                    }
                });
            }
            Kind::Ball => match owner_name {
                Some(n) => ui::para(ui, &ui::raw("obj.owner").replace("{}", &n), 13.5, pal(ui).soft),
                None => hint(ui, "help.ball"),
            },
            Kind::Item { item, color } => {
                pick(ui, "item", item, &Item::ALL, |i| t(i.key()));
                swatches(ui, color);
            }
            Kind::Draw { shape, stroke, .. } => {
                let open = matches!(shape, Shape::Line | Shape::Curve);
                if open {
                    segments(ui, shape, &[(Shape::Line, t("obj.straight")), (Shape::Curve, t("obj.curved"))]);
                }
                stroke_options(ui, stroke, open);
            }
            Kind::Link { closed, stroke, .. } => {
                ui::check(ui, closed, t("obj.closed"));
                stroke_options(ui, stroke, !*closed);
            }
            Kind::Text { text, color, back } => {
                edit(ui, text, 3, "");
                swatches(ui, color);
                let mut on = back.is_some();
                ui::check(ui, &mut on, t("obj.background"));
                *back = on.then(|| back.unwrap_or(Color([14, 20, 26, 190])));
                if let Some(c) = back {
                    ui::color(ui, c);
                }
            }
            Kind::Picture { .. } => {}
        }
        if !matches!(o.kind, Kind::Link { .. }) {
            field(ui, "ui.size", |ui| {
                ui.add(egui::Slider::new(&mut scale, 0.3..=5.0).logarithmic(true).show_value(false));
            });
            o.scale = scale;
        }
        let ball = matches!(o.kind, Kind::Ball);
        if ball && animated && f > 0 {
            let s = b.frames[f].states.get_mut(&id).expect("selected");
            field(ui, "obj.loft", |ui| {
                num(ui, &mut s.loft, 0.0..=40.0, 0.1, " m");
            });
        }
    }

    fn timeline(&mut self, ui: &mut egui::Ui) {
        let (at, end) = anim::times(self.b());
        row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            if icon_sized(ui, if self.playing { Icon::Pause } else { Icon::Play }, if self.playing { "ui.pause" } else { "ui.play" }, true, vec2(38.0, 28.0), 7.5).clicked() {
                self.toggle_play();
            }
            if icon(ui, Icon::Loop, "ui.loop", self.looping).clicked() {
                self.looping = !self.looping;
            }
            pick_speed(ui, &mut self.speed);
            // Scrubber: drag to see any moment of the move.
            let now = if self.playing { self.time.min(end) } else { at[self.frame] };
            let (rect, r) = ui.allocate_exact_size(vec2((ui.available_width() - 96.0).max(60.0), 24.0), Sense::click_and_drag());
            let p = pal(ui);
            let track = rect.shrink2(vec2(8.0, 9.0));
            let x = |t: f32| {
                let k = if end > 0.0 { t / end } else { 0.0 };
                if ui::rtl() { track.right() - track.width() * k } else { track.left() + track.width() * k }
            };
            ui.painter().rect_filled(track, 3.0, p.raised);
            ui.painter().rect_filled(egui::Rect::from_x_y_ranges(egui::Rangef::new(x(0.0).min(x(now)), x(0.0).max(x(now))), track.y_range()), 3.0, p.accent);
            for (i, a) in at.iter().enumerate() {
                let on = !self.playing && i == self.frame;
                ui.painter().circle(egui::pos2(x(*a), track.center().y), if on { 7.0 } else { 5.0 }, if on { p.accent } else { p.panel }, Line::new(2.0, if on { p.panel } else { p.soft }));
            }
            if let Some(q) = r.interact_pointer_pos() {
                let k = ((q.x - track.left()) / track.width()).clamp(0.0, 1.0);
                let want = if ui::rtl() { 1.0 - k } else { k } * end;
                let near = (0..at.len()).min_by(|a, b| (at[*a] - want).abs().total_cmp(&(at[*b] - want).abs())).unwrap_or(0);
                if (x(at[near]) - q.x).abs() < 9.0 || r.clicked() {
                    self.go_frame(near);
                }
            }
            ui.label(egui::RichText::new(format!("{now:.1} / {end:.1} s")).size(13.0).color(p.soft));
        });
        ui.add_space(4.0);
        let mut act = 0;
        row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let w = (at.len() as f32 * 41.0).min((ui.available_width() - 620.0).max(120.0));
            let way = if ui::rtl() { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
            ui.allocate_ui_with_layout(vec2(w, 30.0), way, |ui| {
                egui::ScrollArea::horizontal().auto_shrink([false, true]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for i in 0..at.len() {
                        if chip(ui, &format!(" {} ", i + 1), i == self.frame && !self.playing).clicked() {
                            self.go_frame(i);
                        }
                    }
                });
            });
            if ui.button(t("frame.add")).on_hover_text(t("help.frame")).clicked() {
                act = 1;
            }
            if ui.add_enabled_ui(at.len() > 1, |ui| icon(ui, Icon::Trash, "frame.delete", false)).inner.clicked() {
                act = 2;
            }
            let f = self.frame;
            let fr = &mut self.bm().frames[f];
            let soft = pal(ui).soft;
            let small = |s: &str| egui::RichText::new(t(s)).size(13.0).color(soft);
            if f > 0 {
                ui.label(small("frame.move_time"));
                num(ui, &mut fr.travel, 0.1..=30.0, 0.05, " s").on_hover_text(t("frame.travel"));
            }
            ui.label(small("frame.wait_time"));
            num(ui, &mut fr.hold, 0.0..=30.0, 0.05, " s").on_hover_text(t("frame.hold"));
            edit(ui, &mut fr.caption, 1, &t("frame.caption"));
        });
        let f = self.frame;
        match act {
            1 => {
                let n = self.bm().add_frame(f);
                self.go_frame(n);
            }
            2 => {
                self.bm().frames.remove(f);
                self.go_frame(f.saturating_sub(1));
            }
            _ => {}
        }
    }
}

fn pick_speed(ui: &mut egui::Ui, v: &mut f32) {
    egui::ComboBox::from_id_salt("speed").width(58.0).selected_text(format!("{v}×")).show_ui(ui, |ui| {
        for s in [0.25, 0.5, 1.0, 1.5, 2.0] {
            ui.selectable_value(v, s, format!("{s}×"));
        }
    });
}

fn kind_key(k: &Kind) -> &'static str {
    match k {
        Kind::Player { .. } => "obj.player",
        Kind::Ball => "tool.ball",
        Kind::Item { item, .. } => item.key(),
        Kind::Draw { .. } => "obj.drawing",
        Kind::Text { .. } => "tool.text",
        Kind::Picture { .. } => "tool.picture",
        Kind::Link { .. } => "tool.link",
    }
}

fn stroke_options(ui: &mut egui::Ui, s: &mut Stroke, open: bool) {
    let before = s.color;
    swatches(ui, &mut s.color);
    if s.color != before && let Some(f) = &mut s.fill {
        *f = Color([s.color.0[0], s.color.0[1], s.color.0[2], f.0[3]]);
    }
    field(ui, "ui.width", |ui| {
        ui.add(egui::Slider::new(&mut s.width, 0.4..=4.0).show_value(false));
    });
    segments(ui, &mut s.dash, &Dash::ALL.map(|d| (d, t(d.key()))));
    if open {
        field(ui, "ui.tip_start", |ui| {
            pick(ui, "tip0", &mut s.start, &Tip::ALL, |a| t(a.key()));
        });
        field(ui, "ui.tip_end", |ui| {
            pick(ui, "tip1", &mut s.end, &Tip::ALL, |a| t(a.key()));
        });
    }
    let mut on = s.fill.is_some();
    row(ui, |ui| {
        ui::check(ui, &mut on, t("ui.fill"));
        if on != s.fill.is_some() {
            s.fill = on.then(|| s.color.alpha(0.2));
        }
        if let Some(f) = &mut s.fill {
            ui::color(ui, f);
        }
    });
}
