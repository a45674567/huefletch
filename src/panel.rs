//! A single serial transaction per selection. The plugin checks the actual target again.
mod playback;
mod studio;
#[cfg(test)]
mod test_host;
use crate::studio::{Group, Values};
pub use playback::Playback;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Space {
    #[default]
    Offline,
    Develop,
    Masking,
    Crop,
    Remove,
    Library,
}
impl Space {
    pub fn name(self) -> &'static str {
        match self {
            Self::Develop => "Develop",
            Self::Masking => "Masking",
            Self::Crop => "Crop",
            Self::Remove => "Remove",
            Self::Library => "Library",
            Self::Offline => "Offline",
        }
    }
    fn context(m: &Value) -> Self {
        match m["module"].as_str() {
            Some("library") => Self::Library,
            Some("develop") => match m["tool"].as_str() {
                Some("masking") => Self::Masking,
                Some("dust") => Self::Remove,
                Some("crop") => Self::Crop,
                Some("loupe" | "redeye" | "upright") => Self::Develop,
                _ => Self::Offline,
            },
            _ => Self::Offline,
        }
    }
}
#[derive(Debug, Copy, Clone, Deserialize, Serialize, PartialEq)]
pub struct Reading {
    pub value: f64,
    pub minimum: f64,
    pub maximum: f64,
}
impl Reading {
    pub fn valid(self) -> bool {
        self.minimum.is_finite()
            && self.maximum.is_finite()
            && self.maximum > self.minimum
            && (self.minimum..=self.maximum).contains(&self.value)
    }
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub id: String,
    pub group: String,
    pub name: String,
}

