//! Minimal vector PDF writer for display lists, so printed boards stay sharp at any size.
use crate::draw::Prim;
use crate::geom::Pt;
use crate::model::{Color, Project};
use crate::text::{Seg, layout};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write as _;

pub struct Page {
    pub w: f32,
    pub h: f32,
    pub prims: Vec<Prim>,
}

fn n(v: f32) -> String {
    // PDF does not allow exponents, and three decimals of a point are below print resolution.
    let v = if v.is_finite() { v.clamp(-30000.0, 30000.0) } else { 0.0 };
    let mut s = format!("{v:.3}");
    while s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    s
}

fn poly(s: &mut String, pts: &[Pt]) {
    for (i, p) in pts.iter().enumerate() {
        let _ = write!(s, "{} {} {} ", n(p.x), n(p.y), if i == 0 { "m" } else { "l" });
    }
}

fn color(s: &mut String, c: Color, op: &str, alphas: &mut BTreeSet<u8>) {
    alphas.insert(c.0[3]);
    let f = |i: usize| n(c.0[i] as f32 / 255.0);
    let _ = write!(s, "/A{} gs {} {} {} {op} ", c.0[3], f(0), f(1), f(2));
}

fn circle(s: &mut String, c: Pt, r: f32) {
    let k = r * 0.5523;
    let _ = write!(s, "{} {} m ", n(c.x + r), n(c.y));
    for [a, b, d, e, x, y] in [
        [r, k, k, r, 0.0, r],
        [-k, r, -r, k, -r, 0.0],
        [-r, -k, -k, -r, 0.0, -r],
        [k, -r, r, -k, r, 0.0],
    ] {
        let _ = write!(
            s,
            "{} {} {} {} {} {} c ",
            n(c.x + a), n(c.y + b), n(c.x + d), n(c.y + e), n(c.x + x), n(c.y + y)
        );
    }
}

fn content(page: &Page, alphas: &mut BTreeSet<u8>, sizes: &BTreeMap<String, (usize, u32, u32)>) -> String {
    let mut s = format!("1 0 0 -1 0 {} cm 1 J 1 j\n", n(page.h));
    let mut clipped = false;
    for p in &page.prims {
        match p {
            Prim::Fill { pts, color: c } if pts.len() > 2 => {
                color(&mut s, *c, "rg", alphas);
                poly(&mut s, pts);
                s.push_str("h f\n");
            }
            Prim::Line { pts, closed, width, color: c } if pts.len() > 1 => {
                color(&mut s, *c, "RG", alphas);
                let _ = write!(s, "{} w ", n(*width));
                poly(&mut s, pts);
                s.push_str(if *closed { "s\n" } else { "S\n" });
            }
            Prim::Disc { c, r, color: k } => {
                color(&mut s, *k, "rg", alphas);
                circle(&mut s, *c, *r);
                s.push_str("f\n");
            }
            Prim::Text { at, size, text, color: c, font, align } => {
                let segs = layout(text, *font, *size).outline(*at, *align);
                if segs.is_empty() {
                    continue;
                }
                color(&mut s, *c, "rg", alphas);
                let mut cur = Pt::default();
                for g in segs {
                    match g {
                        Seg::Move(p) => {
                            let _ = write!(s, "{} {} m ", n(p.x), n(p.y));
                            cur = p;
                        }
                        Seg::Line(p) => {
                            let _ = write!(s, "{} {} l ", n(p.x), n(p.y));
                            cur = p;
                        }
                        Seg::Quad(a, p) => {
                            let (c1, c2) = (cur.lerp(a, 2.0 / 3.0), p.lerp(a, 2.0 / 3.0));
                            let _ = write!(s, "{} {} {} {} {} {} c ", n(c1.x), n(c1.y), n(c2.x), n(c2.y), n(p.x), n(p.y));
                            cur = p;
                        }
                        Seg::Cubic(a, b, p) => {
                            let _ = write!(s, "{} {} {} {} {} {} c ", n(a.x), n(a.y), n(b.x), n(b.y), n(p.x), n(p.y));
                            cur = p;
                        }
                        Seg::Close => s.push_str("h "),
                    }
                }
                s.push_str("f\n");
            }
            Prim::Image { key, c, half, rot, round, alpha } => {
                let Some((idx, iw, ih)) = sizes.get(key) else { continue };
                let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
                alphas.insert(a);
                let _ = write!(s, "q /A{a} gs ");
                let (mut hx, mut hy, mut dy) = (half.x, half.y, 0.0);
                if *round {
                    circle(&mut s, *c, half.x);
                    s.push_str("W n ");
                    let k = 2.0 * half.x / (*iw).min(*ih) as f32;
                    (hx, hy) = (*iw as f32 * k / 2.0, *ih as f32 * k / 2.0);
                    dy = hy - half.y;
                }
                let (sn, cs) = rot.sin_cos();
                let _ = write!(s, "{} {} {} {} {} {} cm ", n(cs), n(sn), n(-sn), n(cs), n(c.x), n(c.y + dy));
                // The page is flipped, so the image is flipped back.
                let _ = writeln!(s, "{} 0 0 {} {} {} cm /I{idx} Do Q", n(2.0 * hx), n(-2.0 * hy), n(-hx), n(hy));
            }
            Prim::Clip(r) => {
                if std::mem::take(&mut clipped) {
                    s.push_str("Q\n");
                }
                if let Some(r) = r {
                    clipped = true;
                    let _ = writeln!(s, "q {} {} {} {} re W n", n(r[0]), n(r[1]), n(r[2] - r[0]), n(r[3] - r[1]));
                }
            }
            _ => {}
        }
    }
    if clipped {
        s.push('Q');
    }
    s
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
    e.write_all(data).expect("writing to memory");
    e.finish().expect("writing to memory")
}

