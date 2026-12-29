use huefletch::{
    commands::*,
    controls::{CATALOG, Profile},
    gestures::{Context, Engine, Input, Intent},
    migrate,
};
use serde_json::json;
#[test]
fn import_all_scoped_dials_and_validate_command_choices() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("one.json");
    let base = Profile::default();
    for p in CATALOG.iter() {
        for format in [1, 3] {
            let chord = if format == 1 {
                json!({"scanCode":"0x10"})
            } else {
                json!({"keyCode":12,"modifiers":0})
            };
            let mut v = json!({"format":format});
            v[&p.scope][&p.id] = json!({"dial":chord,"normalStep":p.normal,"coarseStep":p.coarse});
            let f = path.as_path();
            std::fs::write(f, v.to_string()).unwrap();
            let r = migrate::load(f, &base).unwrap_or_else(|e| panic!("{} {} {e}", p.scope, p.id));
            assert_eq!(r.count, 1);
            assert_eq!(r.skipped, 0);
            let m = r.profile.performance(&p.scope);
            let mut eng = Engine::default();
            let scope = if p.scope == "library" {
                Context::Library
            } else {
                Context::Develop
            };
            eng.handle(&m, scope, Input::Down("Q".into(), false), 0., || false);
            let o = eng.handle(
                &m,
                scope,
                Input::Down("ArrowRight".into(), false),
                0.1,
                || false,
            );
            assert!(
                o.intents
                    .contains(&Intent::Adjust(format!("{}/{}", p.scope, p.id), p.normal)),
                "{} {} {:?}",
                p.scope,
                p.id,
                o.intents
            );
        }
    }
    let all = choices();
    assert!(all.iter().all(Step::valid));
    assert_eq!(CATALOG.len(), 148);
    assert_eq!(all.len(), 148);
}

#[test]
fn system_roles_palette_and_pointer_options_import_from_both_platforms() {
    use huefletch::gestures::Action;
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("keys.json");
    for format in [1, 3] {
        let key = |mac: u32, win: &str| {
            if format == 1 {
                json!({"scanCode":win})
            } else {
                json!({"keyCode":mac,"modifiers":0})
            }
        };
        let raw = json!({"format":format,
            "systemKeys":{"comboKey":key(120,"0x3c"),"paletteKey":key(50,"0x29"),"pauseToggle":key(96,"0x3f")},
            "importKeys":{"include":key(6,"0x2c"),"advance":true},
            "palette":{"keepVisible":true,"favourites":[
                {"kind":"tool","title":"Frame","id":"selectTool","argument":"crop"},
                {"kind":"Preset","title":"Warm","id":"preset-1"},
                {"kind":"preset","title":"Invalid","id":"../other"}
            ]},
            "input":{"followSelectedMask":false,"middleClickReset":false,"requireMouseDown":false,"revealPanels":true},
            "develop":{"Exposure":{"dial":key(12,"0x10")}}
        });
        std::fs::write(&path, raw.to_string()).unwrap();
        let r = migrate::load(&path, &Profile::default()).unwrap();
        assert_eq!(r.skipped, 1);
        let profile = r.profile;
        assert!(profile.valid());
        assert_eq!(profile.shortcuts.favorites.len(), 2);
        assert_eq!(profile.dial_key("local_Exposure"), None);
        let map = profile.performance("develop");
        assert!(map.pin && !map.middle_reset && !map.require_button && map.reveal);
        let mut eng = Engine::default();
        let mut down = |scope, k: &str| {
            eng.handle(&map, scope, Input::Down(k.into(), false), 0., || false)
                .intents
        };
        assert!(down(Context::Develop, "F2").is_empty());
        assert_eq!(down(Context::Develop, "H"), vec![Intent::Reference]);
        assert_eq!(
            down(Context::Import, "Z"),
            vec![
                Intent::Action(Action::Shortcut("P".into())),
                Intent::Action(Action::Shortcut("ArrowRight".into()))
            ]
        );
        assert!(down(Context::Develop, "F5").contains(&Intent::Pause(true)));
        assert!(down(Context::Develop, "Q").is_empty());
        assert!(down(Context::Develop, "F5").contains(&Intent::Pause(false)));
        assert_eq!(down(Context::Develop, "Grave"), vec![Intent::OpenPalette]);
    }
}

#[test]
fn earlier_profiles_default_to_an_empty_workspace_and_reject_overlaps() {
    let mut json = serde_json::to_value(Profile::default()).unwrap();
    json.as_object_mut().unwrap().remove("shortcuts");
    json.as_object_mut().unwrap().remove("workspace_keys");
    let mut p: Profile = serde_json::from_value(json).unwrap();
    assert!(p.valid() && p.workspace_keys.is_empty());
    p.workspace_keys.insert(
        "Develop".into(),
        [("nextLayout".into(), "F3".into())].into(),
    );
    assert!(p.valid());
    p.workspace_keys
        .get_mut("Develop")
        .unwrap()
        .insert("prevLayout".into(), "F3".into());
    assert!(!p.valid());
    p.workspace_keys.clear();
    p.shortcuts.import = ["W".into(), "W".into(), String::new()];
    assert!(!p.valid());
    p.shortcuts.import = Default::default();
    p.shortcuts.hud_scale = f32::NAN;
    assert!(!p.valid());
}
#[test]
fn sampled_colors_map_to_the_eight_bands_and_ignore_neutrals() {
    use huefletch::studio::nearest_channel;
    for (i, color) in [
        [255, 0, 8],
        [255, 128, 0],
        [255, 255, 0],
        [0, 255, 0],
        [0, 255, 255],
        [0, 0, 255],
        [148, 0, 255],
        [255, 0, 190],
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(nearest_channel(color), Some(i));
    }
    assert_eq!(nearest_channel([128, 128, 128]), None)
}

#[test]
fn ansi_physical_positions_agree_for_every_portable_binding() {
    use huefletch::controls::{PHYSICAL_KEYS, valid_key};
    use std::collections::BTreeSet;
    let expected = PHYSICAL_KEYS.chars().collect::<BTreeSet<_>>();
    assert_eq!(expected.len(), 46);
    for position in [migrate::mac_position, migrate::windows_position] {
        let actual: Vec<char> = (0..=127).filter_map(position).collect();
        assert_eq!(actual.len(), 46);
        assert_eq!(actual.into_iter().collect::<BTreeSet<_>>(), expected);
    }
    for key in expected {
        assert!(valid_key(&format!("Shift+Combo+{key}")));
    }
}
