//! Application state, menus, keyboard shortcuts, saving and undo.
use crate::canvas::Drag;
use crate::export::{ExportForm, Job};
use crate::files::{self, Msg, Purpose};
use crate::paint::Textures;
use crate::ui::{self, Icon, chip, col, hint, icon, primary, raw, row, rtl, show, t, t1};
use eframe::egui::{self, Color32, Key, Modifiers, RichText, vec2};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use tactical_board_core::geom::{Pt, pt};
use tactical_board_core::i18n::Lang;
use tactical_board_core::model::*;
use tactical_board_core::release::REPO;
use tactical_board_core::samples;
use tactical_board_core::sports::Sport;
use tactical_board_core::view::{Camera, Preset};
use web_time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Board,
    Teams,
    Sessions,
    Library,
    Learn,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Select,
    Player(usize),
    Ball,
    Item(Item),
    Line,
    Curve,
    Pen,
    Polygon,
    Rect,
    Ellipse,
    Text,
    Link,
}

impl Tool {
    pub fn draws(self) -> bool {
        matches!(self, Tool::Line | Tool::Curve | Tool::Pen | Tool::Polygon | Tool::Rect | Tool::Ellipse | Tool::Link)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Option<Lang>,
    pub dark: bool,
    pub author: String,
    pub auto_update: bool,
    pub library: Vec<PathBuf>,
    pub recent: Vec<PathBuf>,
    pub favourites: Vec<Favourite>,
    pub snap: bool,
    pub welcomed: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            lang: None,
            dark: false,
            author: String::new(),
            auto_update: true,
            library: vec![],
            recent: vec![],
            favourites: vec![],
            snap: false,
            welcomed: false,
        }
    }
}

