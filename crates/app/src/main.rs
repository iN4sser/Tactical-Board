#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// The web demo leaves out the library, updates and video.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]
mod app;
#[cfg(test)]
mod app_test;
mod canvas;
mod export;
mod files;
mod pages;
mod paint;
mod panels;
mod ui;
#[cfg(not(target_arch = "wasm32"))]
mod update;

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub const APP_ID: &str = "tactical-board";

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.first().map(String::as_str) {
        Some("--version") => {
            println!("Tactical Board {}", env!("CARGO_PKG_VERSION"));
            Some(Ok(()))
        }
        Some("--export") if args.len() >= 3 => {
            let n = args.get(3).and_then(|n| n.parse::<usize>().ok()).unwrap_or(1).max(1);
            Some(export::command_line(&args[1], &args[2], n - 1, &args[3..]))
        }
        Some("--test-update") if args.len() == 2 => Some(update::self_test(args[1].as_ref())),
        _ => None,
    };
    if let Some(r) = done {
        if let Err(e) = r {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon-256.png")).unwrap_or_default();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_app_id(APP_ID)
            .with_title("Tactical Board")
            .with_icon(icon)
            .with_inner_size([1360.0, 840.0])
            .with_min_inner_size([960.0, 600.0]),
        multisampling: 4,
        ..Default::default()
    };
    if args.len() >= 2 && args[0] == "--shot" {
        let set = args[2..].iter().map(|a| a.split_once('=').unwrap_or((a, "1"))).map(|(k, v)| (k.into(), v.into())).collect();
        let shot = app::Shot { path: (&args[1]).into(), set, frames: 0, cost: 0.0 };
        let id = "tactical-board-shot";
        // Never take the keyboard away from whatever the person is doing.
        let mut options = options;
        options.viewport = options.viewport.with_active(false);
        return eframe::run_native(id, options, Box::new(|cc| Ok(Box::new(app::App::for_shot(cc, shot)))));
    }
    let open = args.into_iter().find(|a| !a.starts_with('-')).map(Into::into);
    eframe::run_native(APP_ID, options, Box::new(|cc| Ok(Box::new(app::App::new(cc, open)))))
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    wasm_bindgen_futures::spawn_local(async {
        let doc = web_sys::window().and_then(|w| w.document()).expect("a document");
        let canvas = doc.get_element_by_id("app").expect("canvas #app").dyn_into().expect("a canvas");
        let r = eframe::WebRunner::new()
            .start(canvas, eframe::WebOptions::default(), Box::new(|cc| Ok(Box::new(app::App::new(cc, None)))))
            .await;
        if let Some(e) = doc.get_element_by_id("loading") {
            match r {
                Ok(()) => e.remove(),
                Err(_) => e.set_text_content(Some("This demo needs a browser with WebGL.")),
            }
        }
    });
}
