//! Drives the real interface with simulated mouse and keyboard input, without a window.
use crate::app::{App, Dialog, Page, Tool};
use crate::canvas::Drag;
use crate::ui;
use eframe::App as _;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use tactical_board_core::anim;
use tactical_board_core::geom::{Pt, pt};
use tactical_board_core::i18n::Lang;
use tactical_board_core::model::*;
use tactical_board_core::sports::Sport;
use tactical_board_core::view::P3;

struct Rig {
    ctx: egui::Context,
    app: App,
    frame: eframe::Frame,
    time: f64,
    keys: Modifiers,
    copied: String,
}

impl Rig {
    fn new() -> Rig {
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let app = App::start(&cc, None, false);
        ui::set_lang(Lang::En);
        let mut r = Rig { ctx, app, frame: eframe::Frame::_new_kittest(), time: 0.0, keys: Modifiers::NONE, copied: String::new() };
        r.app.page = Page::Board;
        r.app.load(Project::new("Test", Sport::Football, ["Red", "Blue"]), None);
        r.app.project.boards = vec![Board::new(1, "A", Sport::Football, false)];
        r.idle(3);
        r
    }
    fn run(&mut self, mut events: Vec<Event>) {
        events.insert(0, Event::ModifiersChanged(self.keys));
        self.time += 0.05;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 840.0))),
            time: Some(self.time),
            focused: true,
            events,
            ..Default::default()
        };
        let (app, frame) = (&mut self.app, &mut self.frame);
        let mut out = self.ctx.run_ui(input, |ui| app.ui(ui, frame));
        out.textures_delta.clear();
        for c in out.platform_output.commands {
            if let egui::OutputCommand::CopyText(s) = c {
                self.copied = s;
            }
        }
    }
    fn idle(&mut self, n: usize) {
        (0..n).for_each(|_| self.run(vec![]));
    }
    fn screen(&self, p: Pt) -> Pos2 {
        let a = self.app.area;
        let live = anim::still(self.app.b(), self.app.frame);
        let s = self.app.view(a.width(), a.height(), &live).project(P3::on(p, 0.0)).expect("on screen").p;
        pos2(a.min.x + s.x, a.min.y + s.y)
    }
    fn button(&mut self, pos: Pos2, pressed: bool) {
        let modifiers = self.keys;
        self.run(vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers }]);
    }
    fn click_at(&mut self, p: Pos2) {
        self.run(vec![Event::PointerMoved(p)]);
        self.button(p, true);
        self.button(p, false);
        // Long enough apart not to count as a double-click.
        self.idle(12);
    }
    fn click(&mut self, p: Pt) {
        self.click_at(self.screen(p));
    }
    fn drag(&mut self, a: Pt, b: Pt) {
        let (a, b) = (self.screen(a), self.screen(b));
        self.run(vec![Event::PointerMoved(a)]);
        self.button(a, true);
        for i in 1..=6 {
            self.run(vec![Event::PointerMoved(a.lerp(b, i as f32 / 6.0))]);
        }
        self.button(b, false);
        self.idle(3);
    }
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.keys = if pressed { modifiers } else { Modifiers::NONE };
            self.run(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
        }
        self.idle(2);
    }
    fn at(&self, id: Id) -> Pt {
        anim::still(self.app.b(), self.app.frame)[&id].pos
    }
    fn count(&self) -> usize {
        self.app.b().objects.len()
    }
}

fn near(a: Pt, b: Pt) {
    assert!(a.dist(b) < 0.4, "{a:?} is not at {b:?}");
}

