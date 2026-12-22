//! A layout owns the detached row positions. The Lightroom ticket always
//! covers the original ordered controls, irrespective of window placement.
use crate::controls::{COLORS, GRADES, LAYOUTS, Profile, layout};
use crate::storage::{atomic, home};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io, path::Path};

const CUSTOM: usize = 100;
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub index: usize,
    pub custom: bool,
    pub slot: usize,
    pub color: usize,
    pub grade: usize,
    detached: BTreeMap<usize, u8>,
}
impl View {
    pub fn key(&self) -> usize {
        if self.custom {
            CUSTOM + self.slot
        } else {
            self.index
        }
    }
    pub fn detached(&self, row: usize) -> bool {
        row < 6
            && self
                .detached
                .get(&self.key())
                .is_some_and(|bits| bits & (1 << row) != 0)
    }
    pub fn toggle(&mut self, row: usize) {
        if row >= 6 {
            return;
        }
        let key = self.key();
        let bits = self.detached.entry(key).or_default();
        *bits ^= 1 << row;
        if *bits == 0 {
            self.detached.remove(&key);
        }
    }
    pub fn dock_all(&mut self) {
        self.detached.remove(&self.key());
    }
    pub fn count(&self) -> u32 {
        self.detached.values().map(|v| v.count_ones()).sum()
    }
    pub(crate) fn reorder(&mut self, slot: usize, old: Vec<String>, new: &[String]) {
        let key = CUSTOM + slot;
        if let Some(bits) = self.detached.remove(&key) {
            for (i, id) in new.iter().take(6).enumerate() {
                if old
                    .iter()
                    .take(6)
                    .position(|p| p == id)
                    .is_some_and(|j| bits & (1 << j) != 0)
                {
                    *self.detached.entry(key).or_default() |= 1 << i;
                }
            }
        }
    }
    pub(crate) fn valid(&self, p: &Profile) -> bool {
        self.index < LAYOUTS.len()
            && (!self.custom || self.index == 0)
            && self.slot < p.titles.len()
            && self.color < COLORS.len()
            && self.grade < GRADES.len()
            && self.detached.iter().all(|(&key, &bits)| {
                let n = if key < LAYOUTS.len() {
                    layout(key, 0, 0).1.len()
                } else if (CUSTOM..CUSTOM + p.titles.len()).contains(&key) {
                    p.slot(key - CUSTOM).len()
                } else {
                    return false;
                };
                bits > 0 && n <= 6 && (bits >> n) == 0
            })
    }
    pub fn title<'a>(&self, p: &'a Profile) -> &'a str {
        if self.custom {
            &p.titles[self.slot]
        } else {
            LAYOUTS[self.index]
        }
    }
}

