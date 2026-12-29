//! Read-only keymap import. Translate whole actions or skip them completely.
use crate::{
    commands::{Command, Step, parameter, scope_of},
    controls::{Binding, Profile},
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read},
    path::Path,
};
fn invalid(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

#[derive(Deserialize)]
struct Legacy {
    format: u32,
    #[serde(default)]
    develop: BTreeMap<String, LegacySlot>,
    #[serde(default)]
    library: BTreeMap<String, LegacySlot>,
    #[serde(default, rename = "commandKeys")]
    commands: Vec<Value>,
    #[serde(default)]
    input: Preferences,
    #[serde(default, rename = "systemKeys")]
    system: Value,
    #[serde(default, rename = "importKeys")]
    import: Value,
    #[serde(default)]
    palette: Value,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacySlot {
    dial: Option<Value>,
    nudge_down: Option<Value>,
    nudge_up: Option<Value>,
    normal_step: Option<f64>,
    coarse_step: Option<f64>,
    nudge_requires_layer_key: Option<bool>,
}
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Preferences {
    require_mouse_down: Option<bool>,
    arrow_keys_adjust: Option<bool>,
    follow_selected_mask: Option<bool>,
    double_click_reset: Option<bool>,
    middle_click_reset: Option<bool>,
    mouse_back_forward: Option<bool>,
    reveal_panels: Option<bool>,
    invert_wheel: Option<bool>,
    swap_normal_and_coarse: Option<bool>,
    trackpad_points_per_step: Option<f32>,
    drag_sensitivity: Option<f64>,
}

fn punctuation(code: u16, mac: bool) -> Option<char> {
    let keys = if mac {
        [27, 24, 41, 39, 43, 47, 44, 42]
    } else {
        [12, 13, 39, 40, 51, 52, 53, 43]
    };
    let i = keys.iter().position(|k| *k == code)?;
    r"-=;',./\".chars().nth(i)
}
/// US ANSI physical positions shared by the importer and native dials.
pub fn mac_position(code: u16) -> Option<char> {
    if let Some(c) = punctuation(code, true) {
        return Some(c);
    }
    let key = *b"ASDFHGZXCV BQWERYT123465 97 80]OU[IP LJ K    NM".get(usize::from(code))?;
    (key != b' ').then_some(char::from(key))
}
pub fn windows_position(scan: u16) -> Option<char> {
    if let Some(c) = punctuation(scan, false) {
        return Some(c);
    }
    let k = usize::from(scan);
    Some(char::from(match k {
        2..=11 => b"1234567890"[k - 2],
        16..=27 => b"QWERTYUIOP[]"[k - 16],
        30..=38 => b"ASDFGHJKL"[k - 30],
        44..=50 => b"ZXCVBNM"[k - 44],
        _ => return None,
    }))
}
fn key_name(format: u32, chord: &Value) -> Option<String> {
    chord_name(format, chord, false)
}
fn chord_name(format: u32, chord: &Value, mut combo: bool) -> Option<String> {
    let mut shift = false;
    let code = match format {
        3 => {
            let bits = chord["modifiers"].as_u64()?;
            if bits & !257 != 0 {
                return None;
            }
            shift = bits & 1 != 0;
            combo |= bits & 256 != 0;
            mac_position(u16::try_from(chord["keyCode"].as_u64()?).ok()?)?
        }
        1 => {
            if let Some(mods) = chord.get("modifiers") {
                for m in mods.as_array()? {
                    match m.as_str()? {
                        "Combo" => combo = true,
                        "Shift" => shift = true,
                        _ => return None,
                    }
                }
            }
            let scan = chord["scanCode"].as_str()?;
            let hex = scan
                .strip_prefix("0x")
                .or_else(|| scan.strip_prefix("0X"))?;
            if !(1..=4).contains(&hex.len()) {
                return None;
            }
            windows_position(u16::from_str_radix(hex, 16).ok()?)?
        }
        _ => return None,
    };
    Some(format!(
        "{}{}{}",
        if shift { "Shift+" } else { "" },
        if combo { "Combo+" } else { "" },
        code
    ))
}
fn single(format: u32, a: &Value) -> Option<Step> {
    let keys = a.as_object()?;
    let s = if let Some(c) = keys.get("command") {
        let source = if format == 3 {
            if keys.len() != 1 {
                return None;
            }
            c
        } else {
            a
        };
        if !source
            .as_object()?
            .keys()
            .all(|k| k == "argument" || k == if format == 3 { "name" } else { "command" })
        {
            return None;
        }
        let name = if format == 3 {
            c["name"].as_str()?
        } else {
            c.as_str()?
        };
        let arg = match source.get("argument") {
            Some(v) if !v.is_null() => Some(v.as_str()?),
            _ => None,
        };
        Step::new(name, arg)
    } else {
        let preset = keys.get("preset")?;
        let id = if format == 3 {
            if keys.len() != 1 {
                return None;
            }
            preset["uuid"].as_str()?
        } else {
            if !keys.keys().all(|k| k == "preset" || k == "name") {
                return None;
            }
            preset.as_str()?
        };
        Step::new("applyPreset", Some(id))
    };
    s.valid().then_some(s)
}
fn command(format: u32, v: &Value) -> Option<Command> {
    let chord = if v
        .get("requiresLayerKey")
        .map(Value::as_bool)
        .unwrap_or(Some(false))?
    {
        chord_name(format, &v["chord"], true)?
    } else {
        key_name(format, &v["chord"])?
    };
    let a = &v["action"];
    let steps = if let Some(m) = a.get("macro") {
        if a.as_object()?.len() != 1 {
            return None;
        }
        let list = if format == 3 { &m["_0"] } else { m }.as_array()?;
        if list.len() > 50 {
            return None;
        }
        list.iter()
            .map(|item| {
                let mut s = single(format, &item["action"])?;
                s.delay = match item.get("delay") {
                    Some(d) => d.as_f64()?,
                    None => 0.,
                };
                Some(s)
            })
            .collect::<Option<Vec<_>>>()?
    } else {
        vec![single(format, a)?]
    };
    let c = Command {
        scope: v["scope"].as_str()?.into(),
        title: v["title"].as_str()?.to_string(),
        chord,
        steps,
    };
    c.valid().then_some(c)
}
pub struct Imported {
    pub profile: Profile,
    pub count: usize,
    pub skipped: usize,
}
pub fn load(path: &Path, base: &Profile) -> io::Result<Imported> {
    const MAX: u64 = 1024 * 1024;
    let f = fs::File::open(path)?;
    let meta = f.metadata()?;
    if !meta.is_file() || meta.len() > MAX {
        return Err(invalid("Choose a keymap JSON file under 1 MiB"));
    }
    let mut bytes = Vec::new();
    f.take(MAX + 1).read_to_end(&mut bytes)?;
    if bytes.len() > MAX as usize {
        return Err(invalid("Keymap too large"));
    }
    convert(&bytes, base)
}
fn convert(bytes: &[u8], base: &Profile) -> io::Result<Imported> {
    let legacy: Legacy =
        serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))?;
    if !matches!(legacy.format, 1 | 3) {
        return Err(invalid("Expected Mac format 3 or Windows format 1"));
    }
    if legacy
        .develop
        .keys()
        .chain(legacy.library.keys())
        .any(|id| id.contains('/'))
    {
        return Err(invalid("Invalid parameter identifier"));
    }
    let mut p = base.clone();
    p.keys.clear();
    p.increase.clear();
    p.decrease.clear();
    p.steps.clear();
    let mut used = BTreeSet::new();
    let mut skipped = 0;
    p.commands.clear();
    for (id, slot) in legacy.develop.into_iter().chain(
        legacy
            .library
            .into_iter()
            .map(|(id, s)| (format!("library/{id}"), s)),
    ) {
        for (kind, v) in Binding::ALL
            .into_iter()
            .zip([slot.dial, slot.nudge_down, slot.nudge_up])
        {
            let Some(chord) = v else { continue };
            let layer = kind != Binding::Dial && slot.nudge_requires_layer_key == Some(true);
            if parameter(&id).is_none() {
                skipped += 1;
                continue;
            }
            let Some(k) = chord_name(legacy.format, &chord, layer)
                .filter(|k| kind != Binding::Dial || !k.contains("Combo+"))
            else {
                skipped += 1;
                continue;
            };
            if !used.insert((scope_of(&id), k.clone())) {
                return Err(invalid("The legacy keymap assigns the same key twice"));
            }
            p.bind(kind, &id, &k);
        }
        if (slot.normal_step.is_some() || slot.coarse_step.is_some())
            && let Some(desc) = parameter(&id)
        {
            p.steps.insert(
                id,
                [
                    slot.normal_step.unwrap_or(desc.normal),
                    slot.coarse_step.unwrap_or(desc.coarse),
                ],
            );
        }
    }
    for item in legacy.commands {
        if let Some(c) = command(legacy.format, &item) {
            p.commands.push(c)
        } else {
            skipped += 1
        }
    }
    if !p.commands_valid() {
        return Err(invalid(
            "Overlapping command or step keys, or more than 200 command steps",
        ));
    }
    let input = legacy.input;
    let s = &mut p.shortcuts;
    for (flag, v) in [
        (&mut s.arrows, input.arrow_keys_adjust),
        (&mut s.follow_mask, input.follow_selected_mask),
        (&mut s.double_reset, input.double_click_reset),
        (&mut s.middle_reset, input.middle_click_reset),
        (&mut s.require_button, input.require_mouse_down),
        (&mut s.navigate, input.mouse_back_forward),
        (&mut s.reveal, input.reveal_panels),
    ] {
        if let Some(v) = v {
            *flag = v
        }
    }
    let sys = &legacy.system;
    let old = &legacy.import;
    let [include, exclude, toggle] = &mut s.import;
    let mut extra = 0;
    for (dest, src) in [
        (
            &mut s.combo,
            sys.get("comboKey").or_else(|| sys.get("layerKey")),
        ),
        (&mut s.palette, sys.get("paletteKey")),
        (&mut s.reference, sys.get("keyReferenceToggle")),
        (&mut s.pause, sys.get("pauseToggle")),
        (include, old.get("include")),
        (exclude, old.get("exclude")),
        (toggle, old.get("toggle")),
    ] {
        if let Some(c) = src {
            if c.is_null() {
                dest.clear()
            } else if let Some(key) = system_name(legacy.format, c) {
                *dest = key;
                extra += 1
            } else {
                dest.clear();
                skipped += 1
            }
        }
    }
    if let Some(advance) = old["advance"].as_bool() {
        s.advance = advance
    }
    if let Some(pin) = legacy.palette["keepVisible"].as_bool() {
        s.pin = pin
    }
    if let Some(items) = legacy.palette["favourites"].as_array() {
        s.favorites.clear();
        for entry in items {
            if let Some(f) = favorite(entry) {
                s.favorites.push(f);
                extra += 1
            } else {
                skipped += 1
            }
        }
    }
    if legacy.system.is_object() && p.shortcuts.conflict(&p) {
        return Err(invalid("A system key overlaps an assignment"));
    }

    if let Some(v) = input.invert_wheel {
        p.inverted = v
    }
    if let Some(v) = input.swap_normal_and_coarse {
        p.coarse = v
    }
    if let Some(v) = input.trackpad_points_per_step {
        p.trackpad_points = v
    }
    if let Some(v) = input.drag_sensitivity {
        p.drag_points = 31. - v
    }
    if used.is_empty() && p.commands.is_empty() && extra == 0 {
        return Err(invalid("No compatible bindings found"));
    }
    if !p.valid() {
        return Err(invalid(
            "Invalid slider steps or input settings in the keymap",
        ));
    }
    Ok(Imported {
        count: used.len() + p.commands.len() + extra,
        profile: p,
        skipped,
    })
}

