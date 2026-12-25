//! Teams, sessions, library and tutorials.
use crate::app::{App, Favourite, Page};
use crate::export::ExportForm;
use crate::files::{self, Purpose};
use crate::paint::{Textures, c32, paint};
use crate::ui::{self, Icon, chip, col, edit, field, hint, icon, labelled, pal, para, pick, primary, raw, row, section, show, strong, t, wrap_row};
use eframe::egui::{self, Frame, Margin, Sense, vec2};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tactical_board_core::anim::Live;
use tactical_board_core::geom::pt;
use tactical_board_core::i18n::Lang;
use tactical_board_core::model::*;
use tactical_board_core::sports::Sport;

fn page<R>(root: &mut egui::Ui, dark: bool, max: f32, add: impl FnOnce(&mut egui::Ui) -> R) {
    let p = ui::palette(dark);
    egui::CentralPanel::default().frame(Frame::new().fill(p.panel).inner_margin(Margin::symmetric(24, 16))).show(root, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // Keep lines readable on wide windows by holding the column to a comfortable width.
            let w = (ui.available_width() - 10.0).min(max);
            let side = if ui::rtl() { ui.available_width() - 10.0 - w } else { 0.0 };
            ui.horizontal_top(|ui| {
                ui.add_space(side);
                ui.allocate_ui_with_layout(vec2(w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(w);
                    col(ui, add);
                });
            });
        });
    });
}

fn portrait(ui: &mut egui::Ui, tex: &Textures, key: Option<&String>, size: f32, tip: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let p = pal(ui);
    ui.painter().circle_filled(r.center(), size / 2.0, p.raised);
    match key {
        Some(k) => {
            let half = pt(size / 2.0, size / 2.0);
            let img = tactical_board_core::draw::Prim::Image { key: k.clone(), c: half, half, rot: 0.0, round: true, alpha: 1.0 };
            paint(ui.painter(), r.min, &[img], tex);
        }
        None => ui::paint_icon(ui.painter(), Icon::Plus, r.center(), size * 0.18, p.soft),
    }
    let name = t(tip);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    resp.on_hover_text(name)
}

