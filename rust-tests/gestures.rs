//! Replay the original cross-platform fixtures against the Rust engine.
use huefletch::gestures::*;
use serde_json::{Value as V, json};
fn opt(v: &V) -> Option<String> {
    v.as_str().map(str::to_owned)
}
fn update(map: &mut Bindings, k: &V) {
    for (id, s) in k["slots"].as_object().into_iter().flatten() {
        let slot = map.slots.entry(id.clone()).or_default();
        if s.get("dial").is_some() {
            slot.dial = opt(&s["dial"])
        }
        slot.down = opt(&s["nudgeDown"]);
        slot.up = opt(&s["nudgeUp"]);
        slot.normal = s["normalStep"].as_f64();
        slot.coarse = s["coarseStep"].as_f64();
    }
    if let Some(commands) = k["commandKeys"].as_array() {
        map.actions.clear();
        for c in commands {
            map.actions.insert(
                (opt(&c["scope"]).unwrap(), opt(&c["chord"]).unwrap()),
                Action::Command(opt(&c["action"]["command"]).unwrap()),
            );
        }
    }
    for (key, value) in k["systemKeys"].as_object().into_iter().flatten() {
        let dst = match key.as_str() {
            "comboKey" => &mut map.combo,
            "paletteKey" => &mut map.palette,
            "pauseToggle" => &mut map.pause,
            "keyReferenceToggle" => &mut map.reference,
            _ => panic!("{key}"),
        };
        *dst = opt(value)
    }
    if let Some(import) = k.get("importKeys") {
        map.import = ["include", "exclude", "toggle"].map(|s| opt(&import[s]));
        map.advance = import["advance"] == true;
    }
    map.pin = k["palette"]["keepVisible"] == true;
    for (key, v) in k["input"].as_object().into_iter().flatten() {
        let yes = v == true;
        match key.as_str() {
            "trackpadPointsPerStep" => map.travel = v.as_f64().unwrap() as f32,
            "requireMouseDown" => map.require_button = yes,
            "invertWheel" => map.inverted = yes,
            "arrowKeysAdjust" => map.arrows = yes,
            "returnCursorAfterRelease" => map.return_pointer = yes,
            "doubleClickReset" => map.double_reset = yes,
            "middleClickReset" => map.middle_reset = yes,
            "mouseBackForward" => map.navigate = yes,
            "revealPanels" => map.reveal = yes,
            "followSelectedMask" => map.follow_mask = yes,
            "swapNormalAndCoarse" => map.coarse = yes,
            _ => panic!("{key}"),
        }
    }
}
fn input(s: &V) -> Input {
    let shift = s["modifiers"]
        .as_array()
        .is_some_and(|a| a.iter().any(|v| v == "Shift"));
    let button = |v: &V| match v.as_str().unwrap() {
        "left" => Button::Left,
        "right" => Button::Right,
        "middle" => Button::Middle,
        "back" => Button::Back,
        "forward" => Button::Forward,
        _ => panic!("{v}"),
    };
    if let Some(k) = opt(&s["down"]) {
        Input::Down(k, s["repeat"] == true)
    } else if let Some(k) = opt(&s["up"]) {
        Input::Up(k)
    } else if let Some(v) = s.get("click") {
        Input::Press(button(v), s["count"].as_u64().unwrap_or(1) as u8)
    } else if let Some(v) = s.get("release") {
        Input::Release(button(v))
    } else if let Some(dx) = s["move"].as_f64() {
        Input::Move { dx, dy: 0., shift }
    } else {
        Input::Wheel {
            amount: s["swipe"].as_f64().or_else(|| s["wheel"].as_f64()).unwrap() as f32,
            continuous: s.get("swipe").is_some(),
            momentum: s["momentum"] == true,
            shift,
        }
    }
}
fn describe(v: &Input) -> String {
    match v {
        Input::Down(k, _) => format!("{k}↓"),
        Input::Up(k) => format!("{k}↑"),
        Input::Press(..) => "click".into(),
        other => panic!("{other:?}"),
    }
}
fn intent(i: &Intent) -> V {
    match i {
        Intent::Begin(id) => json!({"gestureBegan":id}),
        Intent::End(id) => json!({"gestureEnded":id}),
        Intent::Reset(id) => json!({"reset":id}),
        Intent::Reveal(id) => json!({"revealPanel":id}),
        Intent::Unavailable(id) => json!({"unavailableInMask":id}),
        Intent::Adjust(id, d) => {
            json!({"adjust":id,"delta":if d.fract()==0.{json!(*d as i64)}else{json!(d)}})
        }
        Intent::Action(Action::Shortcut(s)) => json!({"action":{"shortcut":s}}),
        Intent::Action(Action::Command(s)) => json!({"action":{"command":s}}),
        Intent::Pause(v) => json!({"togglePause":v}),
        Intent::Reference => json!("toggleKeyReference"),
        Intent::OpenPalette => json!("openPalette"),
        Intent::ClosePalette => json!("closePalette"),
        Intent::RestorePointer => json!("restorePointer"),
    }
}
fn run(raw: &str) {
    let data: V = serde_json::from_str(raw).unwrap();
    let cases = data["cases"].as_array().unwrap();
    let mut count = 0;
    for case in cases {
        let mut map = Bindings::default();
        let mut e = Engine::default();
        update(&mut map, &case["keymap"]);
        if let Some(value) = case["lightroomImportKeys"].get("toggle") {
            map.import_shortcuts[2] = opt(value)
        }
        for (n, s) in case["steps"].as_array().unwrap().iter().enumerate() {
            count += 1;
            let msg = format!("{} step {} {}", case["id"], n + 1, s);
            let mut queries = 0;
            let ctx = match s["in"].as_str().unwrap_or("develop") {
                "develop" => Context::Develop,
                "library" => Context::Library,
                "masking" => Context::Mask,
                "map" => Context::Other,
                "away" => Context::Away,
                "import" => Context::Import,
                _ => panic!("{msg}"),
            };
            let out = if let Some(new) = s.get("setKeymap") {
                update(&mut map, new);
                e.cancel()
            } else if s["paletteDidClose"] == true {
                e.close_palette();
                Outcome::default()
            } else {
                e.handle(&map, ctx, input(s), s["at"].as_f64().unwrap_or(0.), || {
                    queries += 1;
                    s["textFocused"] == true
                })
            };
            let events = out.intents.iter().map(intent).collect::<Vec<_>>();
            let decision = match out.decision {
                Decision::Replay(v) => json!(v.iter().map(describe).collect::<Vec<_>>()),
                Decision::Pass => json!("pass"),
                Decision::Consume => json!("consume"),
            };
            if let Some(expected) = s.get("decision") {
                assert_eq!(&decision, expected, "{msg}")
            }
            if let Some(expected) = s.get("intents") {
                assert_eq!(&json!(events), expected, "{msg}")
            }
            if let Some(expected) = s.get("lastIntent") {
                assert_eq!(events.last(), Some(expected), "{msg}")
            }
            if let Some(expected) = s.get("focusQueries") {
                assert_eq!(&json!(queries), expected, "{msg}")
            }
            let state = json!({"engaged":e.engaged(),"activeParameter":e.active(),"heldEvents":e.held().iter().map(describe).collect::<Vec<_>>(),
                "needsScrollEvents":e.needs_scroll(),"paused":e.paused(),"paletteOpen":e.palette_open()});
            for (k, expected) in s["state"].as_object().into_iter().flatten() {
                assert_eq!(state.get(k), Some(expected), "{msg} {k}")
            }
        }
    }
    println!("{} · {} cases · {count} steps", data["group"], cases.len());
}
macro_rules! fixture {
    ($name:ident,$path:literal) => {
        #[test]
        fn $name() {
            run(include_str!(concat!(
                "../Shared/fixtures/gestures/",
                $path,
                ".json"
            )))
        }
    };
}
fixture!(arrows, "arrows-and-mouse");
fixture!(dial, "dial-keys");
fixture!(import, "import-keys");
fixture!(masks, "masks");
fixture!(commands, "nudge-and-command-keys");
fixture!(system, "system-keys");

