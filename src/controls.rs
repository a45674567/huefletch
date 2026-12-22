use crate::panel::{Reading, Space};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

#[derive(Deserialize)]
pub struct Param {
    pub id: String,
    pub label: String,
    pub section: String,
    pub scope: String,
    pub normal: f64,
    pub coarse: f64,
}
pub static CATALOG: LazyLock<Vec<Param>> = LazyLock::new(|| {
    #[derive(Deserialize)]
    struct Data {
        parameters: Vec<Param>,
    }
    serde_json::from_str::<Data>(include_str!("../Shared/parameters.json"))
        .expect("bundled catalog")
        .parameters
});
pub fn param(id: &str) -> Option<&'static Param> {
    CATALOG.iter().find(|p| p.id == id && p.scope == "develop")
}
pub const COLORS: [&str; 8] = [
    "Red", "Orange", "Yellow", "Green", "Aqua", "Blue", "Purple", "Magenta",
];
pub const GRADES: [&str; 4] = ["Shadows", "Midtones", "Highlights", "Global"];
pub const PRESET_FIELDS: [&str; 11] = [
    "Exposure",
    "Contrast",
    "Highlights",
    "Shadows",
    "Whites",
    "Blacks",
    "Texture",
    "Clarity",
    "Dehaze",
    "Vibrance",
    "Saturation",
];
pub const LAYOUTS: [&str; 13] = [
    "Light",
    "Presence",
    "Portrait",
    "Landscape",
    "Curve",
    "Mixer",
    "Grading",
    "Presets",
    "Mask",
    "Mask detail",
    "Crop",
    "Remove",
    "Library",
];
pub fn layout(
    index: usize,
    color: usize,
    grade: usize,
) -> (Space, Vec<String>, Option<&'static str>) {
    let (area, ids, tool) = match index {
        0 => (Space::Develop, &PRESET_FIELDS[..6], None),
        1 => (Space::Develop, &PRESET_FIELDS[6..], None),
        2 => (
            Space::Develop,
            &[
                "Exposure",
                "Highlights",
                "Shadows",
                "Texture",
                "Clarity",
                "Tint",
            ][..],
            None,
        ),
        3 => (
            Space::Develop,
            &[
                "Exposure",
                "Contrast",
                "Highlights",
                "Shadows",
                "Dehaze",
                "Vibrance",
            ][..],
            None,
        ),
        4 => (
            Space::Develop,
            &[
                "ParametricHighlights",
                "ParametricLights",
                "ParametricDarks",
                "ParametricShadows",
            ][..],
            None,
        ),
        5 => {
            return (
                Space::Develop,
                ["Hue", "Saturation", "Luminance"]
                    .map(|x| format!("{x}Adjustment{}", COLORS[color % 8]))
                    .to_vec(),
                None,
            );
        }
        6 => {
            let ids = match grade % 4 {
                0 => [
                    "SplitToningShadowHue",
                    "SplitToningShadowSaturation",
                    "ColorGradeShadowLum",
                ],
                1 => [
                    "ColorGradeMidtoneHue",
                    "ColorGradeMidtoneSat",
                    "ColorGradeMidtoneLum",
                ],
                2 => [
                    "SplitToningHighlightHue",
                    "SplitToningHighlightSaturation",
                    "ColorGradeHighlightLum",
                ],
                _ => [
                    "ColorGradeGlobalHue",
                    "ColorGradeGlobalSat",
                    "ColorGradeGlobalLum",
                ],
            };
            return (
                Space::Develop,
                ids.into_iter()
                    .chain(["ColorGradeBlending", "SplitToningBalance"])
                    .map(str::to_owned)
                    .collect(),
                None,
            );
        }
        7 => (
            Space::Develop,
            &["Exposure", "Contrast", "Vibrance"][..],
            Some("preset"),
        ),
        8 => (
            Space::Masking,
            &[
                "local_Exposure",
                "local_Contrast",
                "local_Highlights",
                "local_Shadows",
                "local_Whites",
                "local_Blacks",
            ][..],
            None,
        ),
        9 => (
            Space::Masking,
            &[
                "local_Texture",
                "local_Clarity",
                "local_Dehaze",
                "local_Saturation",
            ][..],
            None,
        ),
        10 => (Space::Crop, &["straightenAngle"][..], Some("compose")),
        11 => (Space::Remove, &[][..], None),
        _ => (Space::Library, &[][..], None),
    };
    (area, ids.iter().map(|s| s.to_string()).collect(), tool)
}

