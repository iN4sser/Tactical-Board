//! Look and feel: colours, fonts, translated text and small shared widgets.
use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use tactical_board_core::i18n::{Lang, tr};
use tactical_board_core::text;

#[cfg(not(test))]
static LANG: AtomicU8 = AtomicU8::new(0);
// Tests run side by side, and one of them switches languages.
#[cfg(test)]
thread_local!(static LANG: AtomicU8 = const { AtomicU8::new(0) });

pub fn set_lang(l: Lang) {
    #[cfg(not(test))]
    LANG.store(l as u8, Ordering::Relaxed);
    #[cfg(test)]
    LANG.with(|v| v.store(l as u8, Ordering::Relaxed));
}
pub fn lang() -> Lang {
    #[cfg(not(test))]
    let l = LANG.load(Ordering::Relaxed);
    #[cfg(test)]
    let l = LANG.with(|v| v.load(Ordering::Relaxed));
    Lang::ALL[l as usize]
}
pub fn rtl() -> bool {
    lang().rtl()
}
/// Translated text, ready for a single-line widget.
pub fn t(key: &str) -> String {
    text::visual(&tr(lang(), key))
}
/// Translated text in logical order, for documents and stored names.
pub fn raw(key: &str) -> String {
    tr(lang(), key)
}
pub fn t1(key: &str, arg: impl std::fmt::Display) -> String {
    text::visual(&tr(lang(), key).replacen("{}", &arg.to_string(), 1))
}
/// Any user text shown in a label.
pub fn show(s: &str) -> String {
    text::visual(s)
}

pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}
pub fn cond() -> FontFamily {
    FontFamily::Name("cond".into())
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut f = FontDefinitions::empty();
    for (n, d) in [
        ("latin", text::LATIN),
        ("latin-bold", text::LATIN_BOLD),
        ("cond", text::CONDENSED),
        ("arabic", text::ARABIC),
        ("arabic-bold", text::ARABIC_BOLD),
    ] {
        f.font_data.insert(n.into(), Arc::new(FontData::from_static(d)));
    }
    let fam = |a: &str, b: &str| vec![a.to_string(), b.to_string()];
    f.families.insert(FontFamily::Proportional, fam("latin", "arabic"));
    f.families.insert(FontFamily::Monospace, fam("latin", "arabic"));
    f.families.insert(bold(), fam("latin-bold", "arabic-bold"));
    f.families.insert(cond(), fam("cond", "arabic-bold"));
    ctx.set_fonts(f);
}

/// Training-cone orange on cool paper greys; the pitch supplies the rest of the colour.
#[derive(Clone, Copy)]
pub struct Palette {
    pub back: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub ink: Color32,
    pub soft: Color32,
    pub line: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
}

pub fn palette(dark: bool) -> Palette {
    let c = Color32::from_rgb;
    if dark {
        Palette {
            back: c(16, 23, 26),
            panel: c(25, 34, 38),
            raised: c(40, 52, 57),
            ink: c(232, 239, 238),
            soft: c(157, 174, 177),
            line: c(52, 66, 71),
            accent: c(255, 128, 66),
            on_accent: c(33, 14, 4),
        }
    } else {
        Palette {
            back: c(224, 230, 229),
            panel: c(247, 249, 249),
            raised: c(230, 236, 235),
            ink: c(22, 38, 43),
            soft: c(82, 100, 105),
            line: c(205, 214, 212),
            accent: c(201, 66, 14),
            on_accent: Color32::WHITE,
        }
    }
}
pub fn pal(ui: &Ui) -> Palette {
    palette(ui.visuals().dark_mode)
}