impl App {
    pub fn teams_page(&mut self, root: &mut egui::Ui) {
        let dark = self.settings.dark;
        page(root, dark, 900.0, |ui| {
            let ctx = ui.ctx().clone();
            row(ui, |ui| {
                for i in 0..2 {
                    if chip(ui, &show(&self.project.teams[i].name), self.team == i).clicked() {
                        self.team = i;
                    }
                }
            });
            ui.add_space(6.0);
            let k = self.team;
            row(ui, |ui| {
                ui.set_min_height(64.0);
                let r = portrait(ui, &self.tex, self.project.teams[k].logo.as_ref(), 58.0, "team.logo");
                if r.clicked() {
                    files::open(Purpose::Logo(k), &self.tx, &ctx);
                }
                if r.secondary_clicked() {
                    self.project.teams[k].logo = None;
                }
                let tm = &mut self.project.teams[k];
                ui.allocate_ui_with_layout(vec2(300.0, 60.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(300.0);
                    edit(ui, &mut tm.name, 1, &t("ui.name"));
                    edit(ui, &mut tm.coach, 1, &t("team.coach"));
                });
                kit_preview(ui, &self.project, k, &self.tex);
            });
            ui.add_space(8.0);
            section(ui, "team.kit", true, |ui| {
                let tm = &mut self.project.teams[k];
                for (kit, key) in [(&mut tm.kit, "team.outfield"), (&mut tm.keeper_kit, "obj.keeper")] {
                    ui.push_id(key, |ui| {
                        row(ui, |ui| {
                            ui.set_min_height(30.0);
                            strong(ui, &raw(key));
                            for (c, tip) in [(&mut kit.shirt, "kit.shirt"), (&mut kit.trim, "kit.trim"), (&mut kit.shorts, "kit.shorts"), (&mut kit.socks, "kit.socks")] {
                                ui.label(t(tip));
                                ui::color(ui, c);
                            }
                            ui.scope(|ui| {
                                ui.set_max_width(130.0);
                                pick(ui, "pattern", &mut kit.pattern, &Pattern::ALL, |p| t(p.key()));
                            });
                        });
                    });
                }
            });
            section(ui, "team.favourites", true, |ui| {
                let mut load = None;
                let mut drop = None;
                wrap_row(ui, |ui| {
                    if ui.button(t("team.save_favourite")).clicked() {
                        let team = self.project.teams[k].clone();
                        let used: Vec<String> = team.logo.iter().cloned().chain(team.squad.iter().filter_map(|m| m.photo.clone())).collect();
                        let images = used.iter().filter_map(|k| Some((k.clone(), self.project.images.get(k)?.to_string()))).collect();
                        self.settings.favourites.retain(|f| f.team.name != team.name);
                        self.settings.favourites.push(Favourite { team, images });
                        self.say(t("msg.saved"), false);
                    }
                    for (i, f) in self.settings.favourites.iter().enumerate() {
                        let r = ui.button(show(&f.team.name)).on_hover_text(t("team.load_hint"));
                        if r.clicked() {
                            load = Some(i);
                        }
                        r.context_menu(|ui| {
                            if ui.button(t("ui.delete")).clicked() {
                                drop = Some(i);
                                ui.close();
                            }
                        });
                    }
                });
                if let Some(i) = load {
                    let mut f = self.settings.favourites[i].clone();
                    for (key, data) in f.images {
                        let n = (1..).map(|n| format!("img{n}")).find(|x| !self.project.images.contains_key(x)).unwrap();
                        self.project.images.insert(n.clone(), data.into());
                        let swap = |s: &mut Option<String>| {
                            if s.as_ref() == Some(&key) {
                                *s = Some(n.clone());
                            }
                        };
                        // New names carry a mark until every picture is moved, so none is renamed twice.
                        swap(&mut f.team.logo);
                        f.team.squad.iter_mut().for_each(|m| swap(&mut m.photo));
                    }
                    self.project.teams[k] = f.team;
                    self.refresh_names(k);
                }
                if let Some(i) = drop {
                    self.settings.favourites.remove(i);
                }
            });
            section(ui, "team.squad", true, |ui| self.squad(ui, k, &ctx));
        });
    }

    /// Players on the boards follow the names in the squad.
    fn refresh_names(&mut self, k: usize) {
        for o in self.project.boards.iter_mut().flat_map(|b| &mut b.objects) {
            if let Kind::Player { team, number, name, .. } = &mut o.kind
                && *team == k
                && let Some(m) = self.project.teams[k].squad.iter().find(|m| m.number == *number)
            {
                *name = m.name.clone();
            }
        }
    }