pub fn practice(key: &str) -> Reading {
    let (minimum, maximum) = match key {
        "Exposure" | "local_Exposure" => (-5., 5.),
        "straightenAngle" => (-45., 45.),
        k if k.ends_with("Hue") => (0., 360.),
        k if k.starts_with("ColorGrade") && (k.ends_with("Sat") || k.ends_with("Blending")) => {
            (0., 100.)
        }
        k if k.starts_with("SplitToning") && k.ends_with("Saturation") => (0., 100.),
        _ => (-100., 100.),
    };
    Reading {
        value: if key == "ColorGradeBlending" { 50. } else { 0. },
        minimum,
        maximum,
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub version: u32,
    pub keys: BTreeMap<String, String>,
    pub inverted: bool,
    pub light: bool,
    pub coarse: bool,
    pub step: f64,
    pub cc: u8,
    pub format: u8,
    pub channel: u8,
}
impl Default for Profile {
    fn default() -> Self {
        let data: serde_json::Value =
            serde_json::from_str(include_str!("../Shared/fixtures/standard-layout.json")).unwrap();
        let mut keys: BTreeMap<String, String> =
            serde_json::from_value(data["develop"]["dial"].clone()).unwrap();
        // Only show editable bindings for controls offered by the port.
        keys.retain(|k, _| bindings().contains(k));
        Self {
            version: 1,
            keys,
            inverted: false,
            light: false,
            coarse: false,
            step: 1.,
            cc: 16,
            format: 0,
            channel: 1,
        }
    }
}
pub fn bindings() -> BTreeSet<String> {
    let mut result = BTreeSet::new();
    for i in 0..LAYOUTS.len() {
        for c in 0..8 {
            result.extend(layout(i, c, c).1)
        }
    }
    result
}
impl Profile {
    pub fn valid(&self) -> bool {
        let available = bindings();
        let mut used = BTreeSet::new();
        self.version == 1
            && self.cc < 128
            && (1..=16).contains(&self.channel)
            && self.format < 3
            && (0.1..=10.).contains(&self.step)
            && self.keys.iter().all(|(k, v)| {
                available.contains(k)
                    && v.len() == 1
                    && v.bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
                    && used.insert(v)
            })
    }
    pub fn assign(&mut self, id: &str, key: &str) {
        if !bindings().contains(id) {
            return;
        }
        if key.is_empty() {
            self.keys.remove(id);
        } else if key.len() == 1
            && key
                .bytes()
                .all(|x| x.is_ascii_uppercase() || x.is_ascii_digit())
        {
            self.keys.retain(|_, v| v != key);
            self.keys.insert(id.into(), key.into());
        }
    }
    pub fn ticks(&self, bytes: &[u8]) -> Option<i32> {
        let &[status, cc, v] = bytes else { return None };
        if status != 0xb0 + self.channel - 1 || cc != self.cc || v > 127 {
            return None;
        }
        let x = i32::from(v);
        let delta = match self.format {
            0 if x >= 64 => x - 128,
            0 => x,
            1 => x - 64,
            2 if x >= 64 => 64 - x,
            2 => x,
            _ => return None,
        };
        if delta == 0 || delta.abs() > 32 {
            return None;
        }
        Some(if self.inverted { -delta } else { delta })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layouts_use_catalog() {
        assert_eq!(CATALOG.len(), 148);
        for id in bindings() {
            assert!(param(&id).is_some(), "{id}");
            assert!(practice(&id).valid());
        }
    }
    #[test]
    fn keys_stay_unique() {
        let mut p = Profile::default();
        assert!(p.valid());
        p.assign("Contrast", "Q");
        assert!(p.valid());
        assert!(!p.keys.contains_key("Exposure"));
        p.keys.insert("Exposure".into(), "Q".into());
        assert!(!p.valid());
    }
    #[test]
    fn relative_encoders() {
        for (format, minus, plus) in [(0, 127, 1), (1, 63, 65), (2, 65, 1)] {
            let p = Profile {
                format,
                ..Profile::default()
            };
            assert_eq!(p.ticks(&[176, 16, minus]), Some(-1));
            assert_eq!(p.ticks(&[176, 16, plus]), Some(1));
            assert_eq!(p.ticks(&[177, 16, plus]), None);
            assert_eq!(p.ticks(&[176, 17, plus]), None);
        }
    }
}