pub fn install_theme(ctx: &egui::Context, dark: bool) {
    let p = palette(dark);
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.global_style_mut(|s| {
        let v = &mut s.visuals;
        *v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = p.panel;
        v.window_fill = p.panel;
        v.extreme_bg_color = if dark { p.back } else { Color32::WHITE };
        v.faint_bg_color = p.raised;
        v.window_stroke = Stroke::new(1.0, p.line);
        v.window_corner_radius = CornerRadius::same(8);
        v.menu_corner_radius = CornerRadius::same(6);
        v.hyperlink_color = p.accent;
        v.selection.bg_fill = if dark { p.accent.gamma_multiply(0.45) } else { Color32::from_rgb(255, 214, 192) };
        v.selection.stroke = Stroke::new(1.0, p.ink);
        let r = CornerRadius::same(5);
        for (w, fill, line) in [
            (&mut v.widgets.noninteractive, p.panel, p.line),
            (&mut v.widgets.inactive, p.raised, p.raised),
            (&mut v.widgets.hovered, p.raised, p.accent),
            (&mut v.widgets.active, p.line, p.accent),
            (&mut v.widgets.open, p.raised, p.line),
        ] {
            w.corner_radius = r;
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::new(1.0, line);
            w.fg_stroke = Stroke::new(1.0, p.ink);
            w.expansion = 0.0;
        }
        s.spacing.item_spacing = vec2(8.0, 7.0);
        s.spacing.button_padding = vec2(10.0, 5.0);
        s.spacing.interact_size.y = 26.0;
        s.spacing.icon_width = 16.0;
        use egui::TextStyle::*;
        s.text_styles = [
            (Small, FontId::proportional(12.0)),
            (Body, FontId::proportional(14.5)),
            (Button, FontId::proportional(14.5)),
            (Monospace, FontId::proportional(14.0)),
            (Heading, FontId::new(23.0, cond())),
        ]
        .into();
    });
}

/// The illustrated guide on the project's website, in the current language.
pub fn guide_url() -> String {
    let l = lang();
    let dir = if l == Lang::En { String::new() } else { format!("{}/", l.code()) };
    format!("{}{dir}learn/", tactical_board_core::release::SITE)
}

/// Column that starts on the reading side.
pub fn col<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let a = if rtl() { egui::Align::Max } else { egui::Align::Min };
    ui.with_layout(egui::Layout::top_down(a), add).inner
}

/// Check box with the box on the reading side.
pub fn check(ui: &mut Ui, on: &mut bool, label: String) -> Response {
    if !rtl() {
        return ui.checkbox(on, label);
    }
    row(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let r = ui.checkbox(on, "");
        let name = label.clone();
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::CheckBox, true, &name));
        let l = ui.add(egui::Label::new(label).sense(Sense::click()));
        if l.clicked() {
            *on = !*on;
        }
        r | l
    })
}

/// Row that flows in reading direction.
pub fn row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let l = if rtl() {
        egui::Layout::right_to_left(egui::Align::Center)
    } else {
        egui::Layout::left_to_right(egui::Align::Center)
    };
    let size = vec2(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(size, l, add).inner
}

pub fn wrap_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let l = if rtl() {
        egui::Layout::right_to_left(egui::Align::Min)
    } else {
        egui::Layout::left_to_right(egui::Align::Min)
    };
    let size = vec2(ui.available_width(), 0.0);
    ui.allocate_ui_with_layout(size, l.with_main_wrap(true), add).inner
}

pub fn heading(ui: &mut Ui, s: &str) {
    let c = pal(ui).ink;
    ui.label(egui::RichText::new(show(s)).font(FontId::new(23.0, cond())).color(c));
}
pub fn strong(ui: &mut Ui, s: &str) -> Response {
    let c = pal(ui).ink;
    ui.label(egui::RichText::new(show(s)).font(FontId::new(14.5, bold())).color(c))
}

/// Wrapped paragraph; Arabic lines are broken before reordering.
pub fn para(ui: &mut Ui, s: &str, size: f32, color: Color32) {
    let w = ui.available_width().max(60.0);
    if s.chars().any(|c| ('\u{0590}'..='\u{08FF}').contains(&c)) {
        for l in text::wrap(s, text::Font::Regular, size, w - 6.0) {
            ui.label(egui::RichText::new(show(&l)).size(size).color(color));
        }
    } else {
        ui.add(egui::Label::new(egui::RichText::new(s).size(size).color(color)).wrap());
    }
}
pub fn hint(ui: &mut Ui, key: &str) {
    let c = pal(ui).soft;
    para(ui, &raw(key), 13.0, c);
}

