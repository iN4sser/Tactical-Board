//! Draws the app icon in every format the installers need: `cargo run -p tactical-board-core --example icon`.
use tactical_board_core::draw::Prim;
use tactical_board_core::geom::{Pt, arc, circle, pt};
use tactical_board_core::model::Color;
use tactical_board_core::raster::{Canvas, Images, png};

fn icon(n: u32) -> Vec<u8> {
    let s = n as f32 / 256.0;
    let at = |x: f32, y: f32| pt(x * s, y * s);
    let mut o = vec![];
    // Rounded tile: a corner of the pitch with a run past a defender.
    let mut tile: Vec<Pt> = vec![];
    for (cx, cy, a) in [(202., 202., 0.0), (54., 202., std::f32::consts::FRAC_PI_2), (54., 54., std::f32::consts::PI), (202., 54., (1.5 * std::f32::consts::PI))] {
        tile.extend(arc(at(cx, cy), 46.0 * s, a, a + std::f32::consts::FRAC_PI_2));
    }
    o.push(Prim::Fill { pts: tile, color: Color::rgb(28, 94, 70) });
    let white = Color([255, 255, 255, 235]);
    let line = |pts: Vec<Pt>, w: f32, color| Prim::Line { pts, width: w * s, color, closed: false };
    o.push(line(vec![at(8., 128.), at(248., 128.)], 9.0, white.alpha(0.5)));
    o.push(Prim::Line { pts: circle(at(128., 128.), 50.0 * s, 64), width: 9.0 * s, color: white.alpha(0.5), closed: true });
    let orange = Color::rgb(255, 122, 46);
    let run: Vec<Pt> = (0..=30)
        .map(|i| {
            let t = i as f32 / 30.0;
            let (a, b, c, d) = (at(66., 194.), at(80., 96.), at(150., 190.), at(188., 74.));
            let u = 1.0 - t;
            a * (u * u * u) + b * (3.0 * u * u * t) + c * (3.0 * u * t * t) + d * (t * t * t)
        })
        .collect();
    o.push(line(run, 17.0, white));
    o.push(Prim::Fill { pts: vec![at(203., 34.), at(215., 92.), at(158., 76.)], color: white });
    o.push(Prim::Disc { c: at(66., 194.), r: 33.0 * s, color: white });
    o.push(Prim::Disc { c: at(66., 194.), r: 24.0 * s, color: orange });
    let mut c = Canvas::new(n, n);
    c.draw(&o, &Images::default());
    png(&c.into_image()).expect("png")
}

fn main() {
    let w = |f: &str, b: &[u8]| std::fs::write(format!("assets/{f}"), b).expect(f);
    w("icon-256.png", &icon(256));
    w("icon-512.png", &icon(512));
    // ICO: directory followed by PNG images.
    let sizes = [16u32, 24, 32, 48, 64, 256];
    let pics: Vec<Vec<u8>> = sizes.iter().map(|n| icon(*n)).collect();
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut at = 6 + 16 * sizes.len();
    for (n, p) in sizes.iter().zip(&pics) {
        ico.extend([*n as u8, *n as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((p.len() as u32).to_le_bytes());
        ico.extend((at as u32).to_le_bytes());
        at += p.len();
    }
    pics.iter().for_each(|p| ico.extend(p));
    w("icon.ico", &ico);
    // ICNS: tagged PNG images.
    let mut body = vec![];
    for (tag, n) in [(b"ic07", 128), (b"ic08", 256), (b"ic09", 512), (b"ic10", 1024)] {
        let p = icon(n);
        body.extend(tag);
        body.extend((p.len() as u32 + 8).to_be_bytes());
        body.extend(p);
    }
    let mut icns = b"icns".to_vec();
    icns.extend((body.len() as u32 + 8).to_be_bytes());
    icns.extend(body);
    w("icon.icns", &icns);
}
