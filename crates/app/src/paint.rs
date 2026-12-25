//! Paints the engine's display list with egui.
use crate::ui::{bold, cond, show};
use eframe::egui::{self, Color32, FontFamily, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, pos2, vec2};
use std::collections::HashMap;
use tactical_board_core::draw::Prim;
use tactical_board_core::geom::{Pt, area, circle, triangulate};
use tactical_board_core::model::{Color, Project};
use tactical_board_core::text::Font;

pub fn c32(c: Color) -> Color32 {
    Color32::from_rgba_unmultiplied(c.0[0], c.0[1], c.0[2], c.0[3])
}

#[derive(Default)]
pub struct Textures(HashMap<String, (usize, TextureHandle)>);

impl Textures {
    /// Load pictures the project gained since last time.
    pub fn sync(&mut self, ctx: &egui::Context, p: &Project) {
        self.0.retain(|k, _| p.images.contains_key(k));
        for (k, data) in &p.images {
            // The address identifies the data, so replacing a project cannot show stale pictures.
            let tag = data.as_ptr() as usize;
            if self.0.get(k).is_some_and(|t| t.0 == tag) {
                continue;
            }
            if let Some(i) = p.image(k) {
                let size = [i.width() as usize, i.height() as usize];
                let img = egui::ColorImage::from_rgba_unmultiplied(size, i.as_raw());
                self.0.insert(k.clone(), (tag, ctx.load_texture(k, img, Default::default())));
            }
        }
    }
    pub fn get(&self, k: &str) -> Option<&TextureHandle> {
        self.0.get(k).map(|t| &t.1)
    }
}

fn convex(p: &[Pt]) -> bool {
    let (mut pos, mut neg, mut turn) = (false, false, 0.0f32);
    let n = p.len();
    for i in 0..n {
        let (a, b, c) = (p[i], p[(i + 1) % n], p[(i + 2) % n]);
        let (u, v) = (b - a, c - b);
        let x = u.x * v.y - u.y * v.x;
        pos |= x > 0.02;
        neg |= x < -0.02;
        turn += x.atan2(u.x * v.x + u.y * v.y).abs();
    }
    !(pos && neg) && turn < 6.6
}

pub fn paint(painter: &Painter, at: Pos2, prims: &[Prim], tex: &Textures) {
    let full = painter.clip_rect();
    let mut p = painter.clone();
    let q = |a: &Pt| pos2(at.x + a.x, at.y + a.y);
    for prim in prims {
        match prim {
            Prim::Fill { pts, color } => {
                if convex(pts) {
                    let mut v: Vec<Pos2> = pts.iter().map(q).collect();
                    if area(pts) < 0.0 {
                        v.reverse();
                    }
                    p.add(Shape::convex_polygon(v, c32(*color), Stroke::NONE));
                } else {
                    let mut m = Mesh::default();
                    pts.iter().for_each(|a| m.colored_vertex(q(a), c32(*color)));
                    for t in triangulate(pts) {
                        m.add_triangle(t[0] as u32, t[1] as u32, t[2] as u32);
                    }
                    p.add(Shape::mesh(m));
                    if color.0[3] == 255 {
                        // Meshes are not smoothed; a hairline hides the jagged edge.
                        p.add(Shape::closed_line(pts.iter().map(q).collect(), Stroke::new(0.8, c32(*color))));
                    }
                }
            }
            Prim::Line { pts, closed, width, color } => {
                let s = Stroke::new(*width, c32(*color));
                let v: Vec<Pos2> = pts.iter().map(q).collect();
                if *closed {
                    p.add(Shape::closed_line(v, s));
                } else {
                    if *width > 2.5 && color.0[3] == 255 {
                        for e in [v.first(), v.last()].into_iter().flatten() {
                            p.circle_filled(*e, width / 2.0, s.color);
                        }
                    }
                    p.add(Shape::line(v, s));
                }
            }
            Prim::Disc { c, r, color } => {
                p.circle_filled(q(c), *r, c32(*color));
            }
            Prim::Text { at, size, text, color, font, align } => {
                let fam = match font {
                    Font::Regular => FontFamily::Proportional,
                    Font::Bold => bold(),
                    Font::Condensed => cond(),
                };
                let a = if *align < 0.25 {
                    egui::Align2::LEFT_CENTER
                } else if *align > 0.75 {
                    egui::Align2::RIGHT_CENTER
                } else {
                    egui::Align2::CENTER_CENTER
                };
                p.text(q(at), a, show(text), FontId::new(size.clamp(1.0, 400.0), fam), c32(*color));
            }
            Prim::Image { key, c, half, rot, round, alpha } => {
                let Some(t) = tex.get(key) else { continue };
                let tint = Color32::WHITE.gamma_multiply(*alpha);
                let mut m = Mesh::with_texture(t.id());
                let mut vert = |d: Pt, uv: Pos2| {
                    let w = *c + d.rot(*rot);
                    m.vertices.push(egui::epaint::Vertex { pos: q(&w), uv, color: tint });
                };
                if *round {
                    let s = t.resolution_vec2();
                    // Same crop as the exporter: cover the circle, keep the top.
                    let k = vec2(s.x.min(s.y) / s.x, s.x.min(s.y) / s.y);
                    vert(Pt::default(), pos2(0.5, 0.5 * k.y));
                    let ring = circle(Pt::default(), 1.0, 40);
                    for d in &ring {
                        vert(*d * half.x, pos2(0.5 + d.x * 0.5 * k.x, (0.5 + d.y * 0.5) * k.y));
                    }
                    for i in 0..40u32 {
                        m.add_triangle(0, 1 + i, 1 + (i + 1) % 40);
                    }
                } else {
                    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                        vert(Pt { x: half.x * x, y: half.y * y }, pos2((x + 1.0) / 2.0, (y + 1.0) / 2.0));
                    }
                    m.add_triangle(0, 1, 2);
                    m.add_triangle(0, 2, 3);
                }
                p.add(Shape::mesh(m));
            }
            Prim::Clip(r) => {
                let r = r.map_or(full, |r| Rect::from_min_max(pos2(at.x + r[0], at.y + r[1]), pos2(at.x + r[2], at.y + r[3])));
                p = painter.with_clip_rect(full.intersect(r));
            }
        }
    }
}