pub fn field(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    row(ui, |ui| {
        let c = pal(ui).soft;
        let w = (ui.available_width() * 0.42).min(150.0);
        let (rect, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
        let (at, al) = if rtl() { (rect.right_center(), egui::Align2::RIGHT_CENTER) } else { (rect.left_center(), egui::Align2::LEFT_CENTER) };
        ui.painter().with_clip_rect(rect).text(at, al, t(label), FontId::proportional(13.5), c);
        // Controls start level with the label, however tall they are.
        ui.spacing_mut().interact_size.y = 26.0;
        add(ui);
    });
}

/// Text box that also handles right-to-left text: egui lays words out left to
/// right, so the finished layout, the caret and mouse clicks are corrected here.
pub fn edit(ui: &mut Ui, s: &mut String, lines: usize, hint: &str) -> Response {
    let id = ui.next_auto_id().with("edit");
    let w = ui.available_width();
    let right = if s.is_empty() { rtl() } else { text::is_rtl(s) };
    let (font, ink) = (egui::TextStyle::Body.resolve(ui.style()), pal(ui).ink);
    if right && ui.memory(|m| m.has_focus(id)) {
        // The left arrow key moves to the left on screen, which is forwards in Arabic.
        ui.input_mut(|i| {
            for e in &mut i.events {
                if let egui::Event::Key { key, .. } = e {
                    if *key == egui::Key::ArrowLeft {
                        *key = egui::Key::ArrowRight;
                    } else if *key == egui::Key::ArrowRight {
                        *key = egui::Key::ArrowLeft;
                    }
                }
            }
        });
    }
    let mut layout = move |ui: &Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
        let t = buf.as_str().to_string();
        if t.chars().any(text::is_arabic) {
            let lay = |s: &str| ui.fonts_mut(|f| f.layout_no_wrap(s.to_string(), font.clone(), ink));
            return right_to_left(&t, if lines > 1 { wrap } else { f32::INFINITY }, &lay);
        }
        let mut job = if lines > 1 {
            egui::text::LayoutJob::simple(t, font.clone(), ink, wrap)
        } else {
            egui::text::LayoutJob::simple_singleline(t, font.clone(), ink)
        };
        job.halign = egui::Align::Min;
        ui.fonts_mut(|f| f.layout_job(job))
    };
    let e = if lines > 1 { egui::TextEdit::multiline(s).desired_rows(lines) } else { egui::TextEdit::singleline(s) };
    let e = e.id(id).hint_text(hint.to_string()).desired_width(w).char_limit(4000).layouter(&mut layout);
    let e = e.align(if right { egui::Align2::RIGHT_TOP } else { egui::Align2::LEFT_TOP });
    let mut out = ui
        .scope(|ui| {
            if right {
                ui.visuals_mut().selection.stroke.color = ink;
            }
            e.show(ui)
        })
        .inner;
    let r = out.response.response.clone();
    if right
        && r.is_pointer_button_down_on()
        && let Some(p) = r.interact_pointer_pos()
    {
        let at = caret_at(&out.galley, p - out.galley_pos);
        let anchor = id.with("anchor");
        if ui.input(|i| i.pointer.primary_pressed()) {
            ui.data_mut(|d| d.insert_temp(anchor, at));
        }
        let from = ui.data(|d| d.get_temp(anchor)).unwrap_or(at);
        let c = |i: usize| egui::text::CCursor::new(i);
        let range = if r.double_clicked() || r.triple_clicked() { (0, s.chars().count()) } else { (from, at) };
        out.state.cursor.set_char_range(Some(egui::text::CCursorRange::two(c(range.0), c(range.1))));
        out.state.store(ui.ctx(), id);
        ui.ctx().request_repaint();
    }
    r
}

/// Character index closest to a point in a laid out text.
fn caret_at(g: &egui::Galley, p: egui::Vec2) -> usize {
    let mut start = 0;
    for (n, row) in g.rows.iter().enumerate() {
        let len = row.glyphs.len();
        if p.y < row.pos.y + row.size.y || n + 1 == g.rows.len() {
            let x = |i: usize| row.pos.x + row.glyphs.get(i).map_or(row.size.x, |g| g.pos.x);
            return start + (0..=len).rev().min_by(|a, b| (x(*a) - p.x).abs().total_cmp(&(x(*b) - p.x).abs())).unwrap_or(0);
        }
        start += len + row.ends_with_newline as usize;
    }
    0
}

