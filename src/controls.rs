use crate::commands::{self, parameter, scope_of};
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
    #[serde(rename = "maxDelta")]
    pub max_delta: f64,
    #[serde(default)]
    pub enumerated: bool,
    pub coarse: f64,
    #[serde(rename = "stepMin")]
    pub step_min: f64,
    #[serde(rename = "stepMax")]
    pub step_max: f64,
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
    #[serde(default)]
    pub shortcuts: crate::shortcuts::Shortcuts,
    #[serde(default)]
    pub view: crate::setups::View,
    #[serde(default)]
    pub commands: Vec<commands::Command>,
    pub keys: BTreeMap<String, String>,
    #[serde(default)]
    pub decrease: BTreeMap<String, String>,
    #[serde(default)]
    pub increase: BTreeMap<String, String>,
    #[serde(default)]
    pub steps: BTreeMap<String, [f64; 2]>,
    #[serde(default = "custom_default")]
    pub custom: Vec<String>,
    #[serde(default = "more_layouts")]
    pub extra: [Vec<String>; 5],
    #[serde(default = "layout_names")]
    pub titles: [String; 6],
    #[serde(default)]
    pub menus: BTreeMap<String, [String; 8]>,
    #[serde(default)]
    pub workspace_keys: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    pub paired_wheel: bool,
    #[serde(default)]
    pub accelerate: bool,
    #[serde(default = "default_drag")]
    pub drag_points: f64,
    #[serde(default = "default_points")]
    pub trackpad_points: f32,
    pub inverted: bool,
    pub light: bool,
    pub coarse: bool,
    pub step: f64,
    pub cc: u8,
    pub format: u8,
    pub channel: u8,
}
fn more_layouts() -> [Vec<String>; 5] {
    [1, 2, 3, 4, 5].map(|idx| layout(idx, 0, 0).1)
}
fn layout_names() -> [String; 6] {
    std::array::from_fn(|i| format!("Layout {}", i + 1))
}
fn custom_default() -> Vec<String> {
    layout(0, 0, 0).1
}
pub fn custom_options() -> BTreeSet<String> {
    let mut items = BTreeSet::new();
    for idx in 0..8 {
        for channel in 0..8 {
            items.extend(layout(idx, channel, channel).1);
        }
    }
    items
}
fn default_drag() -> f64 {
    6.
}
fn default_points() -> f32 {
    12.
}
impl Default for Profile {
    fn default() -> Self {
        let data: serde_json::Value =
            serde_json::from_str(include_str!("../Shared/fixtures/standard-layout.json")).unwrap();
        let mut keys: BTreeMap<String, String> =
            serde_json::from_value(data["develop"]["dial"].clone()).unwrap();
        for (id, k) in data["library"]["dial"].as_object().unwrap() {
            keys.insert(format!("library/{id}"), k.as_str().unwrap().into());
        }
        Self {
            version: 1,
            shortcuts: Default::default(),
            commands: commands::defaults(),
            view: Default::default(),
            keys,
            decrease: BTreeMap::new(),
            increase: BTreeMap::new(),
            steps: BTreeMap::new(),
            custom: custom_default(),
            extra: more_layouts(),
            titles: layout_names(),
            menus: BTreeMap::new(),
            workspace_keys: Default::default(),
            paired_wheel: false,
            accelerate: false,
            drag_points: default_drag(),
            trackpad_points: default_points(),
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
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    #[default]
    Dial,
    Decrease,
    Increase,
}
impl Binding {
    pub const ALL: [Self; 3] = [Self::Dial, Self::Decrease, Self::Increase];
    pub fn label(self) -> &'static str {
        match self {
            Self::Dial => "Hold",
            Self::Decrease => "Step −",
            Self::Increase => "Step +",
        }
    }
}
pub fn valid_key(key: &str) -> bool {
    let key = key.strip_prefix("Shift+").unwrap_or(key);
    let key = key.strip_prefix("Combo+").unwrap_or(key);
    key.len() == 1
        && key
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b"[]".contains(&b))
}
impl Profile {
    pub fn slot(&self, i: usize) -> &[String] {
        if i == 0 {
            &self.custom
        } else {
            &self.extra[i - 1]
        }
    }
    pub fn replace_slot(&mut self, i: usize, title: &str, ids: Vec<String>) {
        self.view.reorder(i, self.slot(i).to_vec(), &ids);
        if i == 0 {
            self.custom = ids
        } else {
            self.extra[i - 1] = ids
        }
        self.titles[i] = title.trim().to_owned();
    }
    pub fn valid(&self) -> bool {
        let mut used = BTreeSet::new();
        let options = custom_options();
        self.version == 1
            && self.shortcuts.valid()
            && self.view.valid(self)
            && self.menus_valid()
            && self.commands_valid()
            && self.keys.values().all(|v| !v.contains("Combo+"))
            && self.titles.iter().all(|s| {
                !s.trim().is_empty() && s.chars().count() <= 24 && !s.chars().any(char::is_control)
            })
            && self
                .titles
                .iter()
                .map(|s| s.trim().to_lowercase())
                .collect::<BTreeSet<_>>()
                .len()
                == 6
            && std::iter::once(&self.custom).chain(&self.extra).all(|ids| {
                (1..=6).contains(&ids.len())
                    && ids.iter().all(|k| options.contains(k))
                    && ids.iter().collect::<BTreeSet<_>>().len() == ids.len()
            })
            && (4.0..=40.0).contains(&self.trackpad_points)
            && (1.0..=30.).contains(&self.drag_points)
            && self.cc < 128
            && (1..=16).contains(&self.channel)
            && self.format < 3
            && (0.1..=10.).contains(&self.step)
            && self.steps.iter().all(|(id, values)| {
                parameter(id)
                    .is_some_and(|p| values.iter().all(|s| (p.step_min..=p.step_max).contains(s)))
            })
            && self
                .keys
                .iter()
                .chain(&self.decrease)
                .chain(&self.increase)
                .all(|(k, v)| {
                    parameter(k).is_some() && valid_key(v) && used.insert((scope_of(k), v))
                })
    }
    pub fn dial_key(&self, id: &str) -> Option<&str> {
        self.assigned(Binding::Dial, id)
    }
    pub fn assigned(&self, kind: Binding, id: &str) -> Option<&str> {
        let map = self.keymap(kind);
        map.get(id)
            .or_else(|| {
                self.shortcuts
                    .follow_mask
                    .then_some(id)
                    .and_then(|s| s.strip_prefix("local_"))
                    .and_then(|global| map.get(global))
            })
            .map(String::as_str)
    }
    pub fn keymap(&self, kind: Binding) -> &BTreeMap<String, String> {
        match kind {
            Binding::Dial => &self.keys,
            Binding::Decrease => &self.decrease,
            Binding::Increase => &self.increase,
        }
    }
    pub fn increments(&self, p: &Param) -> [f64; 2] {
        self.steps
            .get(&commands::parameter_key(p))
            .copied()
            .unwrap_or([p.normal, p.coarse])
    }
    pub fn bind(&mut self, kind: Binding, id: &str, key: &str) {
        if parameter(id).is_none()
            || !(key.is_empty() || valid_key(key))
            || (kind == Binding::Dial && key.contains("Combo+"))
            || self.conflict(kind, id, key)
        {
            return;
        }
        for m in [&mut self.keys, &mut self.decrease, &mut self.increase] {
            m.retain(|k, v| scope_of(k) != scope_of(id) || v != key);
        }
        let m = match kind {
            Binding::Dial => &mut self.keys,
            Binding::Decrease => &mut self.decrease,
            Binding::Increase => &mut self.increase,
        };
        if key.is_empty() {
            m.remove(id);
        } else {
            m.insert(id.into(), key.into());
        }
    }
    pub fn assign(&mut self, id: &str, key: &str) {
        self.bind(Binding::Dial, id, key)
    }
    pub fn ticks(&self, bytes: &[u8]) -> Option<i32> {
        let &[status, cc, v] = bytes else { return None };
        if status != 0xb0 + self.channel - 1 || cc != self.cc || v > 127 {
            return None;
        }
        let delta = crate::midi::ticks(self.format, v).filter(|&n| n != 0)?;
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
    fn custom_layout_is_scoped() {
        let mut p = Profile {
            custom: vec!["Exposure".into(), "local_Exposure".into()],
            ..Profile::default()
        };
        assert!(!p.valid());
        p.custom[1] = "Exposure".into();
        assert!(!p.valid());
        p.custom[1] = "Contrast".into();
        assert!(p.valid());
        p.custom.clear();
        assert!(!p.valid());
    }
    #[test]
    fn layouts_migrate_and_validate() {
        let mut old = serde_json::to_value(Profile::default()).unwrap();
        for key in ["extra", "titles", "menus", "commands"] {
            old.as_object_mut().unwrap().remove(key);
        }
        let mut p: Profile = serde_json::from_value(old).unwrap();
        assert!(p.valid());
        let initial = p.custom.clone();
        p.replace_slot(5, "Portrait mix", vec!["Clarity".into()]);
        assert_eq!(p.slot(0), initial);
        assert!(p.valid());
        p.titles[4] = " PORTRAIT MIX ".into();
        assert!(!p.valid());
        p.titles[4] = "Landscape mix".into();
        p.extra[4].push("local_Exposure".into());
        assert!(!p.valid());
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

/// Wheel notches and high-resolution trackpad travel are different units.
#[derive(Default)]
pub struct ScrollSteps {
    target: Option<usize>,
    points: f32,
    pair: Option<i32>,
}
impl ScrollSteps {
    pub fn focus(&mut self, key: Option<usize>) {
        if self.target != key {
            self.target = key;
            self.points = 0.;
            self.pair = None;
        }
    }
    pub fn point(&mut self, y: f32, threshold: f32) -> i32 {
        if !y.is_finite() || !threshold.is_finite() || y == 0. || self.target.is_none() {
            return 0;
        }
        let threshold = threshold.clamp(4., 40.);
        if y.signum() != self.points.signum() {
            self.points = 0.;
        }
        self.points += y;
        let steps = (self.points / threshold).trunc();
        self.points %= threshold;
        steps.clamp(-10., 10.) as i32
    }
    pub fn line(&mut self, y: f32, paired: bool) -> i32 {
        if !y.is_finite() || y == 0. || self.target.is_none() {
            return 0;
        }
        let ticks = y.signum() as i32 * (y.abs().clamp(1., 10.) as i32);
        if paired && self.pair == Some(ticks) {
            self.pair = None;
            return 0;
        }
        self.pair = paired.then_some(ticks);
        ticks
    }
}
#[cfg(test)]
mod scroll_tests {
    use super::*;
    #[test]
    fn fractional_trackpad_motion_is_not_a_notch() {
        let mut s = ScrollSteps::default();
        s.focus(Some(0));
        for _ in 0..11 {
            assert_eq!(s.point(1., 12.), 0);
        }
        assert_eq!(s.point(1., 12.), 1);
        assert_eq!(s.point(10000., 12.), 10);
        assert_eq!(s.point(-11., 12.), 0);
        assert_eq!(s.point(1., 12.), 0);
        s.focus(Some(1));
        assert_eq!(s.point(11., 12.), 0);
        s.focus(None);
        assert_eq!(s.line(-3., false), 0);
        assert_eq!(s.point(f32::NAN, 12.), 0);
    }
    #[test]
    fn paired_and_standard_wheel_devices() {
        let mut s = ScrollSteps::default();
        s.focus(Some(1));
        for n in [1., -1., 3., 0.25] {
            let one = s.line(n, false);
            assert_ne!(one, 0);
            assert_eq!(s.line(n, true), one);
            assert_eq!(s.line(n, true), 0)
        }
    }
}
