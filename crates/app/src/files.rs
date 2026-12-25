//! File pickers and saving, on the desktop and in the browser.
use std::sync::mpsc::Sender;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Purpose {
    Project,
    Photo,
    Picture,
    Logo(usize),
    Member(usize, usize),
}

pub enum Msg {
    Opened { path: Option<std::path::PathBuf>, bytes: Vec<u8>, purpose: Purpose },
    Failed(String),
}

const IMAGES: &[&str] = &["png", "jpg", "jpeg", "webp"];

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::*;
    use std::path::{Path, PathBuf};

    pub fn open(purpose: Purpose, tx: &Sender<Msg>, _ctx: &eframe::egui::Context) {
        let d = rfd::FileDialog::new();
        let d = match purpose {
            Purpose::Project => d.add_filter("Tactical Board", &[tactical_board_core::model::FILE_EXT]),
            _ => d.add_filter("PNG, JPEG, WebP", IMAGES),
        };
        if let Some(path) = d.pick_file() {
            read(&path, purpose, tx);
        }
    }

    pub fn read(path: &Path, purpose: Purpose, tx: &Sender<Msg>) {
        let _ = tx.send(match std::fs::read(path) {
            Ok(bytes) => Msg::Opened { path: Some(path.into()), bytes, purpose },
            Err(e) => Msg::Failed(e.to_string()),
        });
    }

    pub fn ask_save(name: &str, ext: &str) -> Option<PathBuf> {
        let mut p = rfd::FileDialog::new().add_filter(ext.to_uppercase(), &[ext]).set_file_name(format!("{name}.{ext}")).save_file()?;
        if p.extension().is_none_or(|e| !e.eq_ignore_ascii_case(ext)) {
            let mut s = p.into_os_string();
            s.push(format!(".{ext}"));
            p = s.into();
        }
        Some(p)
    }

    /// Write next to the target first, so a crash or full disk never destroys the old file.
    pub fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".part");
        let tmp = PathBuf::from(tmp);
        let run = || -> std::io::Result<()> {
            use std::io::Write;
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(bytes)?;
            f.sync_all()?;
            std::fs::rename(&tmp, path)
        };
        run().map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn failed_save_keeps_the_old_file() {
            let d = std::env::temp_dir().join(format!("tb-save-{}", std::process::id()));
            std::fs::create_dir_all(&d).unwrap();
            let f = d.join("a.tboard");
            super::write(&f, b"one").unwrap();
            super::write(&f, b"two").unwrap();
            assert_eq!(std::fs::read(&f).unwrap(), b"two");
            assert!(super::write(&d.join("missing").join("a"), b"x").is_err());
            assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
            std::fs::remove_dir_all(&d).unwrap();
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::*;
    use wasm_bindgen::JsCast;

    pub fn open(purpose: Purpose, tx: &Sender<Msg>, ctx: &eframe::egui::Context) {
        let d = rfd::AsyncFileDialog::new();
        let d = match purpose {
            Purpose::Project => d.add_filter("Tactical Board", &[tactical_board_core::model::FILE_EXT]),
            _ => d.add_filter("PNG, JPEG, WebP", IMAGES),
        };
        let (tx, ctx) = (tx.clone(), ctx.clone());
        wasm_bindgen_futures::spawn_local(async move {
            if let Some(f) = d.pick_file().await {
                let bytes = f.read().await;
                let _ = tx.send(Msg::Opened { path: None, bytes, purpose });
                ctx.request_repaint();
            }
        });
    }

    /// Hand the file to the browser as a download.
    pub fn download(name: &str, bytes: &[u8]) -> Result<(), String> {
        let run = || -> Result<(), wasm_bindgen::JsValue> {
            let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
            let blob = web_sys::Blob::new_with_u8_array_sequence(&parts)?;
            let url = web_sys::Url::create_object_url_with_blob(&blob)?;
            let doc = web_sys::window().and_then(|w| w.document()).ok_or("no document")?;
            let a: web_sys::HtmlAnchorElement = doc.create_element("a")?.unchecked_into();
            a.set_href(&url);
            a.set_download(name);
            a.click();
            web_sys::Url::revoke_object_url(&url)
        };
        run().map_err(|e| format!("{e:?}"))
    }
}

pub use imp::*;

/// Keep letters of any script, drop what file systems reject.
pub fn file_name(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    let s = s.trim().trim_matches('.').trim();
    if s.is_empty() { "tactical-board".into() } else { s.chars().take(80).collect() }
}
