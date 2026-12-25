//! Paints a display list into an image, without a window or a graphics card.
use crate::draw::Prim;
use crate::geom::{Pt, pt};
use crate::model::{Color, Project};
use crate::text::{Seg, layout};
use std::collections::HashMap;
use tiny_skia::{
    FillRule, FilterQuality, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pattern, Pixmap,
    PixmapPaint, Rect, SpreadMode, Stroke, Transform,
};

/// Decoded project pictures, shared between frames.
#[derive(Default)]
pub struct Images(HashMap<String, Pixmap>);

impl Images {
    pub fn new(p: &Project) -> Images {
        Images(
            p.images
                .keys()
                .filter_map(|k| {
                    let img = p.image(k)?;
                    let mut map = Pixmap::new(img.width(), img.height())?;
                    for (d, s) in map.pixels_mut().iter_mut().zip(img.pixels()) {
                        *d = tiny_skia::ColorU8::from_rgba(s[0], s[1], s[2], s[3]).premultiply();
                    }
                    Some((k.clone(), map))
                })
                .collect(),
        )
    }
}

fn paint(c: Color) -> Paint<'static> {
    let mut p = Paint { anti_alias: true, ..Default::default() };
    p.set_color_rgba8(c.0[0], c.0[1], c.0[2], c.0[3]);
    p
}

fn poly(pts: &[Pt], closed: bool) -> Option<Path> {
    let mut b = PathBuilder::new();
    for (i, p) in pts.iter().enumerate() {
        if i == 0 { b.move_to(p.x, p.y) } else { b.line_to(p.x, p.y) }
    }
    if closed {
        b.close();
    }
    b.finish()
}

pub struct Canvas {
    pub map: Pixmap,
    clip: Option<Mask>,
}

impl Canvas {
    pub fn new(w: u32, h: u32) -> Canvas {
        Canvas { map: Pixmap::new(w.clamp(1, 8192), h.clamp(1, 8192)).expect("valid size"), clip: None }
    }

    pub fn draw(&mut self, prims: &[Prim], images: &Images) {
        let id = Transform::identity();
        for p in prims {
            match p {
                Prim::Fill { pts, color } => {
                    if let Some(path) = poly(pts, true) {
                        self.map.fill_path(&path, &paint(*color), FillRule::Winding, id, self.clip.as_ref());
                    }
                }
                Prim::Line { pts, closed, width, color } => {
                    if let Some(path) = poly(pts, *closed) {
                        let s = Stroke {
                            width: *width,
                            line_cap: LineCap::Round,
                            line_join: LineJoin::Round,
                            ..Default::default()
                        };
                        self.map.stroke_path(&path, &paint(*color), &s, id, self.clip.as_ref());
                    }
                }
                Prim::Disc { c, r, color } => {
                    if let Some(path) = PathBuilder::from_circle(c.x, c.y, r.max(0.1)) {
                        self.map.fill_path(&path, &paint(*color), FillRule::Winding, id, self.clip.as_ref());
                    }
                }
                Prim::Text { at, size, text, color, font, align } => {
                    let mut b = PathBuilder::new();
                    for s in layout(text, *font, *size).outline(*at, *align) {
                        match s {
                            Seg::Move(p) => b.move_to(p.x, p.y),
                            Seg::Line(p) => b.line_to(p.x, p.y),
                            Seg::Quad(a, p) => b.quad_to(a.x, a.y, p.x, p.y),
                            Seg::Cubic(a, c, p) => b.cubic_to(a.x, a.y, c.x, c.y, p.x, p.y),
                            Seg::Close => b.close(),
                        }
                    }
                    if let Some(path) = b.finish() {
                        self.map.fill_path(&path, &paint(*color), FillRule::Winding, id, self.clip.as_ref());
                    }
                }
                Prim::Image { key, c, half, rot, round, alpha } => {
                    let Some(src) = images.0.get(key) else { continue };
                    let (iw, ih) = (src.width() as f32, src.height() as f32);
                    let place = Transform::from_rotate(rot.to_degrees()).post_translate(c.x, c.y);
                    let tex = if *round {
                        // Cover the circle, cropping the longer side; keep faces at the top.
                        let k = 2.0 * half.x / iw.min(ih);
                        Transform::from_scale(k, k).post_translate(-iw * k / 2.0, -half.y)
                    } else {
                        Transform::from_scale(2.0 * half.x / iw, 2.0 * half.y / ih)
                            .post_translate(-half.x, -half.y)
                    };
                    let shape = if *round {
                        PathBuilder::from_circle(0.0, 0.0, half.x.max(0.1))
                    } else {
                        Rect::from_xywh(-half.x, -half.y, 2.0 * half.x, 2.0 * half.y)
                            .map(PathBuilder::from_rect)
                    };
                    if let Some(path) = shape {
                        let shader =
                            Pattern::new(src.as_ref(), SpreadMode::Pad, FilterQuality::Bilinear, *alpha, tex);
                        let p = Paint { shader, anti_alias: true, ..Default::default() };
                        self.map.fill_path(&path, &p, FillRule::Winding, place, self.clip.as_ref());
                    }
                }
                Prim::Clip(r) => {
                    self.clip = r.and_then(|r| {
                        let mut m = Mask::new(self.map.width(), self.map.height())?;
                        let q = PathBuilder::from_rect(Rect::from_ltrb(r[0], r[1], r[2], r[3])?);
                        m.fill_path(&q, FillRule::Winding, true, id);
                        Some(m)
                    });
                }
            }
        }
    }

    /// Start from an already painted background.
    pub fn stamp(&mut self, base: &Pixmap) {
        self.map.draw_pixmap(0, 0, base.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }

    pub fn into_image(self) -> image::RgbaImage {
        let (w, h) = (self.map.width(), self.map.height());
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for p in self.map.pixels() {
            let c = p.demultiply();
            out.extend([c.red(), c.green(), c.blue(), c.alpha()]);
        }
        image::RgbaImage::from_raw(w, h, out).expect("buffer matches size")
    }
}

pub fn png(img: &image::RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = std::io::Cursor::new(vec![]);
    img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// Shorthand for tests and thumbnails.
pub fn paint_list(prims: &[Prim], images: &Images, w: u32, h: u32) -> image::RgbaImage {
    let mut c = Canvas::new(w, h);
    c.draw(
        &[Prim::Fill {
            pts: vec![pt(0., 0.), pt(w as f32, 0.), pt(w as f32, h as f32), pt(0., h as f32)],
            color: Color::WHITE,
        }],
        images,
    );
    c.draw(prims, images);
    c.into_image()
}
