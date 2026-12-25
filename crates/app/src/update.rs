//! Automatic updates from GitHub Releases: check, download, verify, replace, restart.
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tactical_board_core::release::{CHECKSUMS, REPO, Release, asset_name, checksum};

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Idle,
    Checking,
    UpToDate,
    /// A newer version that has to be installed by hand (version, page).
    Available(String, String),
    Downloading(String),
    /// Installed; takes effect after a restart.
    Ready(String),
    Failed(String),
}

#[derive(Clone, Default)]
pub struct Updater(Arc<Mutex<Status>>);

const LIMIT: u64 = 200 * 1024 * 1024;

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(std::time::Duration::from_secs(300)))
        .timeout_connect(Some(std::time::Duration::from_secs(15)))
        .user_agent("tactical-board-updater")
        .build()
        .into()
}

fn get(a: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut r = a.get(url).call().map_err(|e| e.to_string())?;
    r.body_mut().with_config().limit(limit).read_to_vec().map_err(|e| e.to_string())
}

impl Updater {
    pub fn status(&self) -> Status {
        self.0.lock().map(|s| s.clone()).unwrap_or_default()
    }
    fn set(&self, s: Status, ctx: &eframe::egui::Context) {
        if let Ok(mut g) = self.0.lock() {
            *g = s;
        }
        ctx.request_repaint();
    }

    /// `install`: download and replace the app right away instead of only announcing the update.
    pub fn start(&self, ctx: &eframe::egui::Context, install: bool) {
        if matches!(self.status(), Status::Checking | Status::Downloading(_) | Status::Ready(_)) {
            return;
        }
        self.set(Status::Checking, ctx);
        let (me, ctx) = (self.clone(), ctx.clone());
        std::thread::spawn(move || {
            let end = me.run(&ctx, install).unwrap_or_else(Status::Failed);
            me.set(end, &ctx);
        });
    }

    fn run(&self, ctx: &eframe::egui::Context, install: bool) -> Result<Status, String> {
        let a = agent();
        let api = format!("https://api.github.com/repos/{REPO}/releases/latest");
        let json = get(&a, &api, 4 * 1024 * 1024)?;
        let rel: Release = serde_json::from_slice(&json).map_err(|e| e.to_string())?;
        if !rel.offers_update(env!("CARGO_PKG_VERSION")) {
            return Ok(Status::UpToDate);
        }
        let by_hand = Status::Available(rel.tag_name.clone(), format!("https://github.com/{REPO}/releases/latest"));
        let target = install_target().filter(|t| writable(t));
        let (Some(name), Some(target), true) = (asset_name(std::env::consts::OS, std::env::consts::ARCH), target, install) else {
            return Ok(by_hand);
        };
        let (Some(url), Some(sums)) = (rel.url(name), rel.url(CHECKSUMS)) else { return Ok(by_hand) };
        self.set(Status::Downloading(rel.tag_name.clone()), ctx);
        let sums = String::from_utf8(get(&a, sums, 64 * 1024)?).map_err(|e| e.to_string())?;
        let want = checksum(&sums, name).ok_or("checksum missing")?;
        let data = get(&a, url, LIMIT)?;
        verify(&data, want)?;
        replace(&data, name, &target)?;
        Ok(Status::Ready(rel.tag_name))
    }
}

fn verify(data: &[u8], want: &str) -> Result<(), String> {
    use sha2::Digest;
    let got: String = sha2::Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect();
    if got.eq_ignore_ascii_case(want) { Ok(()) } else { Err("checksum does not match".into()) }
}

/// What gets replaced: the program file, or the whole `.app` bundle on macOS.
fn install_target() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    if cfg!(target_os = "macos") {
        return exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(Path::to_path_buf);
    }
    // Never touch a development build.
    if exe.components().any(|c| c.as_os_str() == "target") { None } else { Some(exe) }
}

fn writable(target: &Path) -> bool {
    let Some(dir) = target.parent() else { return false };
    let probe = dir.join(format!(".tactical-board-{}", std::process::id()));
    let ok = fs::write(&probe, b"").is_ok();
    let _ = fs::remove_file(probe);
    ok
}

fn aside(target: &Path) -> PathBuf {
    let mut s = target.as_os_str().to_owned();
    s.push(".old");
    s.into()
}

fn remove(p: &Path) {
    let _ = if p.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) };
}