/// Lay out text that contains Arabic. egui shapes single words well, so each word is
/// taken from egui and the lines, word order and caret positions are built here.
fn right_to_left(text: &str, wrap: f32, lay: &dyn Fn(&str) -> std::sync::Arc<egui::Galley>) -> std::sync::Arc<egui::Galley> {
    use std::sync::Arc;
    use tactical_board_core::text::{base_directions, mirror, visual_units};
    let mut g = (*lay("x")).clone();
    let (row0, blank) = (g.rows[0].clone(), g.rows[0].glyphs[0]);
    let height = row0.row.size.y;
    let mut lines: Vec<(String, bool, bool)> = vec![];
    for (line, base) in text.split('\n').zip(base_directions(text)) {
        let (mut cur, mut w) = (String::new(), 0.0);
        for word in line.split_inclusive(' ') {
            let ww = lay(word.trim_end()).rect.width();
            if w + ww > wrap && !cur.is_empty() {
                lines.push((std::mem::take(&mut cur), base, false));
                w = 0.0;
            }
            w += ww + if word.ends_with(' ') { lay(" ").rect.width() } else { 0.0 };
            cur.push_str(word);
        }
        lines.push((cur, base, true));
    }
    if let Some(l) = lines.last_mut() {
        l.2 = false;
    }
    g.rows.clear();
    let mut widths = vec![];
    for (n, (line, base, newline)) in lines.iter().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        // For every character: caret position, width and the glyph pictures that belong to it.
        let mut place: Vec<(f32, f32, Vec<[egui::epaint::Vertex; 4]>)> = vec![Default::default(); chars.len()];
        let mut x = 0.0;
        for (unit, flipped) in visual_units(line, *base) {
            let shown = |c: char| if flipped { mirror(c) } else { c };
            let word: String = chars[unit.clone()].iter().map(|c| shown(*c)).collect();
            let laid = lay(&word);
            let row = &laid.rows[0].row;
            let real: Vec<_> = row.glyphs.iter().filter(|g| g.advance_width > 0.0 || !g.uv_rect.is_nothing()).collect();
            let mut order: Vec<usize> = (0..real.len()).collect();
            if flipped {
                order.reverse();
            }
            let mut next = order.into_iter().peekable();
            let mut caret = if flipped { x + row.size.x } else { x };
            let mut last = unit.start;
            let mut take = |i: usize, k: usize, caret: &mut f32| {
                let q = real[k];
                if !q.uv_rect.is_nothing() {
                    let v = q.first_vertex as usize;
                    let mut quad: [egui::epaint::Vertex; 4] = row.visuals.mesh.vertices[v..v + 4].try_into().expect("four corners");
                    quad.iter_mut().for_each(|v| v.pos.x += x);
                    place[i].2.push(quad);
                }
                place[i].1 += q.advance_width;
                *caret += if flipped { -q.advance_width } else { q.advance_width };
            };
            let mut carets = vec![];
            for i in unit.clone() {
                carets.push(caret);
                // Letters joined into one glyph share it; the later ones get no width.
                if next.peek().is_some_and(|k| real[*k].chr == shown(chars[i])) {
                    take(i, next.next().unwrap_or(0), &mut caret);
                    last = i;
                }
            }
            for k in next {
                take(last, k, &mut caret);
            }
            for (i, c) in unit.zip(carets) {
                place[i].0 = c;
            }
            x += row.size.x;
        }
        let mut placed = row0.clone();
        let row = Arc::make_mut(&mut placed.row);
        row.glyphs.clear();
        let mut mesh = egui::Mesh::default();
        for (c, (caret, w, quads)) in chars.iter().zip(place) {
            let mut q = blank;
            q.chr = *c;
            q.pos.x = caret;
            q.advance_width = w;
            q.first_vertex = mesh.vertices.len() as u32;
            for quad in quads {
                let i = mesh.vertices.len() as u32;
                mesh.add_triangle(i, i + 1, i + 2);
                mesh.add_triangle(i + 2, i + 1, i + 3);
                mesh.vertices.extend(quad);
            }
            row.glyphs.push(q);
        }
        // The caret after the last letter stands at the left end of a right-to-left line.
        row.size.x = if *base { 0.0 } else { x };
        row.visuals.mesh_bounds = mesh.calc_bounds();
        row.visuals.glyph_index_start = 0;
        row.visuals.glyph_vertex_range = 0..mesh.vertices.len();
        row.visuals.mesh = mesh;
        placed.pos = egui::pos2(0.0, n as f32 * height);
        placed.ends_with_newline = *newline;
        widths.push(x);
        g.rows.push(placed);
    }
    let full = widths.iter().copied().fold(0.0, f32::max);
    for ((row, w), l) in g.rows.iter_mut().zip(&widths).zip(&lines) {
        if l.1 {
            row.pos.x = full - w;
        }
    }
    g.rect = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(full, height * lines.len() as f32));
    g.mesh_bounds = g.rows.iter().fold(egui::Rect::NOTHING, |a, r| a | r.row.visuals.mesh_bounds.translate(r.pos.to_vec2()));
    g.num_vertices = g.rows.iter().map(|r| r.row.visuals.mesh.vertices.len()).sum();
    g.num_indices = g.rows.iter().map(|r| r.row.visuals.mesh.indices.len()).sum();
    let mut job = (*g.job).clone();
    job.text = text.into();
    job.sections[0].byte_range = Default::default();
    job.sections[0].byte_range.end = text.len().into();
    g.job = Arc::new(job);
    Arc::new(g)
}

