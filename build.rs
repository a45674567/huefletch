use std::{env, fs, path::PathBuf};
fn main() {
    let plugin = PathBuf::from("Lightroom/Huefletch.lrplugin");
    println!("cargo:rerun-if-changed={}", plugin.display());
    let mut names: Vec<_> = fs::read_dir(&plugin)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|s| s.ends_with(".lua"))
        .collect();
    names.sort();
    let mut code = String::from("pub static PLUGIN: &[(&str,&[u8])] = &[\n");
    for name in names {
        assert!(
            name.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        );
        // The RC1 launcher points at the Swift/.NET companions. This edition
        // connects explicitly, so Classic must not start a competing client.
        let mut body = fs::read_to_string(plugin.join(&name)).unwrap();
        if name == "Init.lua" {
            let launch = r#"require("OpenApp").launchWithLightroom()"#;
            assert!(body.contains(launch));
            body = body.replace(launch, "-- The Rust client connects manually.");
        } else if name == "Info.lua" {
            body.truncate(body.find("    LrExportMenuItems = {").unwrap());
            body.push_str("}\n");
        }
        fs::write(
            PathBuf::from(env::var("OUT_DIR").unwrap()).join(&name),
            body,
        )
        .unwrap();
        code.push_str(&format!(
            "(\"{name}\", include_bytes!(concat!(env!(\"OUT_DIR\"),\"/{name}\"))),\n"
        ));
    }
    code.push_str("];");
    fs::write(
        PathBuf::from(env::var("OUT_DIR").unwrap()).join("plugin.rs"),
        code,
    )
    .unwrap();
}