fn wheel(amount: f32, shift: bool) -> Input {
    Input::Wheel {
        amount,
        continuous: false,
        momentum: false,
        shift,
    }
}
#[test]
fn acceleration_requires_a_sustained_run() {
    let profile = huefletch::controls::Profile {
        accelerate: true,
        ..Default::default()
    };
    let map = Bindings::editor(&profile, &["Contrast".into()]);
    let mut engine = Engine::default();
    engine.handle(
        &map,
        Context::Develop,
        Input::Down("W".into(), false),
        0.,
        || false,
    );
    let mut adjust = |at: f64, amount: f32, shift: bool| {
        let out = engine.handle(&map, Context::Develop, wheel(amount, shift), at, || false);
        match out.intents.last() {
            Some(Intent::Adjust(_, v)) => *v,
            _ => panic!("{out:?}"),
        }
    };
    for (i, want) in [1., 1., 2., 2., 2., 3.].iter().enumerate() {
        assert_eq!(adjust(i as f64 * 0.04, 1., false), *want)
    }
    assert_eq!(adjust(0.24, -1., false), -1.);
    assert_eq!(adjust(0.27, -1., false), -1.);
    assert_eq!(adjust(0.29, -1., true), -5.);
    assert_eq!(adjust(0.31, -1., false), -1.);
    assert_eq!(adjust(0.34, -1., false), -1.);
    assert_eq!(adjust(0.47, -1., false), -1.);
}
#[test]
fn never_adjust_a_global_parameter_after_entering_a_mask() {
    let mut engine = Engine::default();
    let map = Bindings::default();
    engine.handle(
        &map,
        Context::Develop,
        Input::Down("3".into(), false),
        0.,
        || false,
    );
    engine.handle(&map, Context::Develop, wheel(1., false), 0.1, || false);
    let out = engine.handle(&map, Context::Mask, wheel(1., false), 0.2, || false);
    assert_eq!(
        out.intents,
        vec![
            Intent::End("develop/Vibrance".into()),
            Intent::Unavailable("develop/Vibrance".into())
        ]
    );
    assert!(engine.active().is_none());
}
#[test]
fn editor_only_exposes_displayed_controls_and_inherits_mask_keys() {
    use huefletch::controls::{Binding, Profile};
    let mut p = Profile::default();
    p.bind(Binding::Increase, "Exposure", "]");
    p.steps.insert("local_Exposure".into(), [0.2, 0.4]);
    let map = Bindings::editor(&p, &["local_Exposure".into()]);
    let mut e = Engine::default();
    let mut press = |k: &str| {
        e.handle(
            &map,
            Context::Develop,
            Input::Down(k.into(), false),
            0.,
            || false,
        )
    };
    for key in ["Tab", "W", "LeftOf1", "Control+Esc"] {
        assert_eq!(press(key).decision, Decision::Pass)
    }
    assert_eq!(
        press("]").intents,
        vec![Intent::Adjust("develop/local_Exposure".into(), 0.2)]
    );
    assert_eq!(press("Q").decision, Decision::Consume);
    assert_eq!(e.active(), Some("develop/local_Exposure"));
    assert_eq!(
        e.cancel().decision,
        Decision::Replay(vec![Input::Down("Q".into(), false)])
    );
    assert_eq!(
        e.handle(&map, Context::Develop, wheel(1., false), 1., || false)
            .decision,
        Decision::Pass
    );
}