pub fn labelled(ui: &mut Ui, label: &str, s: &mut String, lines: usize) -> Response {
    let c = pal(ui).soft;
    ui.label(egui::RichText::new(t(label)).size(13.0).color(c));
    edit(ui, s, lines, "")
}

pub fn color(ui: &mut Ui, c: &mut tactical_board_core::model::Color) -> Response {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.x = 32.0;
        // The picker rounds see-through colours, so keep the original until the user picks.
        let mut picked = c.0;
        let r = ui.color_edit_button_srgba_unmultiplied(&mut picked);
        if r.changed() {
            c.0 = picked;
        }
        r
    })
    .inner
}

/// Row of ready-made colours plus a free picker.
pub fn swatches(ui: &mut Ui, c: &mut tactical_board_core::model::Color) {
    let set = [[255, 255, 255], [250, 214, 60], [240, 110, 36], [214, 40, 40], [40, 110, 200], [36, 150, 84], [20, 26, 30]];
    wrap_row(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        for s in set {
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
            let on = c.0[..3] == s;
            let p = pal(ui);
            ui.painter().circle_filled(r.center(), 9.0, Color32::from_rgb(s[0], s[1], s[2]));
            let line = if on { Stroke::new(2.5, p.accent) } else { Stroke::new(1.0, p.line) };
            ui.painter().circle_stroke(r.center(), 10.0, line);
            if resp.clicked() {
                c.0[..3].copy_from_slice(&s);
            }
        }
        color(ui, c);
    });
}

pub fn pick<T: Copy + PartialEq>(ui: &mut Ui, id: &str, v: &mut T, all: &[T], key: impl Fn(T) -> String) -> bool {
    let before = *v;
    let w = ui.available_width().min(190.0);
    egui::ComboBox::from_id_salt(id).width(w - 8.0).selected_text(key(*v)).height(420.0).show_ui(ui, |ui| {
        col(ui, |ui| {
            for a in all {
                ui.selectable_value(v, *a, key(*a));
            }
        });
    });
    *v != before
}

/// Buttons joined into one choice.
pub fn segments<T: Copy + PartialEq>(ui: &mut Ui, v: &mut T, all: &[(T, String)]) -> bool {
    let before = *v;
    ui.spacing_mut().item_spacing.y = 4.0;
    wrap_row(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for (a, s) in all {
            if chip(ui, s, *v == *a).clicked() {
                *v = *a;
            }
        }
    });
    *v != before
}
pub fn chip(ui: &mut Ui, s: &str, on: bool) -> Response {
    let p = pal(ui);
    let (fill, ink) = if on { (p.ink, p.panel) } else { (p.raised, p.ink) };
    ui.add(egui::Button::new(egui::RichText::new(s).size(13.5).color(ink)).fill(fill).min_size(vec2(26.0, 26.0)))
}
pub fn primary(ui: &mut Ui, s: &str) -> Response {
    let p = pal(ui);
    ui.add(egui::Button::new(egui::RichText::new(s).font(FontId::new(14.5, bold())).color(p.on_accent)).fill(p.accent))
}