fn invalid(s: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}
pub const LIMIT: usize = 12;
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setups {
    named: BTreeMap<String, Profile>,
}
impl Setups {
    fn read(path: &Path) -> io::Result<Self> {
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        if fs::metadata(path)?.len() > 1024 * 1024 {
            return Err(invalid("Setup collection is too large"));
        }
        let data: Self = serde_json::from_slice(&fs::read(path)?)?;
        let mut validated = Self::default();
        for (name, p) in data.named {
            validated.insert(&name, p)?;
        }
        Ok(validated)
    }
    pub fn load() -> io::Result<Self> {
        Self::read(&home()?.join("rust-setups.json"))
    }
    pub fn entries(&self) -> impl Iterator<Item = (&String, &Profile)> {
        self.named.iter()
    }
    fn insert(&mut self, name: &str, p: Profile) -> io::Result<()> {
        let name = name.trim();
        if name.is_empty() || name.chars().any(char::is_control) || name.chars().count() > 32 {
            return Err(invalid("Use a name with 1 to 32 characters"));
        }
        if self.named.len() >= LIMIT {
            return Err(invalid("Delete a saved setup before adding another"));
        }
        if self
            .named
            .keys()
            .any(|s| s.to_lowercase() == name.to_lowercase())
        {
            return Err(invalid("Choose a different setup name"));
        }
        if !p.valid() {
            return Err(invalid("Invalid setup"));
        }
        self.named.insert(name.to_owned(), p);
        Ok(())
    }
    fn update(&mut self, path: &Path, name: &str, p: Option<&Profile>) -> io::Result<()> {
        let mut next = Self::read(path)?;
        if let Some(p) = p {
            next.insert(name, p.clone())?
        } else {
            // A stale deletion confirmation must never delete a replacement.
            if !self.named.contains_key(name)
                || serde_json::to_vec(&self.named.get(name))?
                    != serde_json::to_vec(&next.named.get(name))?
            {
                return Err(invalid("Setups changed. Open the collection again."));
            }
            next.named.remove(name);
        }
        let bytes = serde_json::to_vec_pretty(&next)?;
        if bytes.len() > 1024 * 1024 {
            return Err(invalid("Setup collection is too large"));
        }
        atomic(path, &bytes, true)?;
        *self = next;
        Ok(())
    }
    pub fn save_as(&mut self, name: &str, p: &Profile) -> io::Result<()> {
        self.update(&home()?.join("rust-setups.json"), name, Some(p))
    }
    pub fn delete(&mut self, name: &str) -> io::Result<()> {
        self.update(&home()?.join("rust-setups.json"), name, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_profiles_open_docked_and_positions_are_layout_scoped() {
        let mut old = serde_json::to_value(Profile::default()).unwrap();
        old.as_object_mut().unwrap().remove("view");
        let mut p: Profile = serde_json::from_value(old).unwrap();
        assert_eq!(p.view.count(), 0);
        p.view.toggle(0);
        p.view.toggle(5);
        p.view.custom = true;
        assert!(!p.view.detached(0));
        p.view.toggle(1);
        p.replace_slot(0, "Reordered", vec!["Contrast".into(), "Exposure".into()]);
        assert!(p.view.detached(0) && !p.view.detached(1));
        p.replace_slot(0, "Shorter", vec!["Exposure".into()]);
        assert!(!p.view.detached(0));
        p.view.custom = false;
        let mut p: Profile = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert!(p.valid() && p.view.detached(5) && p.view.detached(0));
        p.view.dock_all();
        assert_eq!(p.view.count(), 0);
    }
    #[test]
    fn malformed_view_never_reaches_slider_or_channel_indexing() {
        let mut p = Profile::default();
        p.view.index = LAYOUTS.len();
        assert!(!p.valid());
        p.view.index = 10;
        p.view.toggle(1);
        assert!(!p.valid());
        p.view.dock_all();
        p.view.color = COLORS.len();
        assert!(!p.valid());
        p.view.color = 0;
        p.view.slot = 6;
        assert!(!p.valid());
        p.view.slot = 0;
        p.view.detached.insert(999, 1);
        assert!(!p.valid());
    }
    #[test]
    fn snapshots_are_independent_bounded_and_case_insensitive() {
        let mut bank = Setups::default();
        let mut p = Profile::default();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("setups.json");
        bank.update(&path, " Basic ", Some(&p)).unwrap();
        p.view.toggle(0);
        assert!(bank.update(&path, "basic", Some(&p)).is_err());
        assert!(bank.update(&path, "   ", Some(&p)).is_err());
        bank.update(&path, "Retouch", Some(&p)).unwrap();
        let mut stale = bank.clone();
        bank.update(&path, "Retouch", None).unwrap();
        bank.update(&path, "Retouch", Some(&Profile::default()))
            .unwrap();
        assert!(stale.update(&path, "Retouch", None).is_err());
        let mut loaded = Setups::read(&path).unwrap();
        assert_eq!(loaded.named["Basic"].view.count(), 0);
        for i in 2..LIMIT {
            loaded.insert(&i.to_string(), p.clone()).unwrap()
        }
        assert!(loaded.insert("Overflow", p).is_err());
        fs::write(&path, b"{").unwrap();
        assert!(loaded.update(&path, "Basic", None).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"{");
    }
}
