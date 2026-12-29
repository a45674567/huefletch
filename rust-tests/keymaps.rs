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