fn system_name(format: u32, c: &Value) -> Option<String> {
    if let Some(v) = key_name(format, c) {
        return Some(v);
    }
    let (code, shift, ctrl, functions) = if format == 3 {
        let mods = c["modifiers"].as_u64()?;
        if !matches!(mods, 0..=2) {
            return None;
        }
        (
            c["keyCode"].as_u64()?,
            mods == 1,
            mods == 2,
            [122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111],
        )
    } else {
        let code = u64::from_str_radix(c["scanCode"].as_str()?.strip_prefix("0x")?, 16).ok()?;
        let mods = c.get("modifiers").map(|v| v.as_array()).unwrap_or(None);
        let m = match mods.map(Vec::as_slice) {
            None if c.get("modifiers").is_none() => "",
            Some([]) => "",
            Some([v]) => v.as_str()?,
            _ => return None,
        };
        if !matches!(m, "" | "Control" | "Shift") {
            return None;
        }
        (
            code,
            m == "Shift",
            m == "Control",
            [59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 87, 88],
        )
    };
    if ctrl {
        return ((format == 3 && code == 53) || (format == 1 && code == 1))
            .then(|| "Ctrl+Escape".into());
    }
    let name = match (format, code) {
        (3, 48) | (1, 15) => "Tab".into(),
        (3, 50) | (1, 41) => "Grave".into(),
        _ => format!("F{}", 1 + functions.iter().position(|k| *k == code)?),
    };
    Some(if shift { format!("Shift+{name}") } else { name })
}
fn favorite(entry: &Value) -> Option<crate::shortcuts::Favorite> {
    let id = entry["id"].as_str()?;
    let action = match entry["kind"].as_str()?.to_ascii_lowercase().as_str() {
        "preset" if entry["argument"].is_null() => Step::new("applyPreset", Some(id)),
        "tool" if entry["argument"].is_null() || entry["argument"].is_string() => {
            Step::new(id, entry["argument"].as_str())
        }
        _ => return None,
    };
    let f = crate::shortcuts::Favorite {
        title: entry["title"].as_str()?.into(),
        action,
    };
    f.valid().then_some(f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn mac_and_windows_physical_positions() {
        let mut n = 0;
        for (label, mac, win) in [
            (
                "1234567890",
                &[18, 19, 20, 21, 23, 22, 26, 28, 25, 29][..],
                2,
            ),
            (
                "QWERTYUIOP[]",
                &[12, 13, 14, 15, 17, 16, 32, 34, 31, 35, 33, 30][..],
                16,
            ),
            ("ASDFGHJKL", &[0, 1, 2, 3, 5, 4, 38, 40, 37][..], 30),
            ("ZXCVBNM", &[6, 7, 8, 9, 11, 45, 46][..], 44),
        ] {
            for (i, ch) in label.chars().enumerate() {
                assert_eq!(
                    key_name(3, &json!({"keyCode":mac[i],"modifiers":0})),
                    Some(ch.to_string())
                );
                assert_eq!(
                    key_name(1, &json!({"scanCode":format!("0x{:02X}",win+i)})),
                    Some(ch.to_string())
                );
                n += 1;
            }
        }
        assert_eq!(n, 38);
    }
    #[test]
    fn translate_without_executing_legacy_actions() {
        let original = Profile::default();
        let mac=br#"{"format":3,"develop":{"Exposure":{"dial":{"keyCode":4,"modifiers":0},"normalStep":0.1,"nudgeUp":{"keyCode":30,"modifiers":0}},"Contrast":{"dial":{"keyCode":13,"modifiers":256}}},"input":{"trackpadPointsPerStep":8,"dragSensitivity":20},"commandKeys":[{"action":{"command":"resetAll"}}]}"#;
        let result = convert(mac, &original).unwrap();
        assert_eq!((result.count, result.skipped), (2, 2));
        assert_eq!(result.profile.keys["Exposure"], "H");
        assert_eq!(result.profile.increase["Exposure"], "]");
        assert_eq!(result.profile.steps["Exposure"], [0.1, 0.33]);
        assert_eq!(result.profile.drag_points, 11.);
        assert_eq!(result.profile.trackpad_points, 8.);
        assert_eq!(original.keys["Exposure"], "Q");
        let win=br#"{"format":1,"develop":{"Contrast":{"dial":{"scanCode":"0x10"},"nudgeUp":{"scanCode":"0x1B","modifiers":["Combo"]}}}}"#;
        let result = convert(win, &original).unwrap();
        assert_eq!(result.profile.keys["Contrast"], "Q");
        assert_eq!((result.count, result.skipped), (2, 0));
    }
    #[test]
    fn mac_combo_macro_and_library_share_physical_keys() {
        let raw = json!({"format":3,"develop":{"Exposure":{"dial":{"keyCode":12,"modifiers":0}}},
          "library":{"Contrast":{"dial":{"keyCode":12,"modifiers":0},"nudgeDown":{"keyCode":33,"modifiers":1},"nudgeRequiresLayerKey":true}},
          "commandKeys":[
          {"scope":"develop","title":"Apply","chord":{"keyCode":12,"modifiers":0},
           "action":{"macro":{"_0":[{"action":{"command":{"name":"autoTone"}},"delay":0.2},{"action":{"preset":{"uuid":"warm-2","name":"Warm"}},"delay":0}]}}},
          {"scope":"any","title":"Pick","chord":{"keyCode":0,"modifiers":0},"requiresLayerKey":true,
           "action":{"command":{"name":"rating","argument":"3"}}}
        ]});
        let result = convert(raw.to_string().as_bytes(), &Profile::default()).unwrap();
        assert_eq!((result.count, result.skipped), (5, 0));
        let p = result.profile;
        assert_eq!(p.keys["library/Contrast"], "Q");
        assert_eq!(p.decrease["library/Contrast"], "Shift+Combo+[");
        assert_eq!(p.commands[0].steps[0].delay, 0.2);
        assert_eq!(
            p.commands[0].steps[1],
            Step::new("applyPreset", Some("warm-2"))
        );
        assert_eq!(p.commands[1].chord, "Combo+A");
        assert_eq!(p.performance("library").actions.len(), 1);
        assert_eq!(p.performance("develop").actions.len(), 2);
        let saved: Profile = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert!(saved.valid());
    }
    #[test]
    fn never_import_half_a_macro_or_a_reserved_chord() {
        let mut raw = json!({"format":1,"library":{"Exposure":{"dial":{"scanCode":"0x10"}}},"commandKeys":[
          {"scope":"any","chord":{"scanCode":"0x10"},"title":"Test","action":{"macro":[{"action":{"command":"autoTone"}},{"action":null}]}}
        ]});
        for bad in [
            json!({"shortcut":{"scanCode":"0x10"}}),
            json!({"command":"studio","argument":"{}"}),
            json!({"command":"resetAll","argument":"x"}),
            json!({"command":"rating","argument":"6"}),
            json!({"preset":"../"}),
            json!({"macro":[]}),
            json!({"command":"autoTone","shortcut":{}}),
        ] {
            raw["commandKeys"][0]["action"]["macro"][1]["action"] = bad;
            let r = convert(raw.to_string().as_bytes(), &Profile::default()).unwrap();
            assert_eq!((r.count, r.skipped), (1, 1));
            assert!(r.profile.commands.is_empty());
        }
        raw["commandKeys"][0]["action"] = json!({"command":"autoTone"});
        raw["commandKeys"][0]["chord"]["modifiers"] = json!(["AltGr"]);
        assert!(
            convert(raw.to_string().as_bytes(), &Profile::default())
                .unwrap()
                .profile
                .commands
                .is_empty()
        );
        raw["commandKeys"][0]["chord"] = json!({"scanCode":"0x11"});
        raw["library"]["Exposure"]["nudgeUp"] = json!({"scanCode":"0x11"});
        assert!(convert(raw.to_string().as_bytes(), &Profile::default()).is_err());
    }
    #[test]
    fn reject_unusable_migrations() {
        for raw in [
            r#"{"format":9,"develop":{}}"#,
            r#"{"format":1,"develop":{"Contrast":{"dial":{"scanCode":"0x10"}},"Exposure":{"nudgeUp":{"scanCode":"0x10"}}}}"#,
            r#"{"format":3,"develop":{"Contrast":{"dial":{"keyCode":12,"modifiers":0},"normalStep":900}}}"#,
            r#"{"format":1,"develop":{"Exposure":{"dial":{"scanCode":"0xE04D"}}}}"#,
        ] {
            assert!(convert(raw.as_bytes(), &Profile::default()).is_err())
        }
    }
}
