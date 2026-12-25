//! Interface text in seven languages, from one table (`locales/strings.tsv`).
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

const TABLE: &str = include_str!("../../../locales/strings.tsv");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    En,
    Ar,
    Es,
    Pt,
    Fr,
    De,
    It,
}

impl Lang {
    pub const ALL: [Lang; 7] = [Lang::En, Lang::Ar, Lang::Es, Lang::Pt, Lang::Fr, Lang::De, Lang::It];
    pub fn code(self) -> &'static str {
        ["en", "ar", "es", "pt", "fr", "de", "it"][self as usize]
    }
    /// The language's own name.
    pub fn name(self) -> &'static str {
        ["English", "العربية", "Español", "Português", "Français", "Deutsch", "Italiano"][self as usize]
    }
    pub fn rtl(self) -> bool {
        self == Lang::Ar
    }
    /// Match a system locale such as `pt-BR` or `ar_SA.UTF-8`.
    pub fn from_locale(s: &str) -> Option<Lang> {
        let head = s.get(..2)?.to_ascii_lowercase();
        Lang::ALL.into_iter().find(|l| l.code() == head)
    }
}

fn table() -> &'static HashMap<&'static str, Vec<&'static str>> {
    static T: OnceLock<HashMap<&'static str, Vec<&'static str>>> = OnceLock::new();
    T.get_or_init(|| {
        TABLE
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| {
                let mut c = l.split('\t');
                (c.next().unwrap_or(""), c.collect())
            })
            .collect()
    })
}

/// Translate a key. Falls back to English, then to the key itself. `\n` in the table is a line break.
pub fn tr(lang: Lang, key: &str) -> String {
    let row = table().get(key);
    let text = row.and_then(|r| r.get(lang as usize).or(r.first())).copied().unwrap_or(key);
    text.replace("\\n", "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_is_translated_seven_times() {
        let mut seen = std::collections::HashSet::new();
        for l in TABLE.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let c: Vec<&str> = l.split('\t').collect();
            assert_eq!(c.len(), 8, "wrong column count: {l}");
            assert!(c.iter().all(|s| !s.trim().is_empty()), "empty cell: {l}");
            assert!(seen.insert(c[0]), "duplicate key {}", c[0]);
            assert!(c[2].chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)) || c[2].is_ascii(), "{l}");
            // Placeholders must survive translation.
            for s in &c[2..] {
                assert_eq!(s.matches("{}").count(), c[1].matches("{}").count(), "placeholder: {l}");
            }
        }
    }

    #[test]
    fn every_key_used_in_the_code_exists() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut missing = vec![];
        for dir in ["core/src", "app/src"] {
            for f in std::fs::read_dir(root.join(dir)).unwrap() {
                let text = std::fs::read_to_string(f.unwrap().path()).unwrap();
                for lit in text.split('"').skip(1).step_by(2) {
                    let known = ["sport.", "act.", "badge.", "item.", "dash.", "tip.", "area.", "mow.", "token.",
                        "venue.", "cam.", "kit.", "hair.", "ui.", "tool.", "msg.", "help.", "set.", "exp.",
                        "session.", "block.", "team.", "member.", "sample.", "lib.", "frame.", "obj.", "tut."];
                    let dotted = known.iter().any(|k| lit.starts_with(k))
                        && lit.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_')
                        && !lit.ends_with('.');
                    if dotted && !table().contains_key(lit) {
                        missing.push(lit.to_string());
                    }
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "untranslated keys: {missing:#?}");
    }

    #[test]
    fn system_locales_are_recognised() {
        assert_eq!(Lang::from_locale("pt-BR"), Some(Lang::Pt));
        assert_eq!(Lang::from_locale("ar_SA.UTF-8"), Some(Lang::Ar));
        assert_eq!(Lang::from_locale("ja"), None);
        assert_eq!(Lang::from_locale(""), None);
    }
}
