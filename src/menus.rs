//! Menu profiles contain whitelisted command identifiers, never arbitrary requests.
use crate::{controls::Profile, panel::Space};
use std::collections::BTreeSet;

pub type Item = (&'static str, &'static str);
pub const SPACES: [Space; 5] = [
    Space::Develop,
    Space::Masking,
    Space::Crop,
    Space::Remove,
    Space::Library,
];

pub fn defaults(space: Space) -> [Item; 8] {
    match space {
        Space::Library => [
            ("Pick", "flagPick"),
            ("Unflag", "flagRemove"),
            ("Next", "nextPhoto"),
            ("Loupe", "viewLoupe"),
            ("Reject", "flagReject"),
            ("Grid", "viewGrid"),
            ("Previous", "previousPhoto"),
            ("Compare", "viewCompare"),
        ],
        Space::Crop => [
            ("Original", "Original"),
            ("1:1", "1:1"),
            ("4:5", "4:5"),
            ("4:3", "4:3"),
            ("Center", "Center"),
            ("5:7", "5:7"),
            ("2:3", "2:3"),
            ("16:9", "16:9"),
        ],
        Space::Remove => [
            ("Heal", "removeModeHeal"),
            ("Clone", "removeModeClone"),
            ("Remove", "removeModeRemove"),
            ("Objects", "removeModeObjects"),
            ("Generative", "removeModeGenerative"),
            ("Zoom in", "viewZoomIn"),
            ("1:1", "viewZoomToOneToOne"),
            ("Zoom out", "viewZoomOut"),
        ],
        Space::Masking => [
            ("Overlay", "toggleMaskOverlay"),
            ("Detail", "@9"),
            ("Increase", "+"),
            ("Next", "next"),
            ("Step", "step"),
            ("Previous", "prev"),
            ("Decrease", "-"),
            ("Mask", "@8"),
        ],
        _ => [
            ("Light", "@0"),
            ("Presence", "@1"),
            ("Increase", "+"),
            ("Next", "next"),
            ("Step", "step"),
            ("Previous", "prev"),
            ("Decrease", "-"),
            ("Mixer", "@5"),
        ],
    }
}
pub fn choices(space: Space) -> Vec<Item> {
    let mut v = defaults(space).to_vec();
    let more: &[Item] = match space {
        Space::Develop => &[
            ("Portrait", "@2"),
            ("Landscape", "@3"),
            ("Curve", "@4"),
            ("Grading", "@6"),
            ("Presets", "@7"),
            ("Layout 1", "#0"),
            ("Layout 2", "#1"),
            ("Layout 3", "#2"),
            ("Layout 4", "#3"),
            ("Layout 5", "#4"),
            ("Layout 6", "#5"),
            ("Before", "viewDevelopBefore"),
            ("After", "viewDevelopLoupe"),
            ("Side by side", "viewDevelopBeforeAfterHoriz"),
            ("Stacked", "viewDevelopBeforeAfterVert"),
        ],
        Space::Library => &[
            ("Unrated", "rating/0"),
            ("1 star", "rating/1"),
            ("2 stars", "rating/2"),
            ("3 stars", "rating/3"),
            ("4 stars", "rating/4"),
            ("5 stars", "rating/5"),
            ("Red", "colorLabel/red"),
            ("Yellow", "colorLabel/yellow"),
            ("Green", "colorLabel/green"),
            ("Blue", "colorLabel/blue"),
            ("Purple", "colorLabel/purple"),
            ("No label", "colorLabel/none"),
        ],
        Space::Crop => &[("Reset", "Reset")],
        _ => &[],
    };
    v.extend_from_slice(more);
    if matches!(space, Space::Masking | Space::Develop) {
        v.extend([
            ("Zoom in", "viewZoomIn"),
            ("Zoom out", "viewZoomOut"),
            ("1:1", "viewZoomToOneToOne"),
        ]);
    }
    v
}
pub fn function_keys() -> impl Iterator<Item = String> {
    ["", "Shift+"]
        .into_iter()
        .flat_map(|prefix| (1..=12).map(move |n| format!("{prefix}F{n}")))
}
pub fn workspace_actions(space: Space) -> Vec<Item> {
    let mut items = vec![("Quick menu", "menu")];
    if matches!(space, Space::Develop | Space::Masking | Space::Crop) {
        items.push(("Link or unlink", "link"));
        items.push(("Reset selected slider", "resetSlider"));
        if space == Space::Crop {
            items.extend([("Decrease", "-"), ("Increase", "+"), ("Step", "step")]);
        }
    }
    if matches!(space, Space::Develop | Space::Masking) {
        items.extend([
            ("Next layout", "nextLayout"),
            ("Previous layout", "prevLayout"),
        ]);
    }
    items.extend(choices(space));
    items
}
pub fn default_ids(space: Space) -> [String; 8] {
    defaults(space).map(|(_, s)| s.to_owned())
}
pub fn assign(menu: &mut [String; 8], i: usize, command: &str) {
    if let Some(old) = menu.iter().position(|s| s == command) {
        menu.swap(i, old)
    } else {
        menu[i] = command.to_owned()
    }
}
impl Profile {
    pub fn menus_valid(&self) -> bool {
        self.workspace_keys.iter().all(|(workspace, keys)| {
            let Some(&space) = SPACES.iter().find(|area| area.name() == workspace) else {
                return false;
            };
            let items = workspace_actions(space);
            let mut used = BTreeSet::new();
            keys.iter().all(|(cmd, key)| {
                items.iter().any(|item| item.1 == cmd)
                    && used.insert(key)
                    && function_keys().any(|s| s == *key)
            })
        }) && self.menus.iter().all(|(workspace, ids)| {
            let Some(&area) = SPACES.iter().find(|area| area.name() == workspace) else {
                return false;
            };
            let items = choices(area);
            ids.iter().collect::<BTreeSet<_>>().len() == 8
                && ids.iter().all(|id| items.iter().any(|(_, cmd)| cmd == id))
        })
    }
    pub fn quick_menu(&self, space: Space) -> [Item; 8] {
        let mut output = defaults(space);
        if let Some(ids) = self.menus.get(space.name()) {
            let items = choices(space);
            for (slot, id) in output.iter_mut().zip(ids) {
                if let Some(item) = items.iter().find(|(_, cmd)| cmd == id) {
                    *slot = *item
                }
            }
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn menu_scope_and_order() {
        let mut p = Profile::default();
        for area in SPACES {
            let mut slots = default_ids(area);
            let first = slots[0].clone();
            assign(&mut slots, 3, &first);
            p.menus.insert(area.name().into(), slots);
            assert!(p.valid());
            assert_eq!(p.quick_menu(area)[3].1, first);
        }
        for bad in ["flagPick", "@999", "rating/7", "resetAll", "@0"] {
            p.menus.get_mut("Develop").unwrap()[0] = bad.into();
            assert!(!p.valid(), "{bad}");
        }
    }
}