    fn squad(&mut self, ui: &mut egui::Ui, k: usize, ctx: &egui::Context) {
        let mut act: Option<(usize, u8)> = None;
        let mut renamed = false;
        for i in 0..self.project.teams[k].squad.len() {
            ui.push_id(i, |ui| {
                row(ui, |ui| {
                    ui.set_min_height(32.0);
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let m = &mut self.project.teams[k].squad[i];
                    let r = portrait(ui, &self.tex, m.photo.as_ref(), 28.0, "member.photo");
                    if r.clicked() {
                        act = Some((i, 1));
                    }
                    if r.secondary_clicked() {
                        m.photo = None;
                    }
                    ui.add(egui::DragValue::new(&mut m.number).range(0..=999)).on_hover_text(t("member.number"));
                    ui.scope(|ui| {
                        ui.set_max_width(170.0);
                        renamed |= edit(ui, &mut m.name, 1, &t("member.name")).changed();
                    });
                    ui.scope(|ui| {
                        ui.set_max_width(90.0);
                        edit(ui, &mut m.position, 1, &t("member.position"));
                    });
                    ui::color(ui, &mut m.skin).on_hover_text(t("member.skin"));
                    ui::color(ui, &mut m.hair_color).on_hover_text(t("member.hair_color"));
                    ui.scope(|ui| {
                        ui.set_max_width(100.0);
                        pick(ui, "hair", &mut m.hair, &Hair::ALL, |h| t(h.key()));
                    });
                    ui.add(egui::DragValue::new(&mut m.height).range(1.0..=2.3).speed(0.01).fixed_decimals(2).suffix(" m")).on_hover_text(t("member.height"));
                    ui.scope(|ui| {
                        ui.set_max_width((ui.available_width() - 40.0).max(60.0));
                        edit(ui, &mut m.notes, 1, &t("notes"));
                    });
                    if icon(ui, Icon::Trash, "ui.delete", false).clicked() {
                        act = Some((i, 2));
                    }
                });
            });
        }
        match act {
            Some((i, 1)) => files::open(Purpose::Member(k, i), &self.tx, ctx),
            Some((i, _)) => {
                self.project.teams[k].squad.remove(i);
            }
            None => {}
        }
        if ui.button(t("member.add")).clicked() {
            let s = &mut self.project.teams[k].squad;
            let number = (1..999).find(|n| s.iter().all(|m| m.number != *n)).unwrap_or(1);
            s.push(Member { number, ..Default::default() });
        }
        ui.add_space(6.0);
        hint(ui, "member.paste_hint");
        edit(ui, &mut self.paste_names, 3, "7 Sam Rivera, LW");
        if ui.button(t("member.paste")).clicked() && !self.paste_names.trim().is_empty() {
            let list = parse_names(&self.paste_names);
            let s = &mut self.project.teams[k].squad;
            for (n, name, pos) in list {
                let number = n.unwrap_or_else(|| s.iter().find(|m| m.name.is_empty()).map_or(s.len() as u16 + 1, |m| m.number));
                match s.iter_mut().find(|m| m.number == number) {
                    Some(m) => (m.name, m.position) = (name, pos),
                    None => s.push(Member { number, name, position: pos, ..Default::default() }),
                }
            }
            s.sort_by_key(|m| m.number);
            self.paste_names.clear();
            renamed = true;
        }
        if renamed {
            self.refresh_names(k);
        }
    }