/// Unpack the archive beside the target, then swap. The old version is restored if the swap fails.
fn replace(data: &[u8], name: &str, target: &Path) -> Result<(), String> {
    let e = |e: std::io::Error| e.to_string();
    let file = target.file_name().ok_or("no file name")?;
    let dir = target.parent().ok_or("no folder")?.join(format!(".tactical-board-update-{}", std::process::id()));
    remove(&dir);
    fs::create_dir_all(&dir).map_err(e)?;
    let result = (|| {
        if name.ends_with(".zip") {
            zip::ZipArchive::new(Cursor::new(data)).and_then(|mut z| z.extract(&dir)).map_err(|e| e.to_string())?;
        } else {
            tar::Archive::new(flate2::read::GzDecoder::new(data)).unpack(&dir).map_err(e)?;
        }
        let ship = if cfg!(target_os = "macos") { "Tactical Board.app" } else if cfg!(windows) { "tactical-board.exe" } else { "tactical-board" };
        let fresh = find(&dir, ship, 3).ok_or_else(|| format!("{} not in archive", file.to_string_lossy()))?;
        let old = aside(target);
        remove(&old);
        fs::rename(target, &old).map_err(e)?;
        if let Err(err) = fs::rename(&fresh, target) {
            let _ = fs::rename(&old, target);
            return Err(err.to_string());
        }
        Ok(())
    })();
    remove(&dir);
    result
}

fn find(dir: &Path, name: &str, depth: u8) -> Option<PathBuf> {
    let list: Vec<PathBuf> = fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).collect();
    // On Linux the folder in the archive has the same name as the program inside it.
    let folder = name.ends_with(".app");
    if let Some(p) = list.iter().find(|p| p.is_dir() == folder && p.file_name().is_some_and(|n| n == name)) {
        return Some(p.clone());
    }
    if depth == 0 {
        return None;
    }
    list.iter().filter(|p| p.is_dir()).find_map(|p| find(p, name, depth - 1))
}

/// Remove what the last update left behind; the old program could not delete itself while running.
pub fn clean_up() {
    if let Some(t) = install_target() {
        remove(&aside(&t));
    }
}

pub fn restart() {
    let Some(t) = install_target() else { return };
    let _ = if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg("-n").arg(&t).spawn()
    } else {
        std::process::Command::new(&t).spawn()
    };
}

/// Used by the release workflow to prove that a packaged build can update itself.
pub fn self_test(archive: &Path) -> Result<(), String> {
    let mut data = vec![];
    fs::File::open(archive).and_then(|mut f| f.read_to_end(&mut data)).map_err(|e| e.to_string())?;
    let target = install_target().ok_or("not an installed copy")?;
    let name = archive.file_name().unwrap_or_default().to_string_lossy().into_owned();
    replace(&data, &name, &target)?;
    if target.exists() && aside(&target).exists() { Ok(()) } else { Err("replacement missing".into()) }
}

#[cfg(all(test, not(target_os = "macos")))]
mod tests {
    use super::*;
    use std::io::Write;

    fn archive(name: &str, body: &[u8]) -> (Vec<u8>, &'static str) {
        if cfg!(windows) {
            let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
            z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(body).unwrap();
            (z.finish().unwrap().into_inner(), "a.zip")
        } else {
            let mut t = tar::Builder::new(flate2::write::GzEncoder::new(vec![], Default::default()));
            let mut h = tar::Header::new_gnu();
            h.set_size(body.len() as u64);
            h.set_mode(0o755);
            t.append_data(&mut h, name, body).unwrap();
            (t.into_inner().unwrap().finish().unwrap(), "a.tar.gz")
        }
    }

    #[test]
    fn swaps_the_program_and_keeps_it_when_the_archive_is_wrong() {
        let dir = std::env::temp_dir().join(format!("tb-update-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe = if cfg!(windows) { "tactical-board.exe" } else { "tactical-board" };
        let target = dir.join("renamed-by-user.bin");
        fs::write(&target, b"old").unwrap();

        let (bad, name) = archive("something-else", b"new");
        assert!(replace(&bad, name, &target).is_err());
        assert!(replace(b"garbage", name, &target).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"old");

        let (good, name) = archive(&format!("tactical-board/{exe}"), b"new");
        replace(&good, name, &target).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(fs::read(aside(&target)).unwrap(), b"old");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2, "temporary files left behind");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn tampered_downloads_are_refused() {
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(verify(b"abc", abc).is_ok() && verify(b"abd", abc).is_err());
    }
}