pub fn section(ui: &mut Ui, key: &str, open: bool, add: impl FnOnce(&mut Ui)) {
    let p = pal(ui);
    ui.add_space(2.0);
    let id = ui.make_persistent_id(("section", key));
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, open);
    let title = t(key);
    let r = row(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (rect, a) = ui.allocate_exact_size(vec2(16.0, 22.0), Sense::click());
        let i = if state.is_open() { Icon::Down } else if rtl() { Icon::Left } else { Icon::Right };
        paint_icon(ui.painter(), i, rect.center(), 5.0, p.soft);
        let text = egui::RichText::new(&title).font(FontId::new(14.5, bold())).color(p.ink);
        a | ui.add(egui::Label::new(text).selectable(false).sense(Sense::click()))
    })
    .on_hover_cursor(egui::CursorIcon::PointingHand);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &title));
    if r.clicked() {
        state.toggle(ui);
    }
    state.show_body_unindented(ui, |ui| {
        col(ui, |ui| {
            add(ui);
            ui.add_space(4.0);
        })
    });
    let r = ui.available_rect_before_wrap();
    ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, p.line));
    ui.add_space(2.0);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Select, Player, Ball, Item, Line, Curve, Pen, Polygon, Rect, Ellipse, Text, Picture, Link,
    Play, Pause, Undo, Redo, Plus, Trash, Copy, Up, Down, Loop, Fit, Present, Lock, Unlock, Menu, Save, Prev, Next, Left, Right,
}