pub fn write(project: &Project, title: &str, pages: &[Page]) -> Vec<u8> {
    let mut used = BTreeSet::new();
    for p in pages.iter().flat_map(|p| &p.prims) {
        if let Prim::Image { key, .. } = p {
            used.insert(key.clone());
        }
    }
    let images: Vec<(String, image::RgbaImage)> =
        used.into_iter().filter_map(|k| project.image(&k).map(|i| (k, i))).collect();
    let sizes = images
        .iter()
        .enumerate()
        .map(|(i, (k, m))| (k.clone(), (i, m.width(), m.height())))
        .collect();
    let mut alphas = BTreeSet::new();
    let streams: Vec<String> = pages.iter().map(|p| content(p, &mut alphas, &sizes)).collect();

    let mut out: Vec<u8> = b"%PDF-1.5\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut at: Vec<usize> = vec![];
    let mut obj = |out: &mut Vec<u8>, head: &str, stream: Option<&[u8]>| {
        at.push(out.len());
        let _ = write!(out, "{} 0 obj\n{head}\n", at.len());
        if let Some(s) = stream {
            out.extend(b"stream\n");
            out.extend(s);
            out.extend(b"\nendstream\n");
        }
        out.extend(b"endobj\n");
    };
    // Fixed numbering: 1 catalog, 2 page tree, 3 resources, 4 info, then pages and images.
    let np = pages.len();
    let first_img = 5 + np * 2;
    obj(&mut out, "<< /Type /Catalog /Pages 2 0 R >>", None);
    let kids: String = (0..np).map(|i| format!("{} 0 R ", 5 + i * 2)).collect();
    obj(&mut out, &format!("<< /Type /Pages /Count {np} /Kids [{kids}] >>"), None);
    let gs: String =
        alphas.iter().map(|a| { let v = n(*a as f32 / 255.0); format!("/A{a} << /ca {v} /CA {v} >> ") }).collect();
    let xo: String = (0..images.len()).map(|i| format!("/I{i} {} 0 R ", first_img + i * 2)).collect();
    obj(&mut out, &format!("<< /ExtGState << {gs}>> /XObject << {xo}>> >>"), None);
    let hex: String = title.encode_utf16().map(|u| format!("{u:04X}")).collect();
    obj(&mut out, &format!("<< /Title <FEFF{hex}> /Producer (Tactical Board) >>"), None);
    for (i, p) in pages.iter().enumerate() {
        let (w, h) = (n(p.w), n(p.h));
        obj(&mut out, &format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources 3 0 R /Contents {} 0 R >>", 6 + i * 2), None);
        let z = deflate(streams[i].as_bytes());
        obj(&mut out, &format!("<< /Filter /FlateDecode /Length {} >>", z.len()), Some(&z));
    }
    for (i, (_, m)) in images.iter().enumerate() {
        let rgb: Vec<u8> = m.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
        let mask: Vec<u8> = m.pixels().map(|p| p[3]).collect();
        let head = |space: &str, extra: &str, len: usize| {
            format!("<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /{space} /BitsPerComponent 8 /Filter /FlateDecode {extra}/Length {len} >>", m.width(), m.height())
        };
        let (z, k) = (deflate(&rgb), deflate(&mask));
        obj(&mut out, &head("DeviceRGB", &format!("/SMask {} 0 R ", first_img + i * 2 + 1), z.len()), Some(&z));
        obj(&mut out, &head("DeviceGray", "", k.len()), Some(&k));
    }
    let start = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", at.len() + 1);
    for a in &at {
        let _ = writeln!(out, "{a:010} 00000 n ");
    }
    let _ = write!(out, "trailer\n<< /Size {} /Root 1 0 R /Info 4 0 R >>\nstartxref\n{start}\n%%EOF\n", at.len() + 1);
    out
}