#[test]
fn players_are_placed_moved_undone_and_redone() {
    let mut r = Rig::new();
    r.key(Key::P, Modifiers::NONE);
    assert_eq!(r.app.tool, Tool::Player(0));
    r.click(pt(-20.0, 5.0));
    r.click(pt(-10.0, -5.0));
    assert_eq!(r.count(), 2);
    let numbers: Vec<u16> = r.app.b().objects.iter().filter_map(|o| if let Kind::Player { number, .. } = o.kind { Some(number) } else { None }).collect();
    assert_ne!(numbers[0], numbers[1], "each new player gets the next free number");
    r.key(Key::V, Modifiers::NONE);
    r.drag(pt(-20.0, 5.0), pt(12.0, 14.0));
    near(r.at(1), pt(12.0, 14.0));
    r.key(Key::Z, Modifiers::COMMAND);
    near(r.at(1), pt(-20.0, 5.0));
    r.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(r.count(), 1);
    r.key(Key::Y, Modifiers::COMMAND);
    r.key(Key::Y, Modifiers::COMMAND);
    near(r.at(1), pt(12.0, 14.0));
    assert!(r.app.dirty);
}

#[test]
fn a_ball_dropped_on_a_player_is_carried() {
    let mut r = Rig::new();
    r.key(Key::P, Modifiers::NONE);
    r.click(pt(0.0, 0.0));
    r.key(Key::B, Modifiers::NONE);
    r.click(pt(20.0, 10.0));
    r.drag(pt(20.0, 10.0), pt(0.3, 0.2));
    assert_eq!(r.app.b().state(0, 2).owner, Some(1));
    r.app.sel.clear();
    r.drag(pt(-0.6, 0.0), pt(-30.6, 0.0));
    near(r.at(1), pt(-30.0, 0.0));
    assert!(r.at(2).dist(pt(-30.0, 0.0)) < 3.0, "the ball came along");
}

#[test]
fn shapes_are_drawn_with_the_mouse() {
    let mut r = Rig::new();
    r.key(Key::L, Modifiers::NONE);
    r.drag(pt(-20.0, 0.0), pt(10.0, 5.0));
    let Kind::Draw { points, stroke, .. } = &r.app.b().objects[0].kind else { panic!() };
    assert!(points.len() == 2 && stroke.end == Tip::Arrow);
    near(points[1], pt(30.0, 5.0));
    assert_eq!(r.app.tool, Tool::Select, "back to the select tool after one line");

    r.key(Key::E, Modifiers::NONE);
    r.keys = Modifiers::SHIFT;
    r.drag(pt(0.0, -20.0), pt(10.0, -14.0));
    r.keys = Modifiers::NONE;
    let Kind::Draw { points, .. } = &r.app.b().objects[1].kind else { panic!() };
    near(points[1], pt(10.0, 10.0));

    r.key(Key::G, Modifiers::NONE);
    for p in [pt(-30.0, 10.0), pt(-20.0, 10.0), pt(-20.0, 20.0)] {
        r.click(p);
    }
    assert!(matches!(&r.app.drag, Drag::Poly(p) if p.len() == 3));
    r.key(Key::Enter, Modifiers::NONE);
    assert_eq!(r.count(), 3);
    r.key(Key::Delete, Modifiers::NONE);
    assert_eq!(r.count(), 2);
}

#[test]
fn connected_players_stay_connected() {
    let mut r = Rig::new();
    r.key(Key::P, Modifiers::NONE);
    let at = [pt(-20.0, -10.0), pt(-20.0, 10.0), pt(-5.0, 0.0)];
    at.iter().for_each(|p| r.click(*p));
    r.key(Key::K, Modifiers::NONE);
    at.iter().for_each(|p| r.click(*p));
    r.click(at[0]);
    let Kind::Link { ids, closed, .. } = &r.app.b().objects[3].kind else { panic!() };
    assert!(*closed && ids.len() == 3);
    r.app.sel = vec![1];
    r.key(Key::Delete, Modifiers::NONE);
    if let Some(Kind::Link { ids, .. }) = r.app.b().objects.last().map(|o| &o.kind) {
        assert!(!ids.contains(&1));
    }
    r.idle(2);
}