/// Icons are drawn, not loaded, so they stay sharp and follow the theme.
pub fn paint_icon(p: &egui::Painter, i: Icon, c: egui::Pos2, s: f32, col: Color32) {
    let w = Stroke::new((s * 0.17).max(1.4), col);
    let q = |x: f32, y: f32| pos2(c.x + x * s, c.y + y * s);
    let line = |v: &[(f32, f32)]| {
        p.add(egui::Shape::line(v.iter().map(|a| q(a.0, a.1)).collect(), w));
    };
    let closed = |v: &[(f32, f32)]| {
        p.add(egui::Shape::closed_line(v.iter().map(|a| q(a.0, a.1)).collect(), w));
    };
    let solid = |v: &[(f32, f32)]| {
        p.add(egui::Shape::convex_polygon(v.iter().map(|a| q(a.0, a.1)).collect(), col, Stroke::NONE));
    };
    let arc = |r: f32, a0: f32, a1: f32| {
        let v: Vec<_> = (0..=16).map(|k| { let a = a0 + (a1 - a0) * k as f32 / 16.0; q(a.cos() * r, a.sin() * r) }).collect();
        p.add(egui::Shape::line(v, w));
    };
    match i {
        Icon::Select => {
            solid(&[(-0.55, -0.85), (0.6, 0.25), (-0.02, 0.28), (-0.55, 0.75)]);
            line(&[(0.0, 0.2), (0.3, 0.85)]);
        }
        Icon::Player => {
            solid(&[(-0.35, -0.8), (0.35, -0.8), (0.95, -0.35), (0.7, 0.05), (-0.7, 0.05), (-0.95, -0.35)]);
            solid(&[(-0.5, -0.7), (0.5, -0.7), (0.5, 0.85), (-0.5, 0.85)]);
        }
        Icon::Ball => {
            p.circle_stroke(c, s * 0.8, w);
            solid(&[(0.0, -0.38), (0.36, -0.12), (0.22, 0.3), (-0.22, 0.3), (-0.36, -0.12)]);
        }
        Icon::Item => {
            solid(&[(-0.14, -0.85), (0.14, -0.85), (0.55, 0.55), (-0.55, 0.55)]);
            line(&[(-0.85, 0.75), (0.85, 0.75)]);
        }
        Icon::Line => {
            line(&[(-0.8, 0.8), (0.55, -0.55)]);
            solid(&[(0.85, -0.85), (0.7, -0.05), (0.05, -0.7)]);
        }
        Icon::Curve => {
            line(&[(-0.85, 0.7), (-0.75, 0.05), (-0.4, -0.35), (0.1, -0.5), (0.4, -0.5)]);
            solid(&[(0.95, -0.5), (0.35, -0.95), (0.35, -0.05)]);
        }
        Icon::Pen => {
            closed(&[(-0.8, 0.8), (-0.65, 0.25), (0.4, -0.8), (0.8, -0.4), (-0.25, 0.65)]);
            line(&[(0.1, -0.5), (0.5, -0.1)]);
        }
        Icon::Polygon => closed(&[(-0.1, -0.85), (0.85, -0.2), (0.45, 0.8), (-0.6, 0.65), (-0.85, -0.25)]),
        Icon::Rect => closed(&[(-0.85, -0.6), (0.85, -0.6), (0.85, 0.6), (-0.85, 0.6)]),
        Icon::Ellipse => { p.add(egui::Shape::closed_line((0..32).map(|k| { let a = k as f32 / 32.0 * std::f32::consts::TAU; q(a.cos() * 0.88, a.sin() * 0.62) }).collect(), w)); }
        Icon::Text => {
            line(&[(-0.7, -0.45), (-0.7, -0.75), (0.7, -0.75), (0.7, -0.45)]);
            line(&[(0.0, -0.75), (0.0, 0.8)]);
            line(&[(-0.3, 0.8), (0.3, 0.8)]);
        }
        Icon::Picture => {
            closed(&[(-0.85, -0.7), (0.85, -0.7), (0.85, 0.7), (-0.85, 0.7)]);
            line(&[(-0.8, 0.5), (-0.25, -0.1), (0.15, 0.35), (0.4, 0.1), (0.8, 0.5)]);
            p.circle_filled(q(0.35, -0.3), s * 0.15, col);
        }
        Icon::Link => {
            line(&[(-0.65, 0.55), (0.0, -0.6), (0.65, 0.55)]);
            for (x, y) in [(-0.65, 0.55), (0.0, -0.6), (0.65, 0.55)] { p.circle_filled(q(x, y), s * 0.26, col); }
        }
        Icon::Play => solid(&[(-0.5, -0.8), (0.8, 0.0), (-0.5, 0.8)]),
        Icon::Pause => {
            solid(&[(-0.6, -0.75), (-0.18, -0.75), (-0.18, 0.75), (-0.6, 0.75)]);
            solid(&[(0.18, -0.75), (0.6, -0.75), (0.6, 0.75), (0.18, 0.75)]);
        }
        Icon::Undo | Icon::Redo => {
            let m = if i == Icon::Undo { 1.0 } else { -1.0 };
            line(&[(-0.75 * m, -0.25), (0.25 * m, -0.25), (0.65 * m, 0.0), (0.7 * m, 0.4), (0.4 * m, 0.7), (-0.2 * m, 0.7)]);
            let mut v = vec![(-0.95 * m, -0.25), (-0.35 * m, -0.75), (-0.35 * m, 0.25)];
            if m < 0.0 { v.reverse(); }
            solid(&v);
        }
        Icon::Plus => { line(&[(-0.7, 0.0), (0.7, 0.0)]); line(&[(0.0, -0.7), (0.0, 0.7)]); }
        Icon::Trash => {
            line(&[(-0.8, -0.55), (0.8, -0.55)]);
            line(&[(-0.25, -0.6), (-0.2, -0.85), (0.2, -0.85), (0.25, -0.6)]);
            closed(&[(-0.6, -0.5), (0.6, -0.5), (0.48, 0.85), (-0.48, 0.85)]);
        }
        Icon::Copy => {
            closed(&[(-0.35, -0.35), (0.8, -0.35), (0.8, 0.8), (-0.35, 0.8)]);
            line(&[(-0.4, 0.35), (-0.8, 0.35), (-0.8, -0.8), (0.35, -0.8), (0.35, -0.4)]);
        }
        Icon::Up => line(&[(-0.6, 0.3), (0.0, -0.35), (0.6, 0.3)]),
        Icon::Down => line(&[(-0.6, -0.3), (0.0, 0.35), (0.6, -0.3)]),
        Icon::Loop => { arc(0.7, -0.4, 4.6); solid(&[(0.25, -0.75), (-0.2, -1.05), (-0.2, -0.35)]); }
        Icon::Fit => {
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                line(&[(0.75 * x, 0.25 * y), (0.75 * x, 0.75 * y), (0.25 * x, 0.75 * y)]);
            }
        }
        Icon::Present => { closed(&[(-0.9, -0.75), (0.9, -0.75), (0.9, 0.4), (-0.9, 0.4)]); line(&[(-0.4, 0.85), (0.0, 0.45), (0.4, 0.85)]); }
        Icon::Lock | Icon::Unlock => {
            solid(&[(-0.6, -0.1), (0.6, -0.1), (0.6, 0.8), (-0.6, 0.8)]);
            if i == Icon::Lock { line(&[(-0.38, -0.1), (-0.38, -0.5), (0.0, -0.85), (0.38, -0.5), (0.38, -0.1)]) } else { line(&[(-0.38, -0.1), (-0.38, -0.5), (0.0, -0.85), (0.38, -0.6)]) }
        }
        Icon::Menu => { for y in [-0.55, 0.0, 0.55] { line(&[(-0.75, y), (0.75, y)]); } }
        Icon::Save => { closed(&[(-0.8, -0.8), (0.45, -0.8), (0.8, -0.45), (0.8, 0.8), (-0.8, 0.8)]); line(&[(-0.4, 0.75), (-0.4, 0.15), (0.4, 0.15), (0.4, 0.75)]); }
        Icon::Left => { line(&[(0.4, -0.8), (-0.4, 0.0), (0.4, 0.8)]); }
        Icon::Right => { line(&[(-0.4, -0.8), (0.4, 0.0), (-0.4, 0.8)]); }
        Icon::Prev => { solid(&[(0.6, -0.7), (0.6, 0.7), (-0.45, 0.0)]); line(&[(-0.65, -0.7), (-0.65, 0.7)]); }
        Icon::Next => { solid(&[(-0.6, 0.7), (-0.6, -0.7), (0.45, 0.0)]); line(&[(0.65, -0.7), (0.65, 0.7)]); }
    }
}

