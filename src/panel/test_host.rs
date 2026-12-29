//! Deterministic protocol-5 test peer, including ticket and sequence checks.
//! The same tests can optionally exercise an external SDK fixture instead.
use super::*;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdout, Command, Stdio},
};

struct External {
    child: Child,
    reader: BufReader<ChildStdout>,
}
#[derive(Default)]
pub(super) struct Host {
    external: Option<External>,
    ticket: u64,
    seq: u64,
    group: String,
    values: Values,
    controls: Vec<String>,
    changed: bool,
    filter: String,
    quick: f64,
    zoom: f64,
}
impl Host {
    pub(super) fn new() -> Self {
        let external = std::env::var_os("HUEFLETCH_TEST_HOST").map(|path| {
            let mut child = Command::new(path)
                .arg("Tests/StudioWire.lua")
                .current_dir(std::env::var_os("HUEFLETCH_TEST_DIR").expect("SDK test directory"))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let reader = BufReader::new(child.stdout.take().unwrap());
            External { child, reader }
        });
        Self {
            external,
            values: Values::from([
                ("Exposure".into(), 0.1),
                ("Contrast".into(), 10.),
                ("local_Exposure".into(), 0.1),
            ]),
            ..Default::default()
        }
    }
    pub(super) fn finish(mut self) {
        if let Some(mut peer) = self.external.take() {
            drop(peer.child.stdin.take());
            assert!(peer.child.wait().unwrap().success());
        }
    }
    pub(super) fn pipe(&mut self, p: &mut Panel, state: &str) {
        if let Some(peer) = self.external.as_mut() {
            let stream = peer.child.stdin.as_mut().unwrap();
            if !state.is_empty() {
                writeln!(stream, "!{state}").unwrap()
            }
            while let Some(mut request) = p.take_request() {
                request["version"] = json!(crate::PROTOCOL);
                writeln!(stream, "{request}").unwrap();
                let mut line = String::new();
                loop {
                    line.clear();
                    assert!(
                        peer.reader.read_line(&mut line).unwrap() > 0,
                        "SDK simulator closed"
                    );
                    if line.starts_with('{') {
                        break;
                    }
                }
                p.receive(serde_json::from_str(&line).unwrap());
            }
            return;
        }
        match state {
            "mask" | "library" | "crop" | "" => {}
            "other mask" | "other source" => self.changed = true,
            "verify filter" => assert_eq!(self.filter, "4 stars"),
            "verify restore" => assert!(self.filter.is_empty()),
            "verify mask" => assert!((self.values["local_Exposure"] - 0.4).abs() < 1e-8),
            "verify quick" => assert_eq!(self.quick, 0.1),
            "verify zoom" => assert!(self.zoom > 0.),
            _ => panic!("unknown state {state}"),
        }
        while let Some(q) = p.take_request() {
            let reply = self.reply(&q);
            p.receive(reply)
        }
    }
    fn reply(&mut self, q: &Value) -> Value {
        let mut a = json!({"id":q["id"],"kind":"ack","version":5,"accepted":true});
        match q["kind"].as_str().unwrap() {
            "ping" => a["pluginVersion"] = json!(crate::PLUGIN_VERSION),
            "query" => {
                a["kind"] = json!("result");
                a["name"] = q["name"].clone();
                if q["name"] == "context" {
                    a["module"] = json!("develop");
                    a["tool"] = json!("loupe");
                } else {
                    assert_eq!(q["name"], "presets");
                    a["items"] = json!([{"name":"Warm","group":"Test","id":"preset-1"}])
                }
            }
            "adjust" => {
                assert_eq!(q["scope"], "library");
                assert_eq!(q["parameter"], "Exposure");
                self.quick += q["delta"].as_f64().unwrap();
            }
            "command" => {
                assert_eq!(q["name"], "studio");
                let arg: Value = serde_json::from_str(q["argument"].as_str().unwrap()).unwrap();
                if arg["op"] == "arm" {
                    self.group = arg["group"].as_str().unwrap().into();
                    if self.group == "Panel" {
                        self.controls = serde_json::from_value(arg["controls"].clone()).unwrap();
                        if arg["panelTool"] == "preset" {
                            self.controls.push("PresetAmount".into())
                        }
                    }
                    self.ticket += 1;
                    self.seq = 0;
                    self.changed = false;
                    a["message"] = json!(format!("HF5/{}", self.ticket));
                } else {
                    self.seq += 1;
                    assert_eq!(arg["ticket"], self.ticket.to_string());
                    assert_eq!(arg["seq"], self.seq);
                    if self.changed {
                        a["accepted"] = json!(false)
                    } else {
                        self.operation(&arg, &mut a)
                    }
                }
            }
            _ => panic!("Unexpected request {q}"),
        }
        a
    }
    fn operation(&mut self, arg: &Value, a: &mut Value) {
        match (self.group.as_str(), arg["op"].as_str().unwrap()) {
            ("Panel", "read") => {
                let mut data = BTreeMap::new();
                for (key, &value) in &self.values {
                    if !self.controls.contains(key) {
                        continue;
                    }
                    let mut r = crate::controls::practice(key);
                    r.value = value;
                    data.insert(key, r);
                }
                a["message"] = json!(format!("HFBasic/{}", serde_json::to_string(&data).unwrap()));
            }
            ("Panel", "panelTool") => {
                assert_eq!(arg["preset"], "preset-1");
                let (value, label) = if arg["action"] == "apply" {
                    (50., "HFPreset")
                } else {
                    assert_eq!(arg["confirmed"], true);
                    assert_eq!(arg["previous"], self.values["PresetAmount"]);
                    (arg["value"].as_f64().unwrap(), "HFAmount")
                };
                self.values.insert("PresetAmount".into(), value);
                a["message"] = json!(format!("{label}/preset-1"));
            }
            ("Panel", "edit") => {
                let k = arg["choice"].as_str().unwrap();
                let v = arg["value"].as_f64().unwrap();
                let r = crate::controls::practice(k);
                assert_eq!(arg["action"], "exact");
                assert_eq!(arg["previous"], self.values[k]);
                assert!((r.minimum..=r.maximum).contains(&v));
                self.values.insert(k.into(), v);
                a["parameter"] = json!(k);
                a["value"] = json!(v);
                a["minimum"] = json!(r.minimum);
                a["maximum"] = json!(r.maximum);
            }
            ("Recipe", "edit") => {
                assert_eq!(arg["confirmed"], true);
                if arg["capture"] == true {
                    a["message"] = json!(format!(
                        "Values/{}",
                        json!({"local_Exposure":self.values["local_Exposure"]})
                    ))
                } else {
                    *self.values.get_mut("local_Exposure").unwrap() +=
                        arg["values"]["local_Exposure"].as_f64().unwrap();
                }
            }
            ("Filters", "edit") => {
                self.filter = match arg["choice"].as_str().unwrap() {
                    "Restore" => String::new(),
                    "Named preset" => arg["filterName"].as_str().unwrap().into(),
                    choice => choice.into(),
                };
            }
            ("Crop", "edit") => {
                assert_eq!(arg["handle"], "Zoom");
                self.zoom += arg["y"].as_f64().unwrap();
            }
            ("Sliders" | "Mono" | "Hue" | "Saturation" | "Luminance", "edit") => {
                let key = arg["choice"].as_str().unwrap();
                *self.values.entry(key.into()).or_default() += arg["z"].as_f64().unwrap();
            }
            _ => panic!("Unexpected operation {arg}"),
        }
    }
}