    pub fn sessions_page(&mut self, root: &mut egui::Ui) {
        let dark = self.settings.dark;
        page(root, dark, 860.0, |ui| {
            wrap_row(ui, |ui| {
                for i in 0..self.project.sessions.len() {
                    let s = &self.project.sessions[i];
                    let name = if s.title.is_empty() { raw("ui.untitled") } else { s.title.clone() };
                    if chip(ui, &show(&name), self.session == i).clicked() {
                        self.session = i;
                    }
                }
                if ui.button(t("session.new")).clicked() {
                    self.project.sessions.push(Session { title: raw("session.title"), ..Default::default() });
                    self.session = self.project.sessions.len() - 1;
                }
            });
            ui.add_space(6.0);
            if self.project.sessions.is_empty() {
                hint(ui, "session.empty");
                return;
            }
            let i = self.session;
            let mut act = 0;
            row(ui, |ui| {
                if primary(ui, &t("session.print")).clicked() {
                    act = 1;
                }
                if ui.button(t("ui.duplicate")).clicked() {
                    act = 2;
                }
                if ui.button(t("ui.delete")).clicked() {
                    act = 3;
                }
            });
            match act {
                1 => self.dialog = crate::app::Dialog::Export(ExportForm::session(self)),
                2 => {
                    let mut s = self.project.sessions[i].clone();
                    s.title += " 2";
                    self.project.sessions.insert(i + 1, s);
                    self.session = i + 1;
                    return;
                }
                3 => {
                    self.project.sessions.remove(i);
                    self.session = i.saturating_sub(1);
                    return;
                }
                _ => {}
            }
            let boards: Vec<(Id, String)> = self.project.boards.iter().map(|b| (b.id, b.name.clone())).collect();
            let mut jump = None;
            let s = &mut self.project.sessions[i];
            labelled(ui, "session.title", &mut s.title, 1);
            row(ui, |ui| {
                for (v, key, w) in [(&mut s.date, "session.date", 120.0), (&mut s.time, "session.time", 80.0), (&mut s.place, "session.place", 200.0)] {
                    ui.scope(|ui| {
                        ui.set_max_width(w);
                        edit(ui, v, 1, &t(key));
                    });
                }
                ui.label(t("session.players"));
                ui.add(egui::DragValue::new(&mut s.players).range(0..=200));
            });
            labelled(ui, "session.objective", &mut s.objective, 2);
            ui.add_space(8.0);
            let total = s.minutes();
            row(ui, |ui| {
                ui::heading(ui, &raw("session.plan"));
                ui.label(format!("{total} {}", t("unit.min")));
            });
            // Proportional bar: see at a glance how the time is split.
            if total > 0 {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
                let p = pal(ui);
                let mut x = 0.0;
                for (n, b) in s.blocks.iter().enumerate() {
                    let w = r.width() * b.minutes as f32 / total as f32;
                    let left = if ui::rtl() { r.right() - x - w } else { r.left() + x };
                    let q = egui::Rect::from_min_size(egui::pos2(left, r.top()), vec2((w - 2.0).max(1.0), 14.0));
                    ui.painter().rect_filled(q, 3.0, p.accent.gamma_multiply([1.0, 0.7, 0.45][n % 3]));
                    x += w;
                }
            }
            let mut mv: Option<(usize, i32)> = None;
            for n in 0..s.blocks.len() {
                let b = &mut s.blocks[n];
                let p = pal(ui);
                ui.push_id(n, |ui| {
                    Frame::new().stroke(egui::Stroke::new(1.0, p.line)).corner_radius(6).inner_margin(12).show(ui, |ui| {
                        col(ui, |ui| {
                            row(ui, |ui| {
                                ui.label(egui::RichText::new((n + 1).to_string()).font(egui::FontId::new(20.0, ui::cond())).color(p.accent));
                                ui.scope(|ui| {
                                    ui.set_max_width((ui.available_width() - 230.0).max(120.0));
                                    edit(ui, &mut b.title, 1, &t("block.title"));
                                });
                                ui.add(egui::DragValue::new(&mut b.minutes).range(0..=300).suffix(format!(" {}", t("unit.min"))));
                                for (i, key, d) in [(Icon::Up, "ui.up", -1), (Icon::Down, "ui.down", 1), (Icon::Trash, "ui.delete", 0)] {
                                    if icon(ui, i, key, false).clicked() {
                                        mv = Some((n, d));
                                    }
                                }
                            });
                            field(ui, "block.board", |ui| {
                                let cur = boards.iter().find(|x| Some(x.0) == b.board).map_or(t("ui.none"), |x| show(&x.1));
                                egui::ComboBox::from_id_salt("board").selected_text(cur).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut b.board, None, t("ui.none"));
                                    for (id, name) in &boards {
                                        ui.selectable_value(&mut b.board, Some(*id), show(name));
                                    }
                                });
                                if let Some(id) = b.board && ui.button(t("block.open_board")).clicked() {
                                    jump = Some(id);
                                }
                            });
                            labelled(ui, "block.description", &mut b.description, 2);
                            labelled(ui, "block.points", &mut b.points, 2);
                            labelled(ui, "block.equipment", &mut b.equipment, 1);
                        });
                    });
                });
            }
            if let Some((n, d)) = mv {
                let to = n as i32 + d;
                if d == 0 {
                    s.blocks.remove(n);
                } else if to >= 0 && (to as usize) < s.blocks.len() {
                    s.blocks.swap(n, to as usize);
                }
            }
            if ui.button(t("block.add")).clicked() {
                s.blocks.push(Block { minutes: 15, ..Default::default() });
            }
            labelled(ui, "notes", &mut s.notes, 3);
            if let Some(id) = jump
                && let Some(n) = self.project.boards.iter().position(|b| b.id == id)
            {
                self.page = Page::Board;
                self.show_board(n);
            }
            ui.add_space(8.0);
            section(ui, "session.match", false, |ui| {
                let g = &mut self.project.game;
                labelled(ui, "session.competition", &mut g.competition, 1);
                labelled(ui, "session.date", &mut g.date, 1);
                field(ui, "session.score", |ui| {
                    ui.add(egui::DragValue::new(&mut g.score.0));
                    ui.label("–");
                    ui.add(egui::DragValue::new(&mut g.score.1));
                });
                labelled(ui, "notes", &mut g.notes, 2);
                hint(ui, "session.match_hint");
            });
        });
    }

    pub fn library_page(&mut self, root: &mut egui::Ui) {
        let dark = self.settings.dark;
        page(root, dark, 820.0, |ui| {
            ui::heading(ui, &raw("ui.library"));
            hint(ui, "lib.text");
            if cfg!(target_arch = "wasm32") {
                hint(ui, "lib.web");
                return;
            }
            #[cfg(not(target_arch = "wasm32"))]
            self.library_body(ui);
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn library_body(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut drop = None;
        for (i, f) in self.settings.library.iter().enumerate() {
            row(ui, |ui| {
                if icon(ui, Icon::Trash, "lib.forget", false).clicked() {
                    drop = Some(i);
                }
                ui.label(f.display().to_string());
            });
        }
        if let Some(i) = drop {
            self.settings.library.remove(i);
            self.library.stale = true;
        }
        row(ui, |ui| {
            if primary(ui, &t("lib.add")).clicked()
                && let Some(f) = rfd::FileDialog::new().pick_folder()
                && !self.settings.library.contains(&f)
            {
                self.settings.library.push(f);
                self.library.stale = true;
            }
            if ui.button(t("lib.refresh")).clicked() {
                self.library.stale = true;
            }
            if let Some(f) = self.settings.library.first().cloned()
                && ui.button(t("lib.copy_here")).on_hover_text(f.display().to_string()).clicked()
            {
                let base = files::file_name(&self.project.name);
                let path = (1..).map(|n| f.join(if n == 1 { format!("{base}.{FILE_EXT}") } else { format!("{base} {n}.{FILE_EXT}") })).find(|p| !p.exists()).unwrap();
                match files::write(&path, self.project.to_json().as_bytes()) {
                    Ok(()) => {
                        self.library.stale = true;
                        self.say(t("msg.saved"), false);
                    }
                    Err(e) => self.say(ui::t1("msg.failed", e), true),
                }
            }
        });
        if std::mem::take(&mut self.library.stale) {
            self.library.scan(self.settings.library.clone(), &ctx);
        }
        ui.add_space(8.0);
        labelled(ui, "lib.search", &mut self.library.query, 1);
        labelled(ui, "lib.tags", &mut self.project.tags, 1);
        let list = self.library.list.lock().map(|l| l.clone()).unwrap_or_default();
        let q = self.library.query.to_lowercase();
        let hits: Vec<&Entry> = list.iter().filter(|e| q.split_whitespace().all(|w| e.text.contains(w) || t(e.sport.key()).to_lowercase().contains(w))).collect();
        if hits.is_empty() {
            hint(ui, if self.settings.library.is_empty() { "lib.empty" } else { "lib.none" });
        }
        let mut open = None;
        for e in hits.iter().take(300) {
            let p = pal(ui);
            let r = Frame::new().stroke(egui::Stroke::new(1.0, p.line)).corner_radius(6).inner_margin(10).show(ui, |ui| {
                row(ui, |ui| {
                    strong(ui, &e.name);
                    ui.label(egui::RichText::new(format!("{}  ·  {} {}", t(e.sport.key()), e.boards, t("ui.boards"))).size(13.0).color(p.soft));
                    if !e.tags.is_empty() {
                        ui.label(egui::RichText::new(show(&e.tags)).size(13.0).color(p.accent));
                    }
                });
            });
            let r = r.response.interact(Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(e.path.display().to_string());
            if r.clicked() {
                open = Some(e.path.clone());
            }
        }
        if let Some(p) = open {
            self.open_path(p, &ctx);
        }
    }

    pub fn learn_page(&mut self, root: &mut egui::Ui) {
        let dark = self.settings.dark;
        page(root, dark, 760.0, |ui| {
            let ctx = ui.ctx().clone();
            ui::heading(ui, &raw("tut.title"));
            hint(ui, "tut.intro");
            wrap_row(ui, |ui| {
                for l in Lang::ALL {
                    if chip(ui, &show(l.name()), ui::lang() == l).clicked() {
                        ui::set_lang(l);
                        self.settings.lang = Some(l);
                    }
                }
            });
            ui.add_space(8.0);
            let p = pal(ui);
            const LESSONS: [&str; 8] = ["tut.1", "tut.2", "tut.3", "tut.4", "tut.5", "tut.6", "tut.7", "tut.8"];
            for (i, key) in LESSONS.iter().enumerate() {
                let on = self.lesson == i;
                let title = format!("{}. {}", i + 1, raw(key));
                let r = row(ui, |ui| {
                    ui.add(egui::Button::new(egui::RichText::new(show(&title)).font(egui::FontId::new(16.0, ui::bold())).color(if on { p.accent } else { p.ink })).fill(p.panel))
                });
                if r.clicked() {
                    self.lesson = if on { usize::MAX } else { i };
                }
                if on {
                    for (n, step) in raw(&format!("{key}.steps")).lines().enumerate() {
                        para(ui, &format!("{}. {step}", n + 1), 14.5, p.ink);
                    }
                    ui.add_space(6.0);
                }
            }
            ui.add_space(8.0);
            row(ui, |ui| {
                if primary(ui, &t("tut.start")).clicked() {
                    self.page = Page::Board;
                }
                if ui.button(t("help.docs")).clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(ui::guide_url()));
                }
            });
            ui.add_space(12.0);
            section(ui, "help.keys", false, |ui| {
                for (k, key) in [
                    ("V", "tool.select"), ("P / O", "obj.player"), ("B", "tool.ball"), ("I", "tool.item"), ("L", "tool.line"), ("C", "tool.curve"),
                    ("F", "tool.pen"), ("R", "tool.rect"), ("E", "tool.ellipse"), ("G", "tool.polygon"), ("K", "tool.link"), ("T", "tool.text"),
                    ("3", "ui.scene3d"), ("Space", "ui.play"), ("PgUp / PgDn", "frame.move"), ("F5", "ui.present"), ("Ctrl D", "ui.duplicate"),
                    ("Ctrl Z / Y", "ui.undo"), ("Ctrl E", "ui.export"), ("Shift", "help.shift"),
                ] {
                    row(ui, |ui| {
                        ui.label(egui::RichText::new(k).font(egui::FontId::new(14.0, ui::bold())));
                        ui.label(egui::RichText::new(t(key)).color(p.soft));
                    });
                }
            });
        });
    }
}

fn kit_preview(ui: &mut egui::Ui, p: &Project, team: usize, tex: &Textures) {
    use tactical_board_core::{scene, view::{Camera, View}};
    let (r, _) = ui.allocate_exact_size(vec2(170.0, 96.0), Sense::hover());
    let mut b = Board::new(1, "", Sport::Futsal, false);
    b.ground.show_goals = false;
    let mut live = std::collections::BTreeMap::new();
    let number = p.teams[team].squad.first().map_or(1, |m| m.number);
    for (i, keeper) in [false, false, true].into_iter().enumerate() {
        let kind = Kind::Player { team, number, name: String::new(), keeper, bib: None, badges: vec![] };
        let id = b.add(kind, pt(i as f32 * 1.3 - 1.3, 0.0), 0.0, 0);
        let rot = if i == 1 { -std::f32::consts::FRAC_PI_2 } else { std::f32::consts::FRAC_PI_2 };
        live.insert(id, Live { pos: pt(i as f32 * 1.3 - 1.3, 0.0), rot, z: 0.0, alpha: 1.0, action: Action::Auto, phase: 0.0, gait: 0.0, speed: 0.0, trail: vec![] });
    }
    let cam = Camera { target: pt(0.0, -6.5), yaw: 0.0, pitch: 0.16, dist: 11.0, fov: 0.55 };
    let v = View::camera(&cam, r.width(), r.height());
    ui.painter().rect_filled(r, 6.0, c32(Color::rgb(70, 128, 88)));
    paint(&ui.painter_at(r), r.min, &scene::objects(p, &b, &live, &v, &Default::default()), tex);
}

/// Lines such as `10 Ana Ruiz, MF`; number and position are optional.
fn parse_names(s: &str) -> Vec<(Option<u16>, String, String)> {
    s.lines()
        .filter(|l| !l.trim().is_empty())
        .take(200)
        .map(|l| {
            let l = l.trim();
            let digits: String = l.chars().take_while(|c| c.is_ascii_digit()).collect();
            let rest = l[digits.len()..].trim_start_matches(['.', ')', '-', ';', ',', '\t', ' ']);
            let (name, pos) = rest.split_once([',', ';', '\t']).unwrap_or((rest, ""));
            (digits.parse().ok(), name.trim().into(), pos.trim().into())
        })
        .collect()
}

#[derive(Clone)]
pub struct Entry {
    path: PathBuf,
    name: String,
    sport: Sport,
    tags: String,
    boards: usize,
    text: String,
}

#[derive(Clone)]
pub struct Library {
    pub query: String,
    pub stale: bool,
    list: Arc<Mutex<Vec<Entry>>>,
}
impl Default for Library {
    fn default() -> Self {
        Library { query: String::new(), stale: true, list: Default::default() }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Library {
    fn scan(&self, folders: Vec<PathBuf>, ctx: &egui::Context) {
        let (list, ctx) = (self.list.clone(), ctx.clone());
        std::thread::spawn(move || {
            let found = find_projects(folders);
            if let Ok(mut l) = list.lock() {
                *l = found;
            }
            ctx.request_repaint();
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn find_projects(folders: Vec<PathBuf>) -> Vec<Entry> {
    let mut found = vec![];
    let mut todo: Vec<(PathBuf, u8)> = folders.into_iter().map(|f| (f, 0)).collect();
    while let Some((dir, depth)) = todo.pop() {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = e.path();
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() {
                if depth < 6 {
                    todo.push((path, depth + 1));
                }
            } else if path.extension().is_some_and(|x| x == FILE_EXT)
                && found.len() < 2000
                && let Some(p) = std::fs::read_to_string(&path).ok().and_then(|s| Project::from_json(&s).ok())
            {
                let file = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let names: String = p.boards.iter().map(|b| format!(" {}", b.name)).collect();
                found.push(Entry {
                    text: format!("{file} {} {}{names}", p.name, p.tags).to_lowercase(),
                    name: if p.name.is_empty() { file } else { p.name },
                    sport: p.sport,
                    tags: p.tags,
                    boards: p.boards.len(),
                    path,
                });
            }
        }
    }
    found.sort_by_key(|a| a.name.to_lowercase());
    found
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn pasted_squads_are_understood() {
        let l = parse_names("10 Ana Ruiz, MF\n\n7. Omar\nلينا;GK\n");
        assert_eq!(l, [
            (Some(10), "Ana Ruiz".into(), "MF".into()),
            (Some(7), "Omar".into(), String::new()),
            (None, "لينا".into(), "GK".into()),
        ]);
    }

    #[test]
    fn library_finds_projects_in_subfolders_and_skips_broken_ones() {
        let d = std::env::temp_dir().join(format!("tb-lib-{}", std::process::id()));
        std::fs::create_dir_all(d.join("u15")).unwrap();
        let p = tactical_board_core::samples::demo(Sport::Handball, |k| k.into());
        std::fs::write(d.join("u15").join("a.tboard"), p.to_json()).unwrap();
        std::fs::write(d.join("broken.tboard"), "{").unwrap();
        let l = find_projects(vec![d.clone(), d.join("missing")]);
        assert_eq!((l.len(), l[0].boards, l[0].sport), (1, 3, Sport::Handball));
        std::fs::remove_dir_all(d).unwrap();
    }
}
