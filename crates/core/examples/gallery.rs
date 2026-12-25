//! Renders sample boards to PNG and PDF without opening a window.
//! `cargo run -p tactical-board-core --example gallery -- <folder>`
use tactical_board_core::{anim, i18n, model::*, pdf, print, raster, samples, scene, sports::Sport, video::Movie, view::*};

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or("gallery".into()));
    std::fs::create_dir_all(&dir).unwrap();
    std::thread::scope(|s| {
        for sport in Sport::ALL {
            let dir = &dir;
            s.spawn(move || {
                let t = |k: &str| i18n::tr(i18n::Lang::En, k);
                let p = samples::demo(sport, t);
                let img = raster::Images::new(&p);
                let name = sport.key().replace("sport.", "");
                std::fs::write(dir.join(format!("{name}.tboard")), p.to_json()).unwrap();
                let save = |n: &str, prims: Vec<_>, w, h| {
                    raster::paint_list(&prims, &img, w, h).save(dir.join(format!("{name}-{n}.png"))).unwrap()
                };
                let shot = |b: &Board, v: View, t: f32| {
                    let mut o = scene::ground(b, &v);
                    o.extend(scene::objects(&p, b, &anim::sample(b, t), &v, &scene::Opts::default()));
                    o
                };
                let (w, h) = (900.0, 580.0);
                let mut b = p.boards[0].clone();
                save("2d", shot(&b, View::flat(&b, w, h, 1.0, Default::default()), 0.0), 900, 580);
                b.look.venue = [Venue::Stadium, Venue::Park, Venue::Hall][sport as usize % 3];
                let c = Camera::preset(Preset::ALL[sport as usize % 5], &b);
                save("3d", shot(&b, View::camera(&c, w, h), 0.0), 900, 580);
                let m = Movie::new(&p, &p.boards[1], (900, 580), 10, None);
                m.picture(4.4).save(dir.join(format!("{name}-move.png"))).unwrap();
                let v = View::flat(&p.boards[2], w, h, 1.0, Default::default());
                save("drill", shot(&p.boards[2], v, 0.0), 900, 580);
                if sport == Sport::Football {
                    let mut c = Camera::preset(Preset::BehindLeft, &b);
                    (c.dist, c.target, c.pitch) = (26.0, Default::default(), 0.25);
                    save("near", shot(&b, View::camera(&c, w, h), 0.0), 900, 580);
                    for (n, lang) in [("en", i18n::Lang::En), ("ar", i18n::Lang::Ar)] {
                        let t = |k: &str| i18n::tr(lang, k);
                        let p = samples::demo(sport, t);
                        let mut pages = print::session(&p, &p.sessions[0], &t, lang.rtl());
                        pages.extend(print::boards(&p, &p.boards.iter().collect::<Vec<_>>(), &t, lang.rtl()));
                        pages.extend(print::match_sheet(&p, p.boards.first(), &t, lang.rtl()));
                        pages.extend(print::squad(&p, 0, &t, lang.rtl()));
                        std::fs::write(dir.join(format!("session-{n}.pdf")), pdf::write(&p, &p.name, &pages)).unwrap();
                        for (i, page) in pages.iter().enumerate() {
                            raster::paint_list(&page.prims, &raster::Images::new(&p), page.w as u32, page.h as u32)
                                .save(dir.join(format!("page-{n}-{i}.png"))).unwrap();
                        }
                    }
                }
            });
        }
    });
}