#[test]
fn box_selection_copy_and_paste() {
    let mut r = Rig::new();
    r.key(Key::P, Modifiers::NONE);
    [pt(-20.0, -10.0), pt(-15.0, 5.0), pt(30.0, 0.0)].iter().for_each(|p| r.click(*p));
    r.key(Key::V, Modifiers::NONE);
    r.drag(pt(-30.0, -20.0), pt(-5.0, 20.0));
    assert_eq!(r.app.sel, [1, 2]);
    r.run(vec![Event::Copy]);
    let s = r.copied.clone();
    r.run(vec![Event::Paste(s)]);
    assert_eq!((r.count(), r.app.sel.len()), (5, 2));
    r.run(vec![Event::Paste("hello".into())]);
    assert_eq!(r.count(), 5, "other text is ignored");
    r.app.sel = vec![3];
    r.app.bm().object_mut(3).unwrap().locked = true;
    r.key(Key::Delete, Modifiers::NONE);
    assert_eq!(r.count(), 5, "locked objects stay");
}

/// Sends what a touch screen sends: touches, with the first finger also acting as the mouse.
fn touch(r: &mut Rig, fingers: &[(u64, Pos2)], phase: egui::TouchPhase) {
    use egui::TouchPhase::*;
    let mut events = vec![];
    for (id, pos) in fingers {
        events.push(Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId::from(*id), phase, pos: *pos, force: None });
        if *id == 1 {
            events.push(Event::PointerMoved(*pos));
            let pressed = phase == Start;
            if phase != Move {
                events.push(Event::PointerButton { pos: *pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
            }
            if phase == End {
                events.push(Event::PointerGone);
            }
        }
    }
    r.run(events);
}

#[test]
fn fingers_move_players_and_two_fingers_move_the_view() {
    use egui::TouchPhase::*;
    let mut r = Rig::new();
    r.key(Key::P, Modifiers::NONE);
    let a = r.screen(pt(-20.0, 5.0));
    touch(&mut r, &[(1, a)], Start);
    touch(&mut r, &[(1, a)], End);
    r.idle(12);
    assert_eq!(r.count(), 1, "a tap places a player");
    r.key(Key::V, Modifiers::NONE);

    let b = r.screen(pt(0.0, 10.0));
    touch(&mut r, &[(1, a)], Start);
    for i in 1..=6 {
        touch(&mut r, &[(1, a.lerp(b, i as f32 / 6.0))], Move);
    }
    touch(&mut r, &[(1, b)], End);
    r.idle(3);
    near(r.at(1), pt(0.0, 10.0));

    // One finger lands on the player and moves a little before the second arrives.
    let (zoom, far) = (r.app.zoom, b + vec2(120.0, 0.0));
    touch(&mut r, &[(1, b)], Start);
    touch(&mut r, &[(1, b - vec2(20.0, 0.0))], Move);
    touch(&mut r, &[(2, far)], Start);
    for i in 1..=6 {
        let d = vec2(10.0 * i as f32, 0.0);
        touch(&mut r, &[(1, b - vec2(20.0, 0.0) - d), (2, far + d)], Move);
    }
    touch(&mut r, &[(2, far + vec2(60.0, 0.0))], End);
    touch(&mut r, &[(1, b - vec2(140.0, 0.0))], Move);
    touch(&mut r, &[(1, b - vec2(140.0, 0.0))], End);
    r.idle(3);
    assert!(r.app.zoom > zoom * 1.4, "spreading two fingers zooms in: {}", r.app.zoom);
    near(r.at(1), pt(0.0, 10.0));
    assert_eq!(r.count(), 1);

    // Both fingers together slide the pitch.
    let (pan, zoom) = (r.app.pan, r.app.zoom);
    touch(&mut r, &[(1, b)], Start);
    touch(&mut r, &[(2, far)], Start);
    for i in 1..=6 {
        let d = vec2(0.0, 10.0 * i as f32);
        touch(&mut r, &[(1, b + d), (2, far + d)], Move);
    }
    touch(&mut r, &[(1, b), (2, far)], End);
    r.idle(3);
    assert!((r.app.pan.y - pan.y - 60.0).abs() < 12.0 && (r.app.zoom / zoom - 1.0).abs() < 0.02, "{:?} {:?}", pan, r.app.pan);
    near(r.at(1), pt(0.0, 10.0));
}

#[test]
fn frames_bends_and_playback() {
    let mut r = Rig::new();
    r.app.bm().animated = true;
    r.key(Key::P, Modifiers::NONE);
    r.click(pt(-30.0, 0.0));
    r.key(Key::V, Modifiers::NONE);
    let n = r.app.bm().add_frame(0);
    r.app.go_frame(n);
    r.idle(2);
    r.drag(pt(-30.0, 0.0), pt(10.0, 0.0));
    near(r.at(1), pt(10.0, 0.0));
    r.key(Key::PageUp, Modifiers::NONE);
    near(r.at(1), pt(-30.0, 0.0));
    r.key(Key::PageDown, Modifiers::NONE);
    r.app.sel = vec![1];
    r.drag(pt(-10.0, 0.0), pt(-10.0, 15.0));
    assert_eq!(r.app.b().state(1, 1).via.len(), 1, "dragging the middle of a path bends it");
    near(r.app.b().state(1, 1).via[0], pt(-10.0, 15.0));

    r.app.looping = false;
    r.app.time = 0.0;
    r.key(Key::Space, Modifiers::NONE);
    assert!(r.app.playing);
    r.idle(200);
    assert!(!r.app.playing && r.app.frame == 1, "stops on the last frame");
}

#[test]
fn every_page_draws_in_every_language() {
    let mut r = Rig::new();
    for l in Lang::ALL {
        ui::set_lang(l);
        r.app.load(tactical_board_core::samples::demo(Sport::Handball, ui::raw), None);
        for page in [Page::Board, Page::Teams, Page::Sessions, Page::Library, Page::Learn] {
            r.app.page = page;
            r.idle(2);
            assert!(!r.app.dirty, "opening {page:?} changes nothing");
        }
        r.app.page = Page::Board;
        for sel in 1..=20 {
            r.app.show_board(2);
            r.app.sel = vec![sel];
            r.idle(1);
            let kind = r.app.b().object(sel).map(|o| o.kind.clone());
            assert!(!r.app.dirty, "selecting {kind:?} changes nothing");
        }
        r.app.dialog = Dialog::Settings;
        r.idle(2);
        r.app.dialog = Dialog::Export(crate::export::ExportForm::new(&r.app));
        r.idle(2);
        r.app.dialog = Dialog::None;
    }
    assert!(!r.app.dirty, "looking around changes nothing");
}

#[test]
fn every_sport_draws_in_3d() {
    let mut r = Rig::new();
    for s in Sport::ALL {
        r.app.load(tactical_board_core::samples::demo(s, ui::raw), None);
        for b in 0..3 {
            r.app.show_board(b);
            r.app.view3d = true;
            r.idle(1);
        }
        r.app.show_board(1);
        r.app.eye = r.app.b().objects.first().map(|o| o.id);
        r.idle(1);
    }
}

#[test]
fn arabic_is_typed_with_a_correct_caret() {
    let ctx = egui::Context::default();
    ui::install_fonts(&ctx);
    let mut s = String::new();
    let mut time = 0.0;
    let mut rect = egui::Rect::ZERO;
    let mut run = |events: Vec<Event>, s: &mut String| {
        time += 0.3;
        let input = egui::RawInput { events, time: Some(time), focused: true, ..Default::default() };
        let mut o = ctx.run_ui(input, |ui| {
            ui.set_max_width(300.0);
            rect = ui::edit(ui, s, 1, "").rect;
        });
        o.textures_delta.clear();
        rect
    };
    let r = run(vec![], &mut s);
    let press = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    let key = |key| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    let c = r.center();
    run(vec![Event::PointerMoved(c), press(c, true)], &mut s);
    run(vec![press(c, false)], &mut s);
    run(vec![Event::Text("سلام".into())], &mut s);
    // To the right on screen is backwards in Arabic.
    run(vec![key(Key::ArrowRight)], &mut s);
    run(vec![Event::Text("X".into())], &mut s);
    assert_eq!(s, "سلاXم");
    run(vec![key(Key::Backspace)], &mut s);
    // Clicking at the right edge puts the caret before the first letter.
    let edge = r.right_center() - vec2(3.0, 0.0);
    run(vec![Event::PointerMoved(edge), press(edge, true)], &mut s);
    run(vec![press(edge, false)], &mut s);
    run(vec![Event::Text("1".into())], &mut s);
    assert_eq!(s, "1سلام");
}