pub fn icon(ui: &mut Ui, i: Icon, tip: &str, on: bool) -> Response {
    icon_sized(ui, i, tip, on, vec2(30.0, 28.0), 7.5)
}
pub fn icon_sized(ui: &mut Ui, i: Icon, tip: &str, on: bool, size: Vec2, s: f32) -> Response {
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    let p = pal(ui);
    let live = ui.is_enabled();
    let (fill, ink) = match (on, r.hovered() || r.has_focus()) {
        (true, _) => (p.accent, p.on_accent),
        (_, true) => (p.raised, p.ink),
        _ => (Color32::TRANSPARENT, if live { p.ink } else { p.soft.gamma_multiply(0.5) }),
    };
    ui.painter().rect_filled(rect, 5.0, fill);
    if r.has_focus() {
        ui.painter().rect_stroke(rect, 5.0, Stroke::new(1.5, p.accent), egui::StrokeKind::Inside);
    }
    paint_icon(ui.painter(), i, rect.center(), s, ink);
    let name = t(tip);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, live, &name));
    r.on_hover_text(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn galley(text: &str, wrap: f32) -> (std::sync::Arc<egui::Galley>, f32) {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut out = None;
        for _ in 0..2 {
            let mut o = ctx.run_ui(Default::default(), |ui| {
                let lay = |s: &str| ui.fonts_mut(|f| f.layout_no_wrap(s.into(), egui::FontId::proportional(20.0), Color32::BLACK));
                out = Some((right_to_left(text, wrap, &lay), lay(text).rect.width()));
            });
            o.textures_delta.clear();
        }
        out.unwrap()
    }

    #[test]
    fn arabic_words_read_from_right_to_left() {
        let (g, width) = galley("فريق كرة 12", 400.0);
        let row = &g.rows[0];
        let x = |i: usize| row.glyphs[i].pos.x;
        assert_eq!(row.glyphs.len(), 11, "one entry for each character");
        assert!((0..8).all(|i| x(i) > x(i + 1)), "carets move left: {:?}", (0..9).map(x).collect::<Vec<_>>());
        assert!(x(9) < x(10), "digits still run rightwards");
        assert!((x(0) - width).abs() < 3.0, "the first caret stands at the right edge");
        assert_eq!(caret_at(&g, vec2(width, 5.0)), 0);
        assert_eq!(caret_at(&g, vec2(-3.0, 5.0)), 11);
        let ink = row.visuals.mesh_bounds;
        assert!(ink.left() > -3.0 && ink.right() < width + 3.0 && ink.width() > width * 0.9, "{ink:?} in {width}");
    }

    #[test]
    fn long_and_mixed_text_keeps_every_character() {
        let text = "مرّر الكرة إلى Ana ثم تحرك إلى (المساحة) لا تنتظر.\n\nPress 2-1 ثم سدد\n";
        let (g, _) = galley(text, 160.0);
        let n: usize = g.rows.iter().map(|r| r.glyphs.len() + r.ends_with_newline as usize).sum();
        assert_eq!(n, text.chars().count());
        assert!(g.rows.len() > 5 && g.rect.width() < 200.0);
        assert!(!g.rows.last().unwrap().ends_with_newline);
    }
}
