//! Rules for updating from GitHub Releases. Network access lives in the app.
use serde::Deserialize;

pub const REPO: &str = "iN4sser/Tactical-Board";
pub const SITE: &str = "https://in4sser.github.io/Tactical-Board/";
pub const CHECKSUMS: &str = "SHA256SUMS";

#[derive(Clone, Debug, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    pub html_url: String,
    pub assets: Vec<Asset>,
}

fn version(v: &str) -> Option<[u64; 3]> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let mut p = v.split('.').map(|n| n.parse().ok());
    let out = [p.next()??, p.next()??, p.next()??];
    p.next().is_none().then_some(out)
}

/// Strictly newer, and only for plain `major.minor.patch` versions.
pub fn is_newer(tag: &str, current: &str) -> bool {
    matches!((version(tag), version(current)), (Some(a), Some(b)) if a > b)
}

/// The archive the updater downloads on this system.
pub fn asset_name(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("windows", "x86_64" | "aarch64") => Some("tactical-board-windows-x64.zip"),
        ("macos", _) => Some("tactical-board-macos-universal.zip"),
        ("linux", "x86_64") => Some("tactical-board-linux-x64.tar.gz"),
        _ => None,
    }
}

impl Release {
    pub fn offers_update(&self, current: &str) -> bool {
        !self.draft && !self.prerelease && is_newer(&self.tag_name, current)
    }
    /// Download address, accepted only from this project's own releases.
    /// GitHub ignores upper and lower case in repository names, so this does too.
    pub fn url(&self, name: &str) -> Option<&str> {
        let a = self.assets.iter().find(|a| a.name == name)?;
        let base = format!("https://github.com/{REPO}/releases/download/");
        let own = a.browser_download_url.get(..base.len()).is_some_and(|b| b.eq_ignore_ascii_case(&base));
        own.then_some(a.browser_download_url.as_str())
    }
}

/// Look up a file in `sha256sum` output.
pub fn checksum<'a>(sums: &'a str, name: &str) -> Option<&'a str> {
    sums.lines().find_map(|l| {
        let (hash, file) = l.split_once(char::is_whitespace)?;
        let ok = hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit());
        (ok && file.trim().trim_start_matches('*') == name).then_some(hash)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(is_newer("v1.10.0", "1.9.9"));
        for (a, b) in [("v1.0.0", "1.0.0"), ("v0.9.9", "1.0.0"), ("v2.0.0-beta", "1.0.0"), ("nightly", "1.0.0")] {
            assert!(!is_newer(a, b), "{a} {b}");
        }
    }

    #[test]
    fn checksums_and_urls_are_strict() {
        let h = "a".repeat(64);
        let s = format!("{h}  app.zip\nxyz  other.zip\n");
        assert_eq!(checksum(&s, "app.zip"), Some(h.as_str()));
        assert_eq!(checksum(&s, "other.zip"), None);
        let asset = |u: &str| Asset { name: "x".into(), browser_download_url: u.into() };
        let mut r = Release {
            tag_name: "v2.0.0".into(), body: None, draft: false, prerelease: false,
            html_url: String::new(), assets: vec![asset("https://evil.example/x")],
        };
        assert!(r.offers_update("1.0.0"));
        assert_eq!(r.url("x"), None);
        r.assets = vec![asset(&format!("https://github.com/{REPO}/releases/download/v2.0.0/x"))];
        assert!(r.url("x").is_some());
        r.assets = vec![asset("https://github.com/in4sser/tactical-board/releases/download/v2.0.0/x")];
        assert!(r.url("x").is_some());
        r.prerelease = true;
        assert!(!r.offers_update("1.0.0"));
    }
}