#[derive(Debug, PartialEq)]
enum Kind {
    Keyboard,
    Ping,
    Context,
    Arm,
    Read,
    Edit(String, Option<f64>),
    Action,
    Presets,
    Tool,
    Compare,
    LinkGroup(Group),
    StudioEdit,
    Capture(Vec<String>),
    ApplyRecipe,
    PresetApply(String),
    Amount(String),
}
#[derive(Debug)]
struct Pending {
    id: u64,
    kind: Kind,
    sent: Instant,
}
#[derive(Default)]
pub struct Panel {
    pub space: Space,
    tool: String,
    pub online: bool,
    pub note: String,
    pub plugin: String,
    pub ping_ms: Option<u128>,
    pub rejected: usize,
    pub presets: Vec<Preset>,
    pub complete_presets: bool,
    group: Option<Group>,
    creating: bool,
    pub capture: Option<Values>,
    amount: Option<(String, Instant)>,
    edits: VecDeque<u128>,
    pub values: BTreeMap<String, Reading>,
    controls: Vec<String>,
    ticket: Option<String>,
    sequence: u32,
    expires: Option<Instant>,
    id: u64,
    key_ack: Option<u64>,
    pending: Option<Pending>,
    out: Option<Value>,
    panel_tool: Option<String>,
}
impl Panel {
    pub fn tool(&self) -> &str {
        &self.tool
    }
    pub fn cancel_keyboard(&mut self) {
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.kind == Kind::Keyboard)
        {
            self.unlink("Playback stopped. Verify the last command in Classic.");
        }
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn linked(&self) -> bool {
        self.online
            && self.ticket.is_some()
            && !self.values.is_empty()
            && self.expires.is_some_and(|t| Instant::now() < t)
    }
    pub fn statistics(&self) -> (usize, Option<u128>, Option<u128>) {
        let mut sorted: Vec<_> = self.edits.iter().copied().collect();
        sorted.sort_unstable();
        let n = sorted.len();
        if n == 0 {
            return (0, None, None);
        }
        (
            n,
            Some(sorted[(n - 1) / 2]),
            Some(sorted[(n * 95 - 1) / 100]),
        )
    }
    pub fn reset_stats(&mut self) {
        self.edits.clear();
        self.rejected = 0;
        self.ping_ms = None;
    }
    pub fn unlink(&mut self, reason: &str) {
        self.key_ack = None;
        self.pending = None;
        self.out = None;
        self.ticket = None;
        self.group = None;
        self.creating = false;
        self.capture = None;
        self.amount = None;
        self.expires = None;
        self.values.clear();
        self.sequence = 0;
        self.controls.clear();
        self.panel_tool = None;
        self.note = reason.into();
    }
    pub fn disconnected(&mut self, reason: &str) {
        self.unlink(reason);
        self.online = false;
        self.space = Space::Offline;
        self.tool.clear();
        self.plugin.clear();
        self.presets.clear();
        self.complete_presets = false;
        self.ping_ms = None;
    }
    pub fn connected(&mut self) {
        self.disconnected("Checking Lightroom…");
        self.online = true;
        self.ping()
    }
    fn issue(&mut self, kind: Kind, mut payload: Value) {
        if !self.online || self.busy() {
            return;
        }
        self.id += 1;
        payload["id"] = json!(self.id);
        self.pending = Some(Pending {
            id: self.id,
            kind,
            sent: Instant::now(),
        });
        self.out = Some(payload);
    }
    pub fn take_request(&mut self) -> Option<Value> {
        self.out.take()
    }
    pub fn ping(&mut self) {
        self.issue(Kind::Ping, json!({"kind":"ping"}))
    }
    pub fn query_presets(&mut self) {
        if self.online && !self.busy() {
            self.complete_presets = false;
            self.presets.clear();
            self.issue(Kind::Presets, json!({"kind":"query","name":"presets"}))
        }
    }
    fn studio(&mut self, kind: Kind, fields: Value) {
        self.issue(
            kind,
            json!({"kind":"command","name":"studio","argument":fields.to_string()}),
        );
    }
    pub fn arm(&mut self, ids: &[String], tool: Option<&str>) {
        if self.busy()
            || !self.online
            || !matches!(self.space, Space::Develop | Space::Masking | Space::Crop)
            || ids.len() > 6
            || (ids.is_empty() && tool.is_none())
        {
            return;
        }
        self.unlink("Checking selection…");
        self.controls = ids.to_vec();
        self.panel_tool = tool.map(String::from);
        let mut msg =
            json!({"op":"arm","workspace":self.space.name(),"group":"Panel","controls":ids});
        if let Some(t) = tool {
            msg["panelTool"] = json!(t)
        }
        self.studio(Kind::Arm, msg)
    }
    fn next(&mut self, kind: Kind, mut fields: Value) {
        if self.busy() || self.ticket.is_none() || self.expires.is_none_or(|x| Instant::now() >= x)
        {
            return;
        }
        self.sequence += 1;
        fields["ticket"] = json!(self.ticket);
        fields["seq"] = json!(self.sequence);
        self.studio(kind, fields)
    }
    pub fn read(&mut self) {
        self.next(Kind::Read, json!({"op":"read"}))
    }
    pub fn pending_edit(&self, key: &str) -> Option<f64> {
        match &self.pending.as_ref()?.kind {
            Kind::Edit(id, value) if id == key => *value,
            _ => None,
        }
    }
    pub fn edit(&mut self, key: &str, target: Option<f64>) {
        if !self.linked() || !self.controls.iter().any(|s| s == key) {
            return;
        }
        let Some(old) = self.values.get(key) else {
            return;
        };
        let mut msg = json!({"op":"edit","choice":key,"action":"reset"});
        if let Some(value) = target {
            if !(old.minimum..=old.maximum).contains(&value) || value == old.value {
                return;
            }
            msg["action"] = json!("exact");
            msg["value"] = json!(value);
            msg["previous"] = json!(old.value);
        }
        self.next(Kind::Edit(key.into(), target), msg)
    }
    pub fn action(&mut self, command: &str, argument: Option<&str>) {
        if self.space == Space::Offline || self.busy() {
            return;
        }
        if self.linked() && self.space == Space::Develop && command.starts_with("viewDevelop") {
            self.next(Kind::Compare, json!({"op":"panelView","command":command}));
            return;
        }
        self.unlink("Waiting for Lightroom…");
        let mut fields =
            json!({"op":"panelAction","workspace":self.space.name(),"command":command});
        if let Some(arg) = argument {
            fields["argument"] = json!(arg)
        }
        self.studio(Kind::Action, fields)
    }
    pub fn frame(&mut self, handle: &str, x: f64, y: f64) {
        if self.panel_tool.as_deref() == Some("compose")
            && self.linked()
            && x.abs() <= 10.
            && y.abs() <= 10.
        {
            self.next(
                Kind::Tool,
                json!({"op":"panelTool","action":"frame","handle":handle,"x":x,"y":y}),
            )
        }
    }
    pub fn preset(&mut self, id: &str) {
        if self.panel_tool.as_deref() == Some("preset")
            && self.linked()
            && self.presets.iter().any(|p| p.id == id && p.valid())
            && self
                .amount
                .as_ref()
                .is_none_or(|(applied, _)| applied != id)
        {
            self.next(
                Kind::PresetApply(id.into()),
                json!({"op":"panelTool","action":"apply","preset":id}),
            )
        }
    }
    pub fn tick(&mut self) {
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.sent.elapsed() > Duration::from_secs(4))
        {
            self.disconnected("Response timed out. Check Lightroom before trying again.")
        } else if self.expires.is_some_and(|x| Instant::now() >= x) {
            self.unlink("Link expired. Check the selection and link again.")
        }
    }
    fn renew(&mut self) {
        self.expires = Some(Instant::now() + Duration::from_secs(59))
    }
    pub fn receive(&mut self, msg: Value) {
        // A frame delayed by sleep or a modal window can receive a buffered
        // response before the next regular tick. Never revive an expired link.
        self.tick();
        if !self.online || msg["version"] != crate::PROTOCOL {
            return;
        }
        let kind = msg["kind"].as_str().unwrap_or("");
        let event = kind == "event" && msg["name"] == "context";
        if !event && self.pending.as_ref().is_none_or(|p| msg["id"] != p.id) {
            return;
        }
        if event
            || (kind == "result"
                && msg["name"] == "context"
                && self
                    .pending
                    .as_ref()
                    .is_some_and(|p| p.kind == Kind::Context))
        {
            let space = Space::context(&msg);
            let tool = msg["tool"].as_str().unwrap_or("");
            if !event {
                self.pending = None
            }
            if self.space != space || self.tool != tool {
                let entering_mask =
                    self.creating && self.space == Space::Develop && space == Space::Masking;
                self.space = space;
                self.tool = tool.into();
                if entering_mask {
                    return;
                }
                if self
                    .pending
                    .as_ref()
                    .is_some_and(|p| matches!(p.kind, Kind::Ping | Kind::Context))
                {
                    return;
                }
                self.unlink("Workspace changed. Check the selection before linking.");
            }
            if self.space == Space::Offline {
                self.note = "Open Develop or Library in Classic.".into()
            }
            return;
        }
        let Some(pending) = self.pending.take() else {
            return;
        };
        if kind == "result" && pending.kind == Kind::Presets && msg["name"] == "presets" {
            self.presets = serde_json::from_value(msg["items"].clone()).unwrap_or_default();
            self.complete_presets = msg["truncated"].as_bool() != Some(true)
                && msg["items"].is_array()
                && self.presets.len() == msg["items"].as_array().map_or(0, Vec::len)
                && self.presets.iter().all(Preset::valid);
            self.presets.retain(Preset::valid);
            self.note = format!("{} presets available", self.presets.len());
            return;
        }
        if kind != "ack" || msg["accepted"] != true {
            self.rejected = self.rejected.saturating_add(1);
            self.unlink(
                msg["message"]
                    .as_str()
                    .unwrap_or("Request rejected. Relink the selection."),
            );
            return;
        }
        let text = msg["message"].as_str().unwrap_or("");
        match pending.kind {
            Kind::Ping => {
                self.ping_ms = Some(pending.sent.elapsed().as_millis());
                self.plugin = msg["pluginVersion"]
                    .as_str()
                    .filter(|s| {
                        s.len() <= 48
                            && s.bytes()
                                .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
                    })
                    .unwrap_or("Unknown")
                    .to_string();
                self.note = "Lightroom replied".into();
                self.issue(Kind::Context, json!({"kind":"query","name":"context"}))
            }
            Kind::Arm | Kind::LinkGroup(_) => {
                let Some(ticket) = text
                    .strip_prefix("HF5/")
                    .filter(|x| !x.is_empty() && x.len() <= 80)
                else {
                    self.unlink("Invalid selection ticket");
                    return;
                };
                self.ticket = Some(ticket.into());
                self.renew();
                if let Kind::LinkGroup(group) = pending.kind {
                    self.group = Some(group);
                    self.note = if self.creating {
                        "Finish and select the new mask in Classic before confirming.".into()
                    } else {
                        format!("{} linked", group.title())
                    };
                } else {
                    self.read()
                }
            }
            Kind::Read => {
                let result = text
                    .strip_prefix("HFBasic/")
                    .and_then(|body| serde_json::from_str::<BTreeMap<String, Reading>>(body).ok());
                let Some(values) = result.filter(|v| {
                    self.controls.iter().all(|k| v.contains_key(k))
                        && v.iter().all(|(k, x)| {
                            x.valid()
                                && (self.controls.contains(k)
                                    || (self.panel_tool.as_deref() == Some("preset")
                                        && k == "PresetAmount"))
                        })
                }) else {
                    self.unlink("Incomplete or invalid slider values. Relink the selection.");
                    return;
                };
                self.values = values;
                self.note = "Selection linked".into()
            }
            Kind::Edit(id, _) => {
                let updated = serde_json::from_value::<Reading>(msg.clone())
                    .ok()
                    .filter(|r| r.valid());
                if msg["parameter"] != id || updated.is_none() {
                    self.unlink("Could not verify the edit. Check Lightroom.");
                    return;
                }
                self.values.insert(id, updated.unwrap());
                self.renew();
                self.note = "Adjustment applied".into();
                if self.edits.len() == 256 {
                    self.edits.pop_front();
                }
                self.edits.push_back(pending.sent.elapsed().as_millis())
            }
            Kind::Tool => {
                self.renew();
                self.read()
            }
            Kind::Action | Kind::Compare | Kind::Keyboard => {
                if pending.kind == Kind::Keyboard {
                    self.key_ack = Some(pending.id)
                }
                self.note = if text.is_empty() || text.starts_with("HFView/") {
                    "Action completed".into()
                } else {
                    text.into()
                }
            }
            ref operation @ (Kind::PresetApply(ref id) | Kind::Amount(ref id)) => {
                let prefix = if matches!(operation, Kind::PresetApply(_)) {
                    "HFPreset"
                } else {
                    "HFAmount"
                };
                if text != format!("{prefix}/{id}") {
                    self.unlink("Unverified preset response. Check Classic.");
                    return;
                }
                self.amount = Some((id.clone(), pending.sent + Duration::from_secs(11)));
                self.renew();
                self.read();
            }
            Kind::StudioEdit => {
                self.renew();
                self.note = text.into();
            }
            Kind::ApplyRecipe => self.unlink(text),
            Kind::Capture(keys) => self.finish_capture(text, keys),
            _ => self.unlink("Unexpected Lightroom response"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ready() -> Panel {
        let mut p = Panel::default();
        p.connected();
        let id = p.take_request().unwrap()["id"].clone();
        p.receive(json!({"kind":"ack","version":5,"id":id,"accepted":true}));
        let id = p.take_request().unwrap()["id"].clone();
        p.receive(json!({"kind":"result","version":5,"id":id,"name":"context","module":"develop","tool":"loupe"}));
        p
    }
    fn ack(p: &mut Panel, message: &str) {
        let id = p.take_request().unwrap()["id"].clone();
        p.receive(json!({"kind":"ack","version":5,"id":id,"accepted":true,"message":message}));
    }
    #[test]
    fn invalid_range_fails_closed() {
        let mut p = ready();
        p.arm(&["Exposure".into()], None);
        ack(&mut p, "HF5/ticket");
        ack(
            &mut p,
            r#"HFBasic/{"Exposure":{"value":8,"minimum":-5,"maximum":5}}"#,
        );
        assert!(!p.linked());
        p.edit("Exposure", Some(0.2));
        assert!(p.take_request().is_none());
    }
    #[test]
    fn workspace_change_cancels_stale_ack() {
        let mut p = ready();
        p.arm(&["Exposure".into()], None);
        ack(&mut p, "HF5/ticket");
        ack(
            &mut p,
            r#"HFBasic/{"Exposure":{"value":0.5,"minimum":-5,"maximum":5}}"#,
        );
        assert!(p.linked());
        for x in [99., -99., f64::NAN] {
            p.edit("Exposure", Some(x));
            assert!(!p.busy())
        }
        p.edit("Exposure", Some(1.));
        assert_eq!(p.pending_edit("Exposure"), Some(1.0));
        assert_eq!(p.pending_edit("Shadows"), None);
        let req = p.take_request().unwrap();
        let msg: Value = serde_json::from_str(req["argument"].as_str().unwrap()).unwrap();
        assert_eq!(msg["previous"], 0.5);
        assert_eq!(msg["seq"], 2);
        p.receive(
            json!({"kind":"event","name":"context","version":5,"module":"develop","tool":"crop"}),
        );
        p.receive(json!({"kind":"ack","version":5,"id":req["id"],"parameter":"Exposure","accepted":true,"value":1,"minimum":-5,"maximum":5}));
        assert!(!p.linked());
        assert!(p.values.is_empty());
        assert_eq!(p.space, Space::Crop);
    }

    #[test]
    fn expired_responses_cannot_renew_a_link() {
        for timeout in [false, true] {
            let mut p = ready();
            p.arm(&["Exposure".into()], None);
            ack(&mut p, "HF5/original");
            ack(
                &mut p,
                r#"HFBasic/{"Exposure":{"value":0,"minimum":-5,"maximum":5}}"#,
            );
            p.edit("Exposure", Some(0.25));
            let message = p.take_request().unwrap();
            if timeout {
                p.pending.as_mut().unwrap().sent -= Duration::from_secs(5)
            } else {
                p.expires = Some(Instant::now());
            }
            p.receive(
                json!({"kind":"ack","version":5,"id":message["id"],"accepted":true,
                "parameter":"Exposure","minimum":-5,"maximum":5,"value":0.25}),
            );
            assert_eq!(p.online, !timeout);
            assert!(!p.linked() && !p.busy() && p.values.is_empty());
            assert_eq!(p.statistics().0, 0);
        }
    }

    #[test]
    fn cancelling_keys_invalidates_pending_ack_but_preserves_other_requests() {
        let mut p = ready();
        p.issue(Kind::Keyboard, json!({"kind":"command","name":"nextPhoto"}));
        let id = p.id;
        p.cancel_keyboard();
        assert!(p.take_request().is_none());
        p.ping();
        p.cancel_keyboard();
        p.receive(json!({"kind":"ack","version":5,"id":id,"accepted":true}));
        assert_eq!(p.take_request().unwrap()["kind"], "ping");
        assert!(p.key_ack.is_none());
    }

    #[test]
    #[ignore = "Paced editing run, dispatched separately in CI"]
    fn editing_soak() {
        let seconds = std::env::var("HUEFLETCH_SOAK_SECONDS")
            .ok()
            .map(|s| s.parse::<u64>().unwrap())
            .unwrap_or(3600);
        assert!((1..=86400).contains(&seconds));
        let mut peer = test_host::Host::new();
        let mut panel = Panel::default();
        let start = Instant::now();
        let mut n = 0usize;
        while start.elapsed() < Duration::from_secs(seconds) {
            if n.is_multiple_of(1000) {
                panel.disconnected("Test reconnection");
                panel.connected();
                peer.pipe(&mut panel, "");
                panel.arm(&["Exposure".into()], None);
                peer.pipe(&mut panel, "");
            }
            assert!(panel.linked());
            let target = if n.is_multiple_of(2) { 0.5 } else { 0.25 };
            panel.edit("Exposure", Some(target));
            peer.pipe(&mut panel, "");
            panel.read();
            peer.pipe(&mut panel, "");
            assert_eq!(panel.values["Exposure"].value, target);
            assert!(!panel.busy() && panel.out.is_none());
            assert!(panel.edits.len() <= 256);
            n += 1;
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(panel.rejected, 0);
        eprintln!(
            "{n} verified edits in {seconds}s, last-window timings {:?}",
            panel.statistics()
        );
        peer.finish();
    }

    #[test]
    fn plugin_roundtrip() {
        let mut peer = crate::panel::test_host::Host::new();
        let mut p = Panel::default();
        p.connected();
        peer.pipe(&mut p, "");
        assert_eq!(p.space, Space::Develop);
        assert_eq!(p.plugin, crate::PLUGIN_VERSION);
        p.arm(&["Exposure".into(), "Contrast".into()], None);
        peer.pipe(&mut p, "");
        assert!(p.linked(), "{}", p.note);
        for i in 0..500 {
            let value = if i % 2 == 0 { 0.5 } else { 0.25 };
            p.edit("Exposure", Some(value));
            peer.pipe(&mut p, "");
            assert_eq!(p.values["Exposure"].value, value);
            p.read();
            peer.pipe(&mut p, "");
            assert_eq!(p.values["Exposure"].value, value);
        }
        assert_eq!(p.statistics().0, 256);
        peer.finish();
    }
}
