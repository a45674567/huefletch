//! Portable parts of the Classic system, palette, Import and gesture settings.
use crate::{
    commands::Step,
    controls::{Profile, valid_key},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Favorite {
    pub title: String,
    pub action: Step,
}
impl Favorite {
    pub fn valid(&self) -> bool {
        !self.title.trim().is_empty()
            && self.title.chars().count() <= 100
            && !self.title.chars().any(char::is_control)
            && self.action.valid()
            && self.action.delay == 0.
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shortcuts {
    pub classic: crate::classic::Defaults,
    pub combo: String,
    pub reference: String,
    pub palette: String,
    pub pause: String,
    pub import: [String; 3],
    pub advance: bool,
    pub pin: bool,
    pub favorites: Vec<Favorite>,
    pub require_button: bool,
    pub double_reset: bool,
    pub middle_reset: bool,
    pub navigate: bool,
    pub arrows: bool,
    pub follow_mask: bool,
    pub reveal: bool,
    pub hud: bool,
    pub hud_scale: f32,
}
impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            classic: Default::default(),
            combo: "Tab".into(),
            reference: "Combo+H".into(),
            palette: "Grave".into(),
            pause: "Ctrl+Escape".into(),
            import: Default::default(),
            advance: false,
            pin: false,
            favorites: vec![],
            require_button: true,
            double_reset: true,
            middle_reset: true,
            navigate: false,
            arrows: true,
            follow_mask: true,
            reveal: false,
            hud: true,
            hud_scale: 1.,
        }
    }
}
pub fn optional(s: &str) -> Option<String> {
    (!s.is_empty()).then(|| s.into())
}
pub fn system_key(s: &str) -> bool {
    let base = s.strip_prefix("Shift+").unwrap_or(s);
    !s.contains("Combo+")
        && (valid_key(s)
            || matches!(
                base,
                "Tab"
                    | "Grave"
                    | "F1"
                    | "F2"
                    | "F3"
                    | "F4"
                    | "F5"
                    | "F6"
                    | "F7"
                    | "F8"
                    | "F9"
                    | "F10"
                    | "F11"
                    | "F12"
            ))
}
impl Shortcuts {
    pub fn label(&self, chord: &str) -> String {
        if chord.is_empty() {
            return "Off".into();
        }
        chord.replace(
            "Combo+",
            &format!(
                "{}+",
                if self.combo.is_empty() {
                    "(off)"
                } else {
                    &self.combo
                }
            ),
        )
    }
    pub fn valid(&self) -> bool {
        let mut set = std::collections::BTreeSet::new();
        let mut import = std::collections::BTreeSet::new();
        [&self.combo, &self.palette, &self.reference, &self.pause]
            .into_iter()
            .filter(|k| !k.is_empty())
            .all(|k| {
                (system_key(k)
                    || (k == &self.pause && k == "Ctrl+Escape")
                    || (k == &self.reference && valid_key(k)))
                    && set.insert(k)
            })
            && self
                .import
                .iter()
                .filter(|k| !k.is_empty())
                .all(|k| system_key(k) && k != &self.pause && import.insert(k))
            && self.classic.valid()
            && (0.75..=2.).contains(&self.hud_scale)
            && self.favorites.len() <= 100
            && self.favorites.iter().all(Favorite::valid)
    }
    pub fn conflict(&self, p: &Profile) -> bool {
        let assigned = |key: &str| {
            !key.is_empty()
                && (p
                    .keys
                    .values()
                    .chain(p.increase.values())
                    .chain(p.decrease.values())
                    .any(|v| v == key)
                    || p.commands.iter().any(|c| c.chord == key))
        };
        [&self.combo, &self.palette, &self.reference, &self.pause]
            .iter()
            .any(|s| assigned(s))
    }
}