/// A saved team together with the pictures it uses.
#[derive(Clone, Serialize, Deserialize)]
pub struct Favourite {
    pub team: Team,
    #[serde(default)]
    pub images: Vec<(String, String)>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum After {
    New,
    Open,
    Quit,
    OpenPath,
}

pub enum Dialog {
    None,
    New { sport: Sport, name: String, home: String, away: String, sample: bool },
    Unsaved(After),
    Export(ExportForm),
    Settings,
    About,
}

pub struct App {
    pub project: Project,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    snapshot: Project,
    /// The last input came from a finger, which needs larger targets than a mouse.
    pub finger: bool,
    /// Two fingers are moving the view; lasts until every finger is lifted.
    pub pinch: bool,
    undo: Vec<Project>,
    redo: Vec<Project>,
    changed: Option<Instant>,
    pub page: Page,
    pub board: usize,
    pub frame: usize,
    pub sel: Vec<Id>,
    pub tool: Tool,
    /// Tool options: line style for each drawing, item colour.
    pub ink: Stroke,
    pub item_color: Color,
    pub clip_shift: f32,
    pub view3d: bool,
    pub cam: Camera,
    pub eye: Option<Id>,
    pub zoom: f32,
    pub pan: Pt,
    pub playing: bool,
    pub time: f32,
    pub speed: f32,
    pub looping: bool,
    pub present: bool,
    /// Where the board was drawn last, on screen.
    pub area: egui::Rect,
    pub drag: crate::canvas::Drag,
    pub settings: Settings,
    pub dialog: Dialog,
    pub toast: Option<(String, Instant, bool)>,
    pub job: Option<Job>,
    pub tex: Textures,
    pub tx: Sender<Msg>,
    rx: Receiver<Msg>,
    pub team: usize,
    pub session: usize,
    pub lesson: usize,
    pub library: crate::pages::Library,
    pub paste_names: String,
    pending: Option<PathBuf>,
    quitting: bool,
    title: String,
    autosaved: Instant,
    #[cfg(not(target_arch = "wasm32"))]
    pub updater: crate::update::Updater,
    #[cfg(not(target_arch = "wasm32"))]
    shot: Option<Shot>,
}

/// `--shot out.png page=teams lang=ar …`: open, take one picture of the window and quit.
/// Used for the pictures in the guide and as a smoke test.
#[cfg(not(target_arch = "wasm32"))]
pub struct Shot {
    pub path: PathBuf,
    pub set: Vec<(String, String)>,
    pub frames: u32,
    /// Seconds the last frame took to prepare.
    pub cost: f32,
}

const SETTINGS: &str = "settings";

impl App {
    pub fn new(cc: &eframe::CreationContext, open: Option<PathBuf>) -> App {
        App::start(cc, open, true)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn for_shot(cc: &eframe::CreationContext, shot: Shot) -> App {
        let mut a = App::start(cc, None, false);
        let get = |k: &str| shot.set.iter().find(|s| s.0 == k).map(|s| s.1.clone());
        let lang = get("lang").and_then(|l| Lang::from_locale(&l)).unwrap_or_default();
        ui::set_lang(lang);
        a.settings = Settings { lang: Some(lang), dark: get("dark").is_some(), auto_update: false, ..Default::default() };
        ui::install_theme(&cc.egui_ctx, a.settings.dark);
        let sport = get("sport").and_then(|s| Sport::ALL.into_iter().find(|x| x.key()[6..] == s)).unwrap_or_default();
        a.load(samples::demo(sport, raw), None);
        // Invented names, so that pictures show a filled-in squad.
        let latin = ["Sam Rivera", "Omar Haddad", "Luca Conti", "Jonas Weber", "Hugo Martin", "Ana Costa", "Leo Santos", "Nora Klein", "Yusuf Karim", "Mia Romano", "Paul Girard", "Iris Vega"];
        let arabic = ["سامي ريان", "عمر حداد", "يوسف كريم", "نور خالد", "مازن علي", "ليلى فارس", "آدم سالم", "هدى ناصر", "زيد منصور", "ريم عادل", "طارق حسن", "سلمى جابر"];
        for (i, m) in a.project.teams[0].squad.iter_mut().enumerate().take(12) {
            m.name = if lang.rtl() { arabic[i] } else { latin[i] }.into();
        }
        a.snapshot = a.project.clone();
        a.show_board(get("board").and_then(|b| b.parse().ok()).unwrap_or(1));
        a.frame = get("frame").and_then(|b| b.parse().ok()).unwrap_or(0);
        a.view3d = get("3d").is_some();
        if let Some(c) = get("cam").and_then(|c| crate::export::parse_camera(&c)) {
            a.cam = c;
        }
        if get("fx").is_some() {
            let b = a.bm();
            b.look.voronoi = true;
            let back: Vec<Id> = b.objects.iter().filter(|o| matches!(o.kind, Kind::Player { team: 1, keeper: false, .. })).map(|o| o.id).take(4).collect();
            let stroke = Stroke { color: Color::rgb(250, 214, 60), end: Tip::None, ..Default::default() };
            b.add(Kind::Link { ids: back, closed: false, stroke }, pt(0.0, 0.0), 0.0, 0);
        }
        a.sel = get("sel").iter().flat_map(|s| s.split(',').filter_map(|i| i.parse().ok()).collect::<Vec<_>>()).collect();
        match get("tool").as_deref() {
            Some("player") => a.set_tool(Tool::Player(0)),
            Some("curve") => a.set_tool(Tool::Curve),
            Some("item") => a.set_tool(Tool::Item(Item::Cone)),
            _ => {}
        }
        a.page = match get("page").as_deref() {
            Some("teams") => Page::Teams,
            Some("sessions") => Page::Sessions,
            Some("library") => Page::Library,
            Some("learn") => Page::Learn,
            _ => Page::Board,
        };
        match get("dialog").as_deref() {
            Some("export") => a.dialog = Dialog::Export(ExportForm::new(&a)),
            Some("settings") => a.dialog = Dialog::Settings,
            Some("new") => a.proceed(After::New, &cc.egui_ctx),
            _ => {}
        }
        a.present = get("present").is_some();
        a.shot = Some(shot);
        a
    }

    /// `fresh` starts update checks and recovery, which a picture must not touch.
    pub fn start(cc: &eframe::CreationContext, open: Option<PathBuf>, fresh: bool) -> App {
        let first = cc.storage.and_then(|s| s.get_string(SETTINGS)).is_none();
        let settings: Settings = cc
            .storage
            .and_then(|s| s.get_string(SETTINGS))
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let system = || sys_locale::get_locales().find_map(|l| Lang::from_locale(&l));
        let mut lang = settings.lang.or_else(system).unwrap_or_default();
        if let Some(l) = web_param("lang").and_then(|l| Lang::from_locale(&l)) {
            lang = l;
        }
        ui::set_lang(lang);
        ui::install_fonts(&cc.egui_ctx);
        ui::install_theme(&cc.egui_ctx, settings.dark);
        let (tx, rx) = channel();
        let sport = web_param("sport")
            .and_then(|s| Sport::ALL.into_iter().find(|x| x.key().trim_start_matches("sport.") == s))
            .unwrap_or_default();
        let project = samples::demo(sport, raw);
        let mut app = App {
            snapshot: project.clone(),
            finger: false,
            pinch: false,
            cam: Camera::preset(Preset::Tactical, &project.boards[0]),
            project,
            path: None,
            dirty: false,
            undo: vec![],
            redo: vec![],
            changed: None,
            page: Page::Board,
            board: 1,
            frame: 0,
            sel: vec![],
            tool: Tool::Select,
            ink: Stroke::default(),
            item_color: Color::rgb(240, 110, 36),
            clip_shift: 0.0,
            view3d: false,
            eye: None,
            zoom: 1.0,
            pan: pt(0.0, 0.0),
            playing: false,
            time: 0.0,
            speed: 1.0,
            looping: true,
            present: false,
            area: egui::Rect::ZERO,
            drag: Default::default(),
            settings,
            dialog: Dialog::None,
            toast: None,
            job: None,
            tex: Default::default(),
            tx,
            rx,
            team: 0,
            session: 0,
            lesson: 0,
            library: Default::default(),
            paste_names: String::new(),
            pending: None,
            quitting: false,
            title: String::new(),
            autosaved: Instant::now(),
            #[cfg(not(target_arch = "wasm32"))]
            updater: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            shot: None,
        };
        app.settings.lang = Some(lang);
        if first {
            app.page = Page::Learn;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if fresh {
            crate::update::clean_up();
            if app.settings.auto_update {
                app.updater.start(&cc.egui_ctx, true);
            }
            if let Some(p) = open {
                app.page = Page::Board;
                files::read(&p, Purpose::Project, &app.tx);
            } else if let Some(p) = recovery().filter(|p| p.exists()) {
                if let Some(q) = std::fs::read_to_string(&p).ok().and_then(|s| Project::from_json(&s).ok()) {
                    app.load(q, None);
                    app.dirty = true;
                    app.say(t("msg.recovered"), false);
                }
                let _ = std::fs::remove_file(p);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (open, fresh);
            app.page = Page::Board;
        }
        app
    }

    pub fn b(&self) -> &Board {
        &self.project.boards[self.board]
    }
    pub fn bm(&mut self) -> &mut Board {
        &mut self.project.boards[self.board]
    }
    pub fn say(&mut self, text: String, bad: bool) {
        self.toast = Some((text, Instant::now(), bad));
    }

    pub fn load(&mut self, mut p: Project, path: Option<PathBuf>) {
        if p.boards.is_empty() {
            p.boards.push(Board::new(1, &raw("ui.board"), p.sport, false));
        }
        self.snapshot = p.clone();
        self.project = p;
        self.path = path;
        self.dirty = false;
        self.undo.clear();
        self.redo.clear();
        self.page = Page::Board;
        self.session = 0;
        self.show_board(0);
    }

    pub fn show_board(&mut self, i: usize) {
        self.board = i.min(self.project.boards.len() - 1);
        self.frame = 0;
        self.time = 0.0;
        self.playing = false;
        self.sel.clear();
        self.eye = None;
        self.drag = Default::default();
        self.fit();
    }
    pub fn fit(&mut self) {
        self.zoom = 1.0;
        self.pan = pt(0.0, 0.0);
        self.cam = Camera::preset(Preset::Tactical, self.b());
    }

    /// Indices can point past the end after undo or delete.
    fn clamp(&mut self) {
        if self.project.boards.is_empty() {
            let b = Board::new(1, &raw("ui.board"), self.project.sport, false);
            self.project.boards.push(b);
        }
        self.board = self.board.min(self.project.boards.len() - 1);
        self.frame = self.frame.min(self.b().frames.len() - 1);
        self.session = self.session.min(self.project.sessions.len().saturating_sub(1));
        let b = &self.project.boards[self.board];
        self.sel.retain(|i| b.object(*i).is_some());
        self.eye = self.eye.filter(|i| b.object(*i).is_some());
    }

    /// Record an undo step once the user finishes a change (mouse released, typing paused).
    fn track(&mut self, ctx: &egui::Context) {
        if self.project == self.snapshot {
            self.changed = None;
            return;
        }
        self.dirty = true;
        let since = *self.changed.get_or_insert_with(Instant::now);
        let busy = ctx.input(|i| i.pointer.any_down());
        let typing = ctx.text_edit_focused() && since.elapsed().as_secs_f32() < 0.9;
        if busy || typing {
            ctx.request_repaint_after_secs(0.3);
            return;
        }
        self.commit();
    }
    fn commit(&mut self) {
        if self.project != self.snapshot {
            self.undo.push(std::mem::replace(&mut self.snapshot, self.project.clone()));
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.dirty = true;
        }
        self.changed = None;
    }
    fn step(&mut self, back: bool) {
        self.commit();
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some(p) = from.pop() {
            to.push(std::mem::replace(&mut self.project, p));
            self.snapshot = self.project.clone();
            self.dirty = true;
            self.clamp();
        }
    }

    pub fn ask(&mut self, after: After, ctx: &egui::Context) {
        self.commit();
        if self.dirty {
            self.dialog = Dialog::Unsaved(after);
        } else {
            self.proceed(after, ctx);
        }
    }
    fn proceed(&mut self, after: After, ctx: &egui::Context) {
        self.dialog = Dialog::None;
        match after {
            After::New => {
                self.dialog = Dialog::New {
                    sport: self.project.sport,
                    name: raw("sample.name"),
                    home: raw("team.home"),
                    away: raw("team.away"),
                    sample: false,
                }
            }
            After::Open => files::open(Purpose::Project, &self.tx, ctx),
            After::OpenPath => {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(p) = self.pending.take() {
                    files::read(&p, Purpose::Project, &self.tx);
                }
            }
            After::Quit => {
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
    pub fn open_path(&mut self, p: PathBuf, ctx: &egui::Context) {
        self.pending = Some(p);
        self.ask(After::OpenPath, ctx);
    }

    /// Returns false when the user cancelled or saving failed.
    pub fn save(&mut self, as_new: bool) -> bool {
        self.commit();
        if self.project.author.is_empty() {
            self.project.author = self.settings.author.clone();
            self.snapshot = self.project.clone();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = match &self.path {
                Some(p) if !as_new => p.clone(),
                _ => match files::ask_save(&files::file_name(&self.project.name), FILE_EXT) {
                    Some(p) => p,
                    None => return false,
                },
            };
            match files::write(&path, self.project.to_json().as_bytes()) {
                Ok(()) => {
                    self.remember(&path);
                    self.path = Some(path);
                    self.dirty = false;
                    if let Some(r) = recovery() {
                        let _ = std::fs::remove_file(r);
                    }
                    self.say(t("msg.saved"), false);
                    true
                }
                Err(e) => {
                    self.say(t1("msg.failed", e), true);
                    false
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = as_new;
            let name = format!("{}.{FILE_EXT}", files::file_name(&self.project.name));
            match files::download(&name, self.project.to_json().as_bytes()) {
                Ok(()) => {
                    self.dirty = false;
                    true
                }
                Err(e) => {
                    self.say(t1("msg.failed", e), true);
                    false
                }
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn remember(&mut self, p: &std::path::Path) {
        self.settings.recent.retain(|r| r != p);
        self.settings.recent.insert(0, p.to_path_buf());
        self.settings.recent.truncate(8);
    }

    fn messages(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Failed(e) => self.say(t1("msg.failed", e), true),
                Msg::Opened { bytes, path, purpose: Purpose::Project, .. } => {
                    match Project::from_json(&String::from_utf8_lossy(&bytes)) {
                        Ok(p) => {
                            self.load(p, path.clone());
                            #[cfg(not(target_arch = "wasm32"))]
                            if let Some(p) = path {
                                self.remember(&p);
                            }
                        }
                        Err(LoadError::Newer(_)) => self.say(t("msg.newer"), true),
                        Err(LoadError::Damaged(e)) => self.say(t1("msg.damaged", e), true),
                    }
                }
                Msg::Opened { bytes, purpose, .. } => match self.project.add_image(&bytes) {
                    Err(e) => self.say(t1("msg.failed", e), true),
                    Ok((key, aspect)) => self.place_image(key, aspect, purpose),
                },
            }
        }
    }

    fn place_image(&mut self, key: String, aspect: f32, purpose: Purpose) {
        match purpose {
            Purpose::Photo => {
                let g = &mut self.bm().ground;
                (g.length, g.width) = (100.0, 100.0 / aspect);
                g.photo = Some((key, aspect));
                self.view3d = false;
                self.fit();
            }
            Purpose::Picture => {
                let f = self.frame;
                let id = self.bm().add(Kind::Picture { image: key, aspect }, pt(0.0, 0.0), 0.0, f);
                self.sel = vec![id];
                self.tool = Tool::Select;
            }
            Purpose::Logo(i) => self.project.teams[i.min(1)].logo = Some(key),
            Purpose::Member(i, m) => {
                if let Some(m) = self.project.teams[i.min(1)].squad.get_mut(m) {
                    m.photo = Some(key);
                }
            }
            Purpose::Project => {}
        }
    }

    pub fn delete_selection(&mut self) {
        let ids: Vec<Id> =
            self.sel.iter().copied().filter(|i| self.b().object(*i).is_some_and(|o| !o.locked)).collect();
        self.bm().remove(&ids);
        self.sel.retain(|i| !ids.contains(i));
    }

    fn copy(&mut self, ctx: &egui::Context) {
        if !self.sel.is_empty() {
            let clip = self.b().copy(&self.sel, self.frame);
            let pics: Vec<(String, std::sync::Arc<str>)> = clip
                .iter()
                .filter_map(|(o, _)| match &o.kind {
                    Kind::Picture { image, .. } => Some((image.clone(), self.project.images.get(image)?.clone())),
                    _ => None,
                })
                .collect();
            // Text on the system clipboard also works between two open windows.
            ctx.copy_text(serde_json::to_string(&("tactical-board", clip, pics)).unwrap_or_default());
            self.clip_shift = 0.0;
        }
    }
    fn paste(&mut self, text: &str) {
        type Clip = (String, Vec<(Object, State)>, Vec<(String, std::sync::Arc<str>)>);
        let Ok((tag, mut clip, pics)) = serde_json::from_str::<Clip>(text) else { return };
        if tag != "tactical-board" {
            return;
        }
        for (key, data) in pics {
            if self.project.images.get(&key).is_none_or(|d| *d != data) {
                let n = (1..).map(|n| format!("img{n}")).find(|k| !self.project.images.contains_key(k)).unwrap();
                for (o, _) in &mut clip {
                    if let Kind::Picture { image, .. } = &mut o.kind
                        && *image == key
                    {
                        *image = n.clone();
                    }
                }
                self.project.images.insert(n, data);
            }
        }
        self.clip_shift += self.b().ground.sport.token() * 1.5;
        let s = self.clip_shift;
        self.sel = self.bm().paste(&clip, pt(s, s));
        self.bm().sanitize();
    }

    fn keys(&mut self, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.shot.is_some() {
            return;
        }
        let cmd = Modifiers::COMMAND;
        let hit = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if hit(cmd | Modifiers::SHIFT, Key::S) {
            self.save(true);
        }
        if hit(cmd, Key::S) {
            self.save(false);
        }
        if hit(cmd, Key::N) {
            self.ask(After::New, ctx);
        }
        if hit(cmd, Key::O) {
            self.ask(After::Open, ctx);
        }
        if hit(cmd, Key::E) {
            self.dialog = Dialog::Export(ExportForm::new(self));
        }
        if self.present && hit(Modifiers::NONE, Key::Escape) {
            self.set_present(ctx, false);
        }
        if hit(Modifiers::NONE, Key::F5) {
            let on = !self.present;
            self.set_present(ctx, on);
        }
        if ctx.text_edit_focused() || !matches!(self.dialog, Dialog::None) {
            return;
        }
        if hit(cmd | Modifiers::SHIFT, Key::Z) || hit(cmd, Key::Y) {
            self.step(false);
        }
        if hit(cmd, Key::Z) {
            self.step(true);
        }
        if self.page != Page::Board {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        for e in &events {
            match e {
                egui::Event::Copy => self.copy(ctx),
                egui::Event::Cut => {
                    self.copy(ctx);
                    self.delete_selection();
                }
                egui::Event::Paste(s) => self.paste(s),
                _ => {}
            }
        }
        if hit(cmd, Key::A) {
            self.sel = self.b().objects.iter().filter(|o| !o.locked).map(|o| o.id).collect();
        }
        if hit(cmd, Key::D) && !self.sel.is_empty() {
            let clip = self.b().copy(&self.sel, self.frame);
            let s = self.b().ground.sport.token() * 1.5;
            self.sel = self.bm().paste(&clip, pt(s, s));
        }
        if hit(Modifiers::NONE, Key::Delete) || hit(Modifiers::NONE, Key::Backspace) {
            self.delete_selection();
        }
        if self.b().animated && hit(Modifiers::NONE, Key::Space) {
            self.toggle_play();
        }
        if hit(Modifiers::NONE, Key::PageDown) {
            self.go_frame(self.frame + 1);
        }
        if hit(Modifiers::NONE, Key::PageUp) {
            self.go_frame(self.frame.saturating_sub(1));
        }
        for (k, dx, dy) in [(Key::ArrowLeft, -1., 0.), (Key::ArrowRight, 1., 0.), (Key::ArrowUp, 0., -1.), (Key::ArrowDown, 0., 1.)] {
            let far = hit(Modifiers::SHIFT, k);
            if (far || hit(Modifiers::NONE, k)) && !self.sel.is_empty() {
                let s = self.b().ground.sport.token() * if far { 1.0 } else { 0.2 };
                let d = if self.b().ground.portrait { pt(-dy, dx) } else { pt(dx, dy) };
                self.move_selection(d * s);
            }
        }
        for (k, tool) in [
            (Key::V, Tool::Select),
            (Key::P, Tool::Player(0)),
            (Key::O, Tool::Player(1)),
            (Key::B, Tool::Ball),
            (Key::I, Tool::Item(Item::Cone)),
            (Key::L, Tool::Line),
            (Key::C, Tool::Curve),
            (Key::F, Tool::Pen),
            (Key::G, Tool::Polygon),
            (Key::R, Tool::Rect),
            (Key::E, Tool::Ellipse),
            (Key::T, Tool::Text),
            (Key::K, Tool::Link),
        ] {
            if hit(Modifiers::NONE, k) {
                self.set_tool(tool);
            }
        }
        if hit(Modifiers::NONE, Key::Num3) {
            self.view3d = !self.view3d && self.b().ground.photo.is_none();
        }
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
        self.drag = Default::default();
        self.playing = false;
        if tool != Tool::Select {
            self.sel.clear();
        }
        // Areas start as filled zones without arrows, lines with an arrow.
        let zone = matches!(tool, Tool::Polygon | Tool::Rect | Tool::Ellipse);
        self.ink.fill = zone.then(|| self.ink.color.alpha(0.2));
        self.ink.end = if zone || tool == Tool::Link { Tip::None } else { Tip::Arrow };
    }

    pub fn toggle_play(&mut self) {
        let end = tactical_board_core::anim::times(self.b()).1;
        if !self.playing && self.time >= end - 0.01 {
            self.time = 0.0;
        }
        self.playing = !self.playing;
        self.sel.clear();
        self.drag = Default::default();
        if !self.playing {
            // Continue editing at the frame that was just reached.
            let at = tactical_board_core::anim::times(self.b()).0;
            self.frame = at.iter().rposition(|a| *a <= self.time + 0.01).unwrap_or(0);
            self.time = at[self.frame];
        }
    }
    pub fn go_frame(&mut self, i: usize) {
        self.playing = false;
        self.frame = i.min(self.b().frames.len() - 1);
        self.time = tactical_board_core::anim::times(self.b()).0[self.frame];
    }

    pub fn set_present(&mut self, ctx: &egui::Context, on: bool) {
        self.present = on;
        self.page = Page::Board;
        self.sel.clear();
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let p = ui::pal(ui);
        row(ui, |ui| {
            let ctx = ui.ctx().clone();
            ui.spacing_mut().item_spacing.x = 3.0;
            self.main_menu(ui);
            ui.add_space(4.0);
            let name = if self.project.name.is_empty() { raw("ui.untitled") } else { self.project.name.clone() };
            let shown: String = name.chars().take(28).collect();
            let mark = if self.dirty { " •" } else { "" };
            ui.label(RichText::new(format!("{}{mark}", show(&shown))).font(egui::FontId::new(18.0, ui::cond())).color(p.ink))
                .on_hover_text(t(if self.dirty { "ui.unsaved" } else { "ui.saved" }));
            ui.add_space(10.0);
            for (page, key) in [
                (Page::Board, "ui.boards"),
                (Page::Teams, "ui.teams"),
                (Page::Sessions, "ui.sessions"),
                (Page::Library, "ui.library"),
                (Page::Learn, "ui.learn"),
            ] {
                if chip(ui, &t(key), self.page == page).clicked() {
                    self.page = page;
                    self.playing = false;
                }
            }
            let back = if rtl() { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
            ui.with_layout(back, |ui| {
                if primary(ui, &t("ui.export")).clicked() {
                    self.dialog = Dialog::Export(ExportForm::new(self));
                }
                ui.add_space(4.0);
                if ui.add_enabled_ui(!self.redo.is_empty(), |ui| icon(ui, Icon::Redo, "ui.redo", false)).inner.clicked() {
                    self.step(false);
                }
                let can = !self.undo.is_empty() || self.project != self.snapshot;
                if ui.add_enabled_ui(can, |ui| icon(ui, Icon::Undo, "ui.undo", false)).inner.clicked() {
                    self.step(true);
                }
                if icon(ui, Icon::Save, "ui.save", false).clicked() {
                    self.save(false);
                }
                self.update_badge(ui, &ctx);
            });
        });
    }

    fn update_badge(&mut self, _ui: &mut egui::Ui, _ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            use crate::update::Status;
            let p = ui::pal(_ui);
            match self.updater.status() {
                Status::Ready(v) => {
                    let b = egui::Button::new(RichText::new(t1("msg.update_ready", v)).color(p.accent)).fill(p.raised);
                    if _ui.add(b).clicked() {
                        self.commit();
                        if self.dirty && !self.save(false) {
                            return;
                        }
                        crate::update::restart();
                        self.quitting = true;
                        _ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                Status::Available(v, url) => {
                    let b = egui::Button::new(RichText::new(t1("msg.update_available", v)).color(p.accent)).fill(p.raised);
                    if _ui.add(b).clicked() {
                        _ctx.open_url(egui::OpenUrl::new_tab(url));
                    }
                }
                Status::Downloading(v) => {
                    _ui.label(RichText::new(t1("msg.update_loading", v)).size(13.0).color(p.soft));
                }
                _ => {}
            }
        }
    }

    fn main_menu(&mut self, ui: &mut egui::Ui) {
        let (rect, r) = ui.allocate_exact_size(vec2(34.0, 28.0), egui::Sense::click());
        let p = ui::pal(ui);
        ui.painter().rect_filled(rect, 5.0, if r.hovered() { p.line } else { p.raised });
        ui::paint_icon(ui.painter(), Icon::Menu, rect.center(), 8.0, p.ink);
        let name = t("ui.menu");
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        egui::Popup::menu(&r).show(|ui| {
            ui.set_min_width(230.0);
            col(ui, |ui| {
                let ctx = ui.ctx().clone();
                let item = |ui: &mut egui::Ui, key: &str, keys: &str| {
                    let mut b = egui::Button::new(t(key)).fill(Color32::TRANSPARENT).min_size(vec2(220.0, 26.0));
                    if !keys.is_empty() {
                        b = b.shortcut_text(keys);
                    }
                    let hit = ui.add(b).clicked();
                    if hit {
                        ui.close();
                    }
                    hit
                };
                if item(ui, "ui.new", "Ctrl N") {
                    self.ask(After::New, &ctx);
                }
                if item(ui, "ui.open", "Ctrl O") {
                    self.ask(After::Open, &ctx);
                }
                if item(ui, "ui.save", "Ctrl S") {
                    self.save(false);
                }
                if !cfg!(target_arch = "wasm32") && item(ui, "ui.saveas", "Ctrl Shift S") {
                    self.save(true);
                }
                if !self.settings.recent.is_empty() {
                    ui.separator();
                    hint(ui, "ui.recent");
                    for p in self.settings.recent.clone().into_iter().take(5) {
                        let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                        let b = egui::Button::new(show(&name)).fill(Color32::TRANSPARENT).min_size(vec2(220.0, 24.0));
                        if ui.add(b).on_hover_text(p.display().to_string()).clicked() {
                            ui.close();
                            self.open_path(p, &ctx);
                        }
                    }
                }
                ui.separator();
                if item(ui, "set.title", "") {
                    self.dialog = Dialog::Settings;
                }
                if item(ui, "help.docs", "") {
                    ctx.open_url(egui::OpenUrl::new_tab(ui::guide_url()));
                }
                if item(ui, "help.about", "") {
                    self.dialog = Dialog::About;
                }
            });
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let mut d = std::mem::replace(&mut self.dialog, Dialog::None);
        let mut keep = true;
        let mut next = None;
        if matches!(d, Dialog::None) {
            return;
        }
        let r = egui::Modal::new(egui::Id::unique("dialog")).frame(egui::Frame::popup(&ctx.global_style()).inner_margin(20.0)).show(ctx, |ui| {
            ui.set_width(400.0f32.min(ctx.content_rect().width() - 40.0));
            col(ui, |ui| match &mut d {
                Dialog::None => {}
                Dialog::New { sport, name, home, away, sample } => {
                    ui::heading(ui, &raw("ui.new"));
                    ui::labelled(ui, "ui.name", name, 1);
                    ui::field(ui, "ui.sport", |ui| {
                        ui::pick(ui, "new-sport", sport, &Sport::ALL, |s| t(s.key()));
                    });
                    ui::labelled(ui, "team.home_name", home, 1);
                    ui::labelled(ui, "team.away_name", away, 1);
                    ui::check(ui, sample, t("ui.with_sample"));
                    ui.add_space(6.0);
                    row(ui, |ui| {
                        if primary(ui, &t("ui.create")).clicked() {
                            let mut p = if *sample { samples::demo(*sport, raw) } else { Project::new("", *sport, ["", ""]) };
                            p.name = name.trim().into();
                            p.teams[0].name = home.trim().into();
                            p.teams[1].name = away.trim().into();
                            self.load(p, None);
                            keep = false;
                        }
                        keep &= !ui.button(t("ui.cancel")).clicked();
                    });
                }
                Dialog::Unsaved(after) => {
                    ui::heading(ui, &raw("ui.unsaved_title"));
                    hint(ui, "ui.unsaved_text");
                    ui.add_space(6.0);
                    row(ui, |ui| {
                        if primary(ui, &t("ui.save")).clicked() && self.save(false) {
                            next = Some(*after);
                        }
                        if ui.button(t("ui.discard")).clicked() {
                            self.dirty = false;
                            next = Some(*after);
                        }
                        keep &= !ui.button(t("ui.cancel")).clicked();
                    });
                }
                Dialog::Export(f) => keep = self.export_dialog(ui, f),
                Dialog::Settings => {
                    ui::heading(ui, &raw("set.title"));
                    ui::field(ui, "set.language", |ui| {
                        let mut l = ui::lang();
                        if ui::pick(ui, "lang", &mut l, &Lang::ALL, |l| show(l.name())) {
                            ui::set_lang(l);
                            self.settings.lang = Some(l);
                        }
                    });
                    ui::field(ui, "set.theme", |ui| {
                        let mut dark = self.settings.dark;
                        if ui::segments(ui, &mut dark, &[(false, t("set.light")), (true, t("set.dark"))]) {
                            self.settings.dark = dark;
                            ui::install_theme(ctx, dark);
                        }
                    });
                    ui::labelled(ui, "set.author", &mut self.settings.author, 1);
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        use crate::update::Status;
                        ui::check(ui, &mut self.settings.auto_update, t("set.auto_update"));
                        row(ui, |ui| {
                            if ui.button(t("set.check")).clicked() {
                                self.updater.start(ctx, true);
                            }
                            let s = match self.updater.status() {
                                Status::Idle => String::new(),
                                Status::Checking => t("msg.checking"),
                                Status::UpToDate => t("msg.up_to_date"),
                                Status::Available(v, _) => t1("msg.update_available", v),
                                Status::Downloading(v) => t1("msg.update_loading", v),
                                Status::Ready(v) => t1("msg.update_ready", v),
                                Status::Failed(_) => t("msg.update_failed"),
                            };
                            ui.label(s);
                        });
                    }
                    ui.add_space(6.0);
                    keep &= !primary(ui, &t("ui.done")).clicked();
                }
                Dialog::About => {
                    ui::heading(ui, "Tactical Board");
                    ui.label(t1("help.version", env!("CARGO_PKG_VERSION")));
                    hint(ui, "help.about_text");
                    ui.hyperlink_to(format!("github.com/{REPO}"), format!("https://github.com/{REPO}"));
                    ui.add_space(6.0);
                    keep &= !primary(ui, &t("ui.done")).clicked();
                }
            });
        });
        if r.should_close() {
            keep = false;
        }
        if let Some(a) = next {
            self.proceed(a, ctx);
        } else if keep && matches!(self.dialog, Dialog::None) {
            self.dialog = d;
        }
    }

    fn toast(&mut self, ctx: &egui::Context) {
        let Some((text, at, bad)) = &self.toast else { return };
        let age = at.elapsed().as_secs_f32();
        if age > if *bad { 9.0 } else { 3.0 } {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after_secs(0.5);
        let p = ui::palette(self.settings.dark);
        egui::Area::new(egui::Id::unique("toast")).anchor(egui::Align2::CENTER_BOTTOM, vec2(0.0, -110.0)).order(egui::Order::Tooltip).show(ctx, |ui| {
            let fill = if *bad { Color32::from_rgb(166, 32, 32) } else { p.ink };
            let ink = if *bad { Color32::WHITE } else { p.panel };
            egui::Frame::new().fill(fill).corner_radius(6).inner_margin(egui::Margin::symmetric(14, 9)).show(ui, |ui| {
                ui.set_max_width(480.0);
                ui.label(RichText::new(text).color(ink));
            });
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn take_shot(&mut self, ctx: &egui::Context) {
        let Some(s) = &mut self.shot else { return };
        s.frames += 1;
        if s.frames == 12 {
            let path = s.path.clone();
            println!("{:.1} ms", s.cost * 1000.0);
            ctx.request_screenshot(move |p| {
                let bytes = p.pixels().iter().flat_map(|c| c.to_array()).collect();
                let img = image::RgbaImage::from_raw(p.resolution()[0] as u32, p.resolution()[1] as u32, bytes).expect("matching size");
                let ok = tactical_board_core::raster::png(&img).and_then(|b| files::write(&path, &b));
                std::process::exit(if ok.is_ok() { 0 } else { 1 });
            });
        }
        ctx.request_repaint();
    }

    /// Drop an edit that has begun but has not been let go of yet.
    pub fn abandon_drag(&mut self) {
        if !matches!(self.drag, Drag::None | Drag::Poly(_) | Drag::Link(_)) {
            self.drag = Drag::None;
            self.project = self.snapshot.clone();
            let have: Vec<Id> = self.b().objects.iter().map(|o| o.id).collect();
            self.sel.retain(|id| have.contains(id));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn autosave(&mut self) {
        if !self.dirty || self.shot.is_some() || self.autosaved.elapsed().as_secs() < 30 {
            return;
        }
        self.autosaved = Instant::now();
        if let Some(p) = recovery() {
            let json = self.project.to_json();
            std::thread::spawn(move || {
                let _ = p.parent().map(std::fs::create_dir_all);
                let _ = files::write(&p, json.as_bytes());
            });
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn recovery() -> Option<PathBuf> {
    Some(eframe::storage_dir(crate::APP_ID)?.join("recovery.tboard"))
}

/// Address parameters of the web demo, such as `?sport=handball&lang=ar`.
fn web_param(_name: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let q = web_sys::window()?.location().search().ok()?;
        return q.trim_start_matches('?').split('&').find_map(|p| {
            let (k, v) = p.split_once('=')?;
            (k == _name).then(|| v.to_string())
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    None
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(s) = &mut self.shot {
            s.cost = _frame.info().cpu_usage.unwrap_or(0.0);
        }
        let ctx = root.ctx().clone();
        self.messages();
        self.clamp();
        self.tex.sync(&ctx, &self.project);
        self.poll_job(&ctx);

        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            self.commit();
            if self.dirty {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.dialog = Dialog::Unsaved(After::Quit);
            }
        }
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let p = f.path().to_path_buf();
                if p.extension().is_some_and(|e| e == FILE_EXT) {
                    self.open_path(p, &ctx);
                } else {
                    files::read(&p, Purpose::Picture, &self.tx);
                }
            }
            #[cfg(target_arch = "wasm32")]
            let _ = f;
        }
        self.keys(&ctx);
        self.clamp();

        if self.present {
            self.board_view(root);
        } else {
            let p = ui::palette(self.settings.dark);
            let bar = egui::Frame::new().fill(p.panel).inner_margin(egui::Margin::symmetric(10, 7));
            egui::Panel::top("top").frame(bar).resizable(false).show(root, |ui| self.top_bar(ui));
            match self.page {
                Page::Board => self.board_page(root),
                Page::Teams => self.teams_page(root),
                Page::Sessions => self.sessions_page(root),
                Page::Library => self.library_page(root),
                Page::Learn => self.learn_page(root),
            }
        }
        self.dialogs(&ctx);
        self.job_window(&ctx);
        self.toast(&ctx);
        self.clamp();
        self.track(&ctx);
        #[cfg(not(target_arch = "wasm32"))]
        self.autosave();

        #[cfg(not(target_arch = "wasm32"))]
        self.take_shot(&ctx);

        let title = format!("{} – Tactical Board", if self.project.name.is_empty() { raw("ui.untitled") } else { self.project.name.clone() });
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.shot.is_some() {
            return;
        }
        storage.set_string(SETTINGS, serde_json::to_string(&self.settings).unwrap_or_default());
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // A normal exit has already offered to save, so there is nothing to recover.
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(r) = recovery() {
            let _ = std::fs::remove_file(r);
        }
    }
}
