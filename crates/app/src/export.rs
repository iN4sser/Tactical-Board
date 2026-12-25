//! Export dialog and background jobs.
use crate::app::{App, Page};
use crate::files;
use crate::ui::{self, field, hint, pick, primary, raw, row, segments, t};
use eframe::egui;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::Arc;
use tactical_board_core::model::Project;
use tactical_board_core::raster::{Canvas, Images, png};
use tactical_board_core::video::Movie;
use tactical_board_core::view::{Camera, View};
use tactical_board_core::{anim, pdf, print, scene};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Format {
    Png,
    Gif,
    Mp4,
    PdfBoards,
    PdfSession,
    PdfMatch,
    PdfSquad,
}
impl Format {
    fn key(self) -> &'static str {
        match self {
            Format::Png => "exp.png",
            Format::Gif => "exp.gif",
            Format::Mp4 => "exp.mp4",
            Format::PdfBoards => "exp.pdf_boards",
            Format::PdfSession => "exp.pdf_session",
            Format::PdfMatch => "exp.pdf_match",
            Format::PdfSquad => "exp.pdf_squad",
        }
    }
    fn ext(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Gif => "gif",
            Format::Mp4 => "mp4",
            _ => "pdf",
        }
    }
    fn paged(self) -> bool {
        self.ext() == "pdf"
    }
}

const SIZES: [(u32, u32, &str); 6] = [
    (1280, 720, "exp.wide"),
    (1920, 1080, "exp.wide"),
    (2560, 1440, "exp.wide"),
    (1080, 1080, "exp.square"),
    (1080, 1920, "exp.story"),
    (640, 400, "exp.small"),
];

#[derive(Clone, Debug)]
pub struct ExportForm {
    format: Format,
    size: usize,
    fps: u32,
    use_camera: bool,
    captions: bool,
    all: bool,
}

impl ExportForm {
    pub fn new(app: &App) -> Self {
        let format = match app.page {
            Page::Teams => Format::PdfSquad,
            Page::Sessions if !app.project.sessions.is_empty() => Format::PdfSession,
            _ if app.b().animated => if cfg!(target_arch = "wasm32") { Format::Gif } else { Format::Mp4 },
            _ => Format::Png,
        };
        ExportForm { format, size: if format == Format::Gif { 5 } else { 1 }, fps: 30, use_camera: app.view3d, captions: true, all: true }
    }
    pub fn session(app: &App) -> Self {
        ExportForm { format: Format::PdfSession, ..Self::new(app) }
    }
}

pub struct Job {
    progress: Arc<AtomicU32>,
    cancel: Arc<AtomicBool>,
    done: Receiver<Result<(), String>>,
    path: Option<std::path::PathBuf>,
}

struct Order {
    project: Project,
    form: ExportForm,
    board: usize,
    frame: usize,
    team: usize,
    session: usize,
    camera: Option<Camera>,
}

impl Order {
    /// Produce the file's bytes. Runs away from the interface thread where threads exist.
    fn make(&self, progress: &mut dyn FnMut(f32) -> bool) -> Result<Vec<u8>, String> {
        let (p, f) = (&self.project, &self.form);
        let b = &p.boards[self.board];
        let (w, h, _) = SIZES[f.size];
        let rtl = ui::rtl();
        let tr: &dyn Fn(&str) -> String = &raw;
        let pages = match f.format {
            Format::Png => {
                let v = match &self.camera {
                    Some(c) => View::camera(c, w as f32, h as f32),
                    None => View::flat(b, w as f32, h as f32, 1.0, Default::default()),
                };
                let img = Images::new(p);
                let mut c = Canvas::new(w, h);
                c.draw(&scene::ground(b, &v), &img);
                let o = scene::Opts { runs: b.animated.then_some(self.frame), ..Default::default() };
                c.draw(&scene::objects(p, b, &anim::still(b, self.frame), &v, &o), &img);
                if f.captions {
                    c.draw(&scene::caption(&b.frames[self.frame].caption, w as f32, h as f32), &img);
                }
                return png(&c.into_image());
            }
            Format::Gif | Format::Mp4 => {
                let fps = if f.format == Format::Gif { f.fps.min(20) } else { f.fps };
                let mut m = Movie::new(p, b, (w, h), fps, self.camera);
                m.captions = f.captions;
                #[cfg(not(target_arch = "wasm32"))]
                if f.format == Format::Mp4 {
                    return m.mp4(progress);
                }
                return m.gif(progress);
            }
            Format::PdfBoards => {
                let list: Vec<_> = if f.all { p.boards.iter().collect() } else { vec![b] };
                print::boards(p, &list, tr, rtl)
            }
            Format::PdfSession => print::session(p, p.sessions.get(self.session).ok_or("no session")?, tr, rtl),
            Format::PdfMatch => print::match_sheet(p, Some(b), tr, rtl),
            Format::PdfSquad => print::squad(p, self.team, tr, rtl),
        };
        Ok(pdf::write(p, &p.name, &pages))
    }
}

