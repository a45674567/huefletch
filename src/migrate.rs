//! Opt-in read-only import. Only portable Develop controls enter the Rust
//! profile. Legacy macros, app commands and shortcuts cannot execute here.
use crate::controls::{Binding, Profile, bindings, param};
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
    develop: BTreeMap<String, LegacySlot>,
    #[serde(default)]
    input: Preferences,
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
    invert_wheel: Option<bool>,
    swap_normal_and_coarse: Option<bool>,
    trackpad_points_per_step: Option<f32>,
    drag_sensitivity: Option<f64>,
}

fn key_name(format: u32, chord: &Value) -> Option<String> {
    let code = match format {
        3 => {
            if chord["modifiers"].as_u64() != Some(0) {
                return None;
            }
            let k = usize::try_from(chord["keyCode"].as_u64()?).ok()?;
            *b"ASDFHGZXCV BQWERYT123465 97 80]OU[IP LJ K    NM".get(k)?
        }
        1 => {
            if !(chord["modifiers"].is_null()
                || chord["modifiers"].as_array().is_some_and(Vec::is_empty))
            {
                return None;
            }
            let scan = chord["scanCode"].as_str()?;
            let hex = scan
                .strip_prefix("0x")
                .or_else(|| scan.strip_prefix("0X"))?;
            if !(1..=4).contains(&hex.len()) {
                return None;
            }
            let k = usize::from(u16::from_str_radix(hex, 16).ok()?);
            match k {
                2..=11 => b"1234567890"[k - 2],
                16..=27 => b"QWERTYUIOP[]"[k - 16],
                30..=38 => b"ASDFGHJKL"[k - 30],
                44..=50 => b"ZXCVBNM"[k - 44],
                _ => return None,
            }
        }
        _ => return None,
    };
    (code != b' ').then(|| char::from(code).to_string())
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
    let mut p = base.clone();
    p.keys.clear();
    p.increase.clear();
    p.decrease.clear();
    p.steps.clear();
    let mut used = BTreeSet::new();
    let mut skipped = 0;
    let supported = bindings();
    for (id, slot) in legacy.develop {
        for (kind, v) in Binding::ALL
            .into_iter()
            .zip([slot.dial, slot.nudge_down, slot.nudge_up])
        {
            let Some(chord) = v else { continue };
            if !supported.contains(&id)
                || (kind != Binding::Dial && slot.nudge_requires_layer_key == Some(true))
            {
                skipped += 1;
                continue;
            }
            let Some(k) = key_name(legacy.format, &chord) else {
                skipped += 1;
                continue;
            };
            if !used.insert(k.clone()) {
                return Err(invalid("The legacy keymap assigns the same key twice"));
            }
            p.bind(kind, &id, &k);
        }
        if supported.contains(&id)
            && (slot.normal_step.is_some() || slot.coarse_step.is_some())
            && let Some(desc) = param(&id)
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
    let input = legacy.input;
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
    if used.is_empty() {
        return Err(invalid("No compatible Develop bindings found"));
    }
    if !p.valid() {
        return Err(invalid(
            "Invalid slider steps or input settings in the keymap",
        ));
    }
    Ok(Imported {
        profile: p,
        count: used.len(),
        skipped,
    })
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
        assert_eq!((result.count, result.skipped), (2, 1));
        assert_eq!(result.profile.keys["Exposure"], "H");
        assert_eq!(result.profile.increase["Exposure"], "]");
        assert_eq!(result.profile.steps["Exposure"], [0.1, 0.33]);
        assert_eq!(result.profile.drag_points, 11.);
        assert_eq!(result.profile.trackpad_points, 8.);
        assert_eq!(original.keys["Exposure"], "Q");
        let win=br#"{"format":1,"develop":{"Contrast":{"dial":{"scanCode":"0x10"},"nudgeUp":{"scanCode":"0x1B","modifiers":["Combo"]}}}}"#;
        let result = convert(win, &original).unwrap();
        assert_eq!(result.profile.keys["Contrast"], "Q");
        assert_eq!((result.count, result.skipped), (1, 1));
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
