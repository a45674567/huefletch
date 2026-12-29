//! The Alpha 8 Lightroom shortcut reference. Defaults are advisory and never
//! synthesize keystrokes. Linux users select the OS running the Classic host.
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Deserialize)]
struct Book {
    sections: Vec<Section>,
    languages: Vec<Language>,
}
#[derive(Deserialize)]
struct Section {
    id: String,
    contexts: Vec<String>,
    shortcuts: Vec<Shortcut>,
}
#[derive(Deserialize)]
struct Shortcut {
    action: String,
    #[serde(default)]
    contexts: Option<Vec<String>>,
    #[serde(rename = "importRole")]
    role: Option<String>,
    #[serde(flatten)]
    keys: Keys,
}
#[derive(Deserialize)]
struct Keys {
    windows: Vec<String>,
    mac: Vec<String>,
}
#[derive(Deserialize)]
struct Replacement {
    section: String,
    action: String,
    #[serde(flatten)]
    keys: Keys,
}
#[derive(Deserialize)]
struct Language {
    id: String,
    overrides: Vec<Replacement>,
}
static BOOK: LazyLock<Book> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../Shared/lightroom-shortcuts.json"))
        .expect("embedded Classic shortcut list")
});
pub const LANGUAGES: [(&str, &str); 16] = [
    ("en", "English"),
    ("de", "German"),
    ("es", "Spanish"),
    ("fr", "French"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("nl", "Dutch"),
    ("pt", "Brazilian Portuguese"),
    ("sv", "Swedish"),
    ("zh_cn", "Simplified Chinese"),
    ("zh_tw", "Traditional Chinese"),
    ("ru", "Russian"),
    ("pl", "Polish"),
    ("no", "Norwegian"),
    ("th", "Thai"),
];

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Defaults {
    pub mac: bool,
    pub language: String,
}
impl Default for Defaults {
    fn default() -> Self {
        Self {
            mac: cfg!(target_os = "macos"),
            language: "en".into(),
        }
    }
}
impl Defaults {
    pub fn valid(&self) -> bool {
        LANGUAGES.iter().any(|(id, _)| *id == self.language)
    }
    pub fn rows(
        &self,
        scope: &str,
    ) -> impl Iterator<Item = (&'static str, &'static str, Option<&'static str>)> {
        let lang = BOOK.languages.iter().find(|l| l.id == self.language);
        let mac = self.mac;
        BOOK.sections.iter().flat_map(move |section| {
            section
                .shortcuts
                .iter()
                .filter(move |s| {
                    s.contexts
                        .as_ref()
                        .unwrap_or(&section.contexts)
                        .iter()
                        .any(|c| c == scope)
                })
                .flat_map(move |s| {
                    let keys = lang
                        .and_then(|l| {
                            l.overrides
                                .iter()
                                .find(|o| o.section == section.id && o.action == s.action)
                        })
                        .map_or(&s.keys, |o| &o.keys);
                    let chords = if mac { &keys.mac } else { &keys.windows };
                    chords
                        .iter()
                        .map(move |k| (k.as_str(), s.action.as_str(), s.role.as_deref()))
                })
        })
    }
    pub fn label(&self, key: &str) -> String {
        if self.mac {
            key.replace("Primary", "Command").replace("Alt+", "Option+")
        } else {
            key.replace("Primary", "Ctrl")
        }
    }
    pub fn collision(&self, scope: &str, key: &str, role: Option<&str>) -> Option<&'static str> {
        let base = key.strip_prefix("Shift+").unwrap_or(key);
        if key.is_empty()
            || key.contains("Combo+")
            || base == "Grave"
            || (base.len() == 1 && !base.as_bytes()[0].is_ascii_alphanumeric())
        {
            return None;
        }
        self.rows(scope)
            .find(|(k, _, r)| *k == key && (role.is_none() || role != *r))
            .map(|(_, a, _)| a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_language_resolves_its_overrides() {
        assert_eq!(
            BOOK.sections
                .iter()
                .map(|s| s.shortcuts.len())
                .sum::<usize>(),
            242
        );
        assert_eq!(LANGUAGES.len(), BOOK.languages.len());
        for lang in &BOOK.languages {
            for mac in [true, false] {
                let d = Defaults {
                    mac,
                    language: lang.id.clone(),
                };
                assert!(d.valid());
                for r in &lang.overrides {
                    let keys = if mac { &r.keys.mac } else { &r.keys.windows };
                    for key in keys {
                        assert!(
                            ["develop", "library", "import"]
                                .iter()
                                .any(|s| d.rows(s).any(|(k, a, _)| a == r.action && k == key))
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn respects_context_import_roles_and_platform() {
        let mut d = Defaults {
            mac: true,
            ..Default::default()
        };
        assert!(
            d.collision("library", "C", None)
                .unwrap()
                .contains("Compare")
        );
        assert_eq!(d.collision("import", "P", Some("include")), None);
        assert!(d.collision("import", "P", Some("exclude")).is_some());
        assert_eq!(d.collision("develop", "Combo+R", None), None);
        assert_eq!(d.collision("develop", "[", None), None);
        assert!(
            d.rows("develop")
                .any(|(k, a, _)| a == "Redo" && d.label(k) == "Shift+Command+Z")
        );
        d.mac = false;
        assert!(
            d.rows("develop")
                .any(|(k, a, _)| a == "Redo (Windows only)" && d.label(k) == "Ctrl+Y")
        );
        assert!(
            d.rows("develop")
                .any(|(k, a, _)| a == "Redo" && d.label(k) == "Shift+Ctrl+Z")
        );
        d.language = "es".into();
        assert!(
            d.collision("library", "H", None)
                .unwrap()
                .contains("Compare")
        );
        assert!(d.collision("library", "C", None).is_none());
        d.language = "invalid".into();
        assert!(!d.valid());
    }
}