fn chips<T: Copy + PartialEq>(ui: &mut egui::Ui, v: &mut T, all: &[(T, &str)]) {
    for (a, s) in all {
        if ui::chip(ui, s, *v == *a).clicked() {
            *v = *a;
        }
    }
}

impl App {
    /// Returns false to close the dialog.
    pub fn export_dialog(&mut self, ui: &mut egui::Ui, f: &mut ExportForm) -> bool {
        ui::heading(ui, &raw("ui.export"));
        let mut list = vec![Format::Png];
        if self.b().animated {
            if !cfg!(target_arch = "wasm32") {
                list.push(Format::Mp4);
            }
            list.push(Format::Gif);
        }
        list.push(Format::PdfBoards);
        if !self.project.sessions.is_empty() {
            list.push(Format::PdfSession);
        }
        list.extend([Format::PdfMatch, Format::PdfSquad]);
        if !list.contains(&f.format) {
            f.format = Format::Png;
        }
        if segments(ui, &mut f.format, &list.iter().map(|x| (*x, t(x.key()))).collect::<Vec<_>>()) && !f.format.paged() {
            // GIF files grow quickly, so they start small.
            f.size = if f.format == Format::Gif { 5 } else { 1 };
        }
        ui.add_space(4.0);
        if !f.format.paged() {
            field(ui, "ui.size", |ui| {
                pick(ui, "size", &mut f.size, &[0, 1, 2, 3, 4, 5], |i| format!("{} × {}  {}", SIZES[i].0, SIZES[i].1, t(SIZES[i].2)));
            });
            if self.b().ground.photo.is_none() {
                field(ui, "exp.view", |ui| {
                    chips(ui, &mut f.use_camera, &[(false, "2D"), (true, "3D")]);
                });
            }
            ui::check(ui, &mut f.captions, t("exp.captions"));
        }
        if f.format == Format::Mp4 {
            field(ui, "exp.fps", |ui| {
                chips(ui, &mut f.fps, &[(25, "25"), (30, "30"), (60, "60")]);
            });
        }
        if f.format == Format::PdfBoards {
            segments(ui, &mut f.all, &[(true, t("exp.all_boards")), (false, t("exp.this_board"))]);
        }
        if f.format == Format::Gif {
            hint(ui, "exp.gif_hint");
        }
        ui.add_space(8.0);
        let mut keep = true;
        row(ui, |ui| {
            if primary(ui, &t("ui.export")).clicked() {
                keep = false;
                self.start_export(f.clone(), ui.ctx());
            }
            keep &= !ui.button(t("ui.cancel")).clicked();
        });
        keep
    }

