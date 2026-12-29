//! Data shared with the original Studio and its Lightroom SDK adapter.
use crate::{
    controls::{CATALOG, Param, param},
    panel::{Preset, Space},
    storage,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::Path,
    sync::LazyLock,
};
pub type Values = BTreeMap<String, f64>;
#[derive(Deserialize)]
pub struct Catalog {
    pub filters: Vec<String>,
    pub tools: Vec<String>,
    pub crop: Vec<String>,
    pub recipe: Vec<String>,
    pub recipes: Vec<Values>,
}
pub static DATA: LazyLock<Catalog> =
    LazyLock::new(|| serde_json::from_str(include_str!("../Shared/studio.json")).unwrap());
pub static COMMANDS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../Shared/actions.json"))
        .expect("validated Studio action IDs")
});
pub fn global(p: &Param) -> bool {
    p.scope == "develop"
        && !p.enumerated
        && !["local_", "huefletch.", "Crop", "PresetAmount"]
            .iter()
            .any(|s| p.id.starts_with(s))
}
pub fn sliders() -> impl Iterator<Item = &'static Param> {
    CATALOG.iter().filter(|p| global(p))
}
pub fn local(values: &Values) -> bool {
    (1..=18).contains(&values.len())
        && values
            .iter()
            .all(|(k, v)| k.starts_with("local_") && param(k).is_some() && v.abs() <= 10000.)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Group {
    #[default]
    Sliders,
    Filters,
    Recipe,
    Crop,
    Mono,
    Mixer(usize),
    Grade(usize),
}
impl Group {
    pub fn title(self) -> &'static str {
        match self {
            Self::Grade(_) => "Color grading",
            Self::Sliders => "Sliders",
            Self::Recipe => "Mask recipes",
            Self::Filters => "Library filters",
            Self::Crop => "Crop",
            Self::Mono => "B&W mixer",
            Self::Mixer(_) => "Color mixer",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Recipe => "Recipe",
            Self::Filters => "Filters",
            Self::Mono => "Mono",
            Self::Mixer(i) => ["Hue", "Saturation", "Luminance"]
                .get(i)
                .copied()
                .unwrap_or(""),
            Self::Grade(i) => crate::controls::GRADES.get(i).copied().unwrap_or(""),
            other => other.title(),
        }
    }
    pub fn supports(self, space: Space, create: bool) -> bool {
        if create {
            return self == Self::Recipe && matches!(space, Space::Develop | Space::Masking);
        }
        match self {
            Self::Filters => space == Space::Library,
            Self::Recipe => space == Space::Masking,
            Self::Crop => space == Space::Crop,
            Self::Mixer(i) => i < 3 && space == Space::Develop,
            Self::Grade(i) => i < crate::controls::GRADES.len() && space == Space::Develop,
            _ => space == Space::Develop,
        }
    }
}
#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Debug)]
pub enum Mode {
    #[default]
    Add,
    Replace,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub name: String,
    pub tool: String,
    pub mode: Mode,
    pub values: Values,
}
impl Recipe {
    pub fn example(i: usize) -> Self {
        let values = DATA
            .recipes
            .get(i)
            .filter(|v| !v.is_empty())
            .cloned()
            .unwrap_or_else(|| Values::from([("local_Exposure".into(), 0.2)]));
        Self {
            name: String::new(),
            tool: DATA.tools[0].clone(),
            mode: Mode::Add,
            values,
        }
    }
    pub fn valid(&self) -> bool {
        clean(&self.name, 48) && DATA.tools.contains(&self.tool) && local(&self.values)
    }
}
fn clean(s: &str, n: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= n && !s.chars().any(char::is_control)
}
impl Preset {
    pub fn valid(&self) -> bool {
        (1..=64).contains(&self.id.len())
            && self
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            && clean(&self.name, 256)
            && self.group.chars().count() <= 256
            && !self.group.chars().any(char::is_control)
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Book {
    schema: u8,
    pub recipes: Vec<Recipe>,
    pub pins: Vec<Preset>,
    pub shortcuts: BTreeMap<String, String>,
    #[serde(default)]
    pub preferences: Preferences,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    pub contrast: bool,
    pub right: bool,
    pub reverse: bool,
    pub speed: String,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            contrast: false,
            right: true,
            reverse: false,
            speed: "4".into(),
        }
    }
}
impl Default for Book {
    fn default() -> Self {
        Self {
            schema: 1,
            recipes: vec![],
            pins: vec![],
            shortcuts: BTreeMap::new(),
            preferences: Default::default(),
        }
    }
}
impl Book {
    pub fn valid(&self) -> bool {
        let mut names: BTreeSet<_> = DATA.recipe.iter().map(|s| s.to_lowercase()).collect();
        let mut ids = BTreeSet::new();
        self.schema == 1
            && self.recipes.len() <= 100
            && self.pins.len() <= 100
            && self
                .recipes
                .iter()
                .all(|r| r.valid() && names.insert(r.name.trim().to_lowercase()))
            && self.pins.iter().all(|p| p.valid() && ids.insert(&p.id))
            && self.shortcuts.iter().all(|(key, v)| {
                key.len() == 1
                    && key
                        .bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
                    && COMMANDS.contains(&v.as_str())
            })
            && matches!(self.preferences.speed.as_str(), "2" | "4" | "8")
    }
    pub const SECTIONS: [&'static str; 5] = ["All", "Recipes", "Pins", "Shortcuts", "Preferences"];
    pub fn export(&self, section: &str) -> io::Result<Vec<u8>> {
        if !Self::SECTIONS.contains(&section) || !self.valid() {
            return Err(io::Error::other("Invalid Studio section"));
        }
        let mut value = serde_json::to_value(self)?;
        if section != "All" {
            let key = section.to_lowercase();
            value
                .as_object_mut()
                .unwrap()
                .retain(|k, _| k == "schema" || k == &key);
        }
        value["section"] = serde_json::json!(section);
        value["source"] = serde_json::json!("Huefletch Rust Studio");
        Ok(serde_json::to_vec_pretty(&value)?)
    }
    pub fn load_section(&self, path: &Path, section: &str) -> io::Result<Self> {
        if !path.is_file() || fs::metadata(path)?.len() > 512 * 1024 {
            return Err(io::Error::other("Choose a Studio JSON file up to 512 KB"));
        }
        let mut input: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
        let wrong = || io::Error::other("Select the matching Studio section and a schema 1 file");
        let obj = input.as_object_mut().ok_or_else(wrong)?;
        obj.remove("source");
        let src = obj
            .remove("section")
            .unwrap_or_else(|| serde_json::json!("All"));
        if !Self::SECTIONS.contains(&section)
            || (src != "All" && src != section)
            || input["schema"] != 1
        {
            return Err(wrong());
        }
        let b: Self = if section == "All" {
            serde_json::from_value(input)?
        } else {
            let key = section.to_lowercase();
            let mut current = serde_json::to_value(self)?;
            current[&key] = input.get(&key).ok_or_else(wrong)?.clone();
            serde_json::from_value(current)?
        };
        if !b.valid() {
            return Err(io::Error::other(
                "Invalid Studio file. Check recipes, shortcuts and pins.",
            ));
        }
        Ok(b)
    }
    pub fn saved() -> io::Result<Self> {
        let path = storage::home()?.join("rust-studio.json");
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        Self::default().load_section(&path, "All")
    }
    pub fn save(&self) -> io::Result<()> {
        if !self.valid() {
            return Err(io::Error::other(
                "Check the recipe name, local sliders, pin IDs and shortcuts.",
            ));
        }
        let bytes = serde_json::to_vec_pretty(self)?;
        if bytes.len() > 512 * 1024 {
            return Err(io::Error::other("Studio data exceeds 512 KB"));
        }
        storage::atomic(&storage::home()?.join("rust-studio.json"), &bytes, true)
    }
}

/// Match a chromatic sample to Classic's eight unevenly spaced HSL bands.
pub fn nearest_channel(rgb: [u8; 3]) -> Option<usize> {
    let [r, g, b] = rgb.map(f32::from);
    let high = r.max(g).max(b);
    let span = high - r.min(g).min(b);
    if span < 4. {
        return None;
    }
    let h = 60.
        * (if high == r {
            (g - b) / span
        } else if high == g {
            2. + (b - r) / span
        } else {
            4. + (r - g) / span
        })
        .rem_euclid(6.);
    [0f32, 30., 60., 120., 180., 240., 275., 315.]
        .iter()
        .enumerate()
        .min_by_key(|(_, v)| {
            let d = (h - **v).abs();
            (d.min(360. - d) * 100.) as u32
        })
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_mac_import_preserves_unselected_preferences_shortcuts_and_pins() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mac.json");
        let mut base = Book::default();
        base.pins.push(Preset {
            id: "preset-1".into(),
            name: "One".into(),
            group: "Testing".into(),
        });
        base.preferences.reverse = true;
        base.shortcuts.insert("G".into(), "viewGrid".into());
        let mut source = Book::default();
        let mut recipe = Recipe::example(1);
        recipe.name = "Custom Burn".into();
        source.recipes.push(recipe);
        let mut exported: serde_json::Value =
            serde_json::from_slice(&source.export("Recipes").unwrap()).unwrap();
        exported["source"] = serde_json::json!("Huefletch Mac Studio");
        fs::write(&path, exported.to_string()).unwrap();
        assert!(base.load_section(&path, "All").is_err());
        assert!(base.load_section(&path, "Pins").is_err());
        let merged = base.load_section(&path, "Recipes").unwrap();
        assert!(merged.preferences.reverse);
        assert_eq!(base.pins, merged.pins);
        assert_eq!(base.shortcuts, merged.shortcuts);
        assert_eq!(merged.recipes[0].values["local_Exposure"], -0.3);
        fs::write(&path, merged.export("All").unwrap()).unwrap();
        assert!(
            source
                .load_section(&path, "All")
                .unwrap()
                .preferences
                .reverse
        );
    }
}