    fn start_export(&mut self, form: ExportForm, ctx: &egui::Context) {
        let title = match form.format {
            Format::PdfSession => self.project.sessions.get(self.session).map(|s| s.title.clone()),
            Format::PdfSquad => Some(self.project.teams[self.team].name.clone()),
            Format::PdfBoards if form.all => Some(self.project.name.clone()),
            _ => Some(self.b().name.clone()),
        };
        let name = files::file_name(&title.unwrap_or_default());
        let camera = (form.use_camera && self.b().ground.photo.is_none()).then_some(self.cam);
        let ext = form.format.ext();
        let order = Order {
            project: self.project.clone(),
            form,
            board: self.board,
            frame: self.frame,
            team: self.team,
            session: self.session,
            camera,
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(path) = files::ask_save(&name, ext) else { return };
            let (tx, done) = channel();
            let job = Job { progress: Default::default(), cancel: Default::default(), done, path: Some(path.clone()) };
            let (progress, cancel, ctx) = (job.progress.clone(), job.cancel.clone(), ctx.clone());
            std::thread::spawn(move || {
                let mut step = |v: f32| {
                    progress.store((v * 1000.0) as u32, Ordering::Relaxed);
                    ctx.request_repaint();
                    !cancel.load(Ordering::Relaxed)
                };
                let r = order.make(&mut step).and_then(|b| files::write(&path, &b));
                let _ = tx.send(r);
                ctx.request_repaint();
            });
            self.job = Some(job);
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = ctx;
            let r = order.make(&mut |_| true).and_then(|b| files::download(&format!("{name}.{ext}"), &b));
            let (tx, done) = channel();
            let _ = tx.send(r);
            self.job = Some(Job { progress: Default::default(), cancel: Default::default(), done, path: None });
        }
    }

    pub fn poll_job(&mut self, _ctx: &egui::Context) {
        let Some(j) = &self.job else { return };
        let r = match j.done.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => Err("export stopped unexpectedly".into()),
        };
        let path = j.path.clone();
        self.job = None;
        match r {
            Ok(()) => {
                let name = path.and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
                self.say(ui::t1("msg.exported", name), false);
            }
            Err(e) if e == "cancelled" => {}
            Err(e) => self.say(ui::t1("msg.failed", e), true),
        }
    }

    pub fn job_window(&mut self, ctx: &egui::Context) {
        let Some(j) = &self.job else { return };
        let v = j.progress.load(Ordering::Relaxed) as f32 / 1000.0;
        egui::Modal::new(egui::Id::unique("job")).show(ctx, |ui| {
            ui.set_width(300.0);
            ui::col(ui, |ui| {
                ui::strong(ui, &raw("exp.working"));
                ui.add(egui::ProgressBar::new(v).show_percentage());
                if ui.button(t("ui.cancel")).clicked() {
                    j.cancel.store(true, Ordering::Relaxed);
                }
            });
        });
    }
}

/// Turn, tilt, distance and target as in `0.6,0.3,40,30,5` (radians and metres).
pub fn parse_camera(s: &str) -> Option<Camera> {
    let n: Vec<f32> = s.split(',').filter_map(|x| x.parse().ok()).collect();
    let [yaw, pitch, dist, x, y] = n[..] else { return None };
    Some(Camera { target: tactical_board_core::geom::pt(x, y), yaw, pitch, dist, ..Default::default() })
}

/// Command line: `tactical-board --export board.mp4 project.tboard [board number] [3d | cam=…] [plain]`.
/// `plain` leaves the captions out.
#[cfg(not(target_arch = "wasm32"))]
pub fn command_line(out: &str, input: &str, board: usize, extra: &[String]) -> Result<(), String> {
    let text = std::fs::read_to_string(input).map_err(|e| e.to_string())?;
    let project = Project::from_json(&text).map_err(|e| e.to_string())?;
    if board >= project.boards.len() {
        return Err(format!("the project has {} boards", project.boards.len()));
    }
    let format = match std::path::Path::new(out).extension().and_then(|e| e.to_str()) {
        Some("png") => Format::Png,
        Some("gif") => Format::Gif,
        Some("mp4") => Format::Mp4,
        Some("pdf") => Format::PdfBoards,
        _ => return Err("use .png, .gif, .mp4 or .pdf".into()),
    };
    let form = ExportForm { format, size: if format == Format::Gif { 5 } else { 1 }, fps: 30, use_camera: false, captions: !extra.iter().any(|a| a == "plain"), all: true };
    let camera = extra.iter().find_map(|a| match a.strip_prefix("cam=") {
        Some(c) => parse_camera(c),
        None => (a == "3d").then(|| Camera::preset(tactical_board_core::view::Preset::Tactical, &project.boards[board])),
    });
    let order = Order { project, form, board, frame: 0, team: 0, session: 0, camera };
    files::write(std::path::Path::new(out), &order.make(&mut |_| true)?)
}
