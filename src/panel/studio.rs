//! Separate Studio tickets from slider panel tickets. A linked filter is
//! bound to a Library source and never authorizes slider or recipe writes.
use super::*;
use crate::{
    controls::{COLORS, param},
    studio::{COMMANDS, DATA, Recipe, global, local},
};
impl Panel {
    pub fn active_group(&self) -> Option<Group> {
        self.group.filter(|_| {
            self.online && self.ticket.is_some() && self.expires.is_some_and(|t| t > Instant::now())
        })
    }
    pub fn studio_link(&mut self, group: Group, new_tool: Option<&str>) {
        if !self.online
            || self.busy()
            || !group.supports(self.space, new_tool.is_some())
            || new_tool.is_some_and(|t| !DATA.tools.iter().any(|s| s == t))
        {
            return;
        }
        self.unlink("Checking Studio selection…");
        let mut request = json!({"op":"arm","group":group.name()});
        if let Some(tool) = new_tool {
            request["newTool"] = json!(tool);
            self.creating = true;
        }
        self.studio(Kind::LinkGroup(group), request)
    }
    pub fn probe(&mut self) {
        if self.busy() || !self.online {
            return;
        }
        self.unlink("Checking Lightroom capabilities…");
        self.studio(Kind::Action, json!({"op":"arm","group":"Diagnostics"}))
    }
    pub fn run_command(&mut self, command: &str) {
        if !self.online
            || self.space == Space::Offline
            || self.busy()
            || !COMMANDS.contains(&command)
        {
            return;
        }
        self.unlink("Waiting for Lightroom…");
        self.issue(Kind::Action, json!({"kind":"command","name":command}))
    }
    pub fn filter(&mut self, choice: &str, name: &str) {
        if self.active_group() != Some(Group::Filters) || !DATA.filters.iter().any(|s| s == choice)
        {
            return;
        }
        let mut op = json!({"op":"edit","choice":choice});
        if choice == "Named preset" {
            if name.trim().is_empty() || name.len() > 256 || name.chars().any(char::is_control) {
                self.note = "Enter the exact filter preset name (up to 256 bytes)".into();
                return;
            }
            op["filterName"] = json!(name);
        }
        self.next(Kind::StudioEdit, op)
    }
    pub fn recipe(&mut self, r: &Recipe, read: bool) {
        if self.active_group() != Some(Group::Recipe) || !local(&r.values) || self.busy() {
            return;
        }
        let kind = if read {
            Kind::Capture(r.values.keys().cloned().collect())
        } else {
            Kind::ApplyRecipe
        };
        self.next(
            kind,
            json!({"op":"edit","mode":r.mode,"values":r.values,"confirmed":true,"capture":read}),
        )
    }
    pub(super) fn finish_capture(&mut self, text: &str, keys: Vec<String>) {
        let values = text
            .strip_prefix("Values/")
            .and_then(|s| serde_json::from_str::<Values>(s).ok());
        if let Some(v) = values.filter(|v| local(v) && v.keys().eq(keys.iter())) {
            self.unlink("Values captured. Review the recipe before relinking.");
            self.capture = Some(v);
        } else {
            self.unlink("Unexpected captured values. Recipe unchanged.")
        }
    }
    pub fn move_control(&mut self, choice: &str, delta: f64, reset: bool) {
        let Some(g) = self.active_group() else { return };
        let id = match g {
            Group::Sliders => choice.to_owned(),
            Group::Mono if COLORS.contains(&choice) => format!("GrayMixer{choice}"),
            _ => return,
        };
        let Some(p) = param(&id).filter(|p| global(p)) else {
            return;
        };
        if !delta.is_finite() || delta.abs() > 20f64.min(p.max_delta) || (!reset && delta == 0.) {
            return;
        }
        self.next(
            Kind::StudioEdit,
            json!({"op":"edit","choice":choice,"x":0,"y":0,"z":delta,"reset":reset}),
        )
    }
    pub fn grade(&mut self, zone: usize, xyz: [i32; 3], reset: bool) {
        if self.active_group() != Some(Group::Grade(zone))
            || xyz.iter().any(|d| !(-20..=20).contains(d))
            || (!reset && xyz == [0; 3])
        {
            return;
        }
        let [x, y, z] = xyz;
        self.next(
            Kind::StudioEdit,
            json!({"op":"edit","x":x,"y":y,"z":z,"reset":reset}),
        )
    }
    pub fn crop_move(&mut self, handle: &str, x: f64, y: f64, z: f64) {
        if self.active_group() != Some(Group::Crop)
            || !DATA.crop.iter().any(|s| s == handle)
            || [x, y, z].iter().any(|v| !v.is_finite() || v.abs() > 10.)
        {
            return;
        }
        self.next(
            Kind::StudioEdit,
            json!({"op":"edit","handle":handle,"x":x,"y":y,"z":z}),
        )
    }
    pub fn preset_id(&self) -> Option<&str> {
        self.amount.as_ref().map(|(id, _)| id.as_str())
    }
    pub fn amount_reading(&self) -> Option<Reading> {
        if !self.linked() || self.amount.as_ref()?.1 <= Instant::now() {
            return None;
        }
        self.values.get("PresetAmount").copied()
    }
    pub fn set_amount(&mut self, id: &str, target: f64, confirmed: bool) {
        let Some(r) = self.amount_reading() else {
            return;
        };
        if !confirmed
            || self.preset_id() != Some(id)
            || !(r.minimum..=r.maximum).contains(&target)
            || r.value == target
        {
            return;
        }
        self.next(Kind::Amount(id.into()),json!({"op":"panelTool","action":"amount","confirmed":true,"preset":id,"previous":r.value,"value":target}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::{Book, sliders};
    fn start(space: Space, group: Group) -> Panel {
        let mut p = Panel {
            online: true,
            space,
            ..Panel::default()
        };
        p.studio_link(group, None);
        let q = p.take_request().unwrap();
        p.receive(
            json!({"kind":"ack","version":5,"id":q["id"],"accepted":true,"message":"HF5/checked"}),
        );
        assert_eq!(p.active_group(), Some(group));
        assert!(!p.linked());
        p
    }
    fn argument(p: &mut Panel) -> Value {
        let q = p.take_request().unwrap();
        serde_json::from_str(q["argument"].as_str().unwrap()).unwrap()
    }
    #[test]
    fn original_catalog_and_local_library() {
        assert_eq!(
            (
                COMMANDS.len(),
                sliders().count(),
                DATA.tools.len(),
                DATA.filters.len()
            ),
            (59, 110, 12, 21)
        );
        for i in 0..5 {
            assert!(local(&Recipe::example(i).values))
        }
        let mut b = Book::default();
        let mut r = Recipe::example(0);
        r.name = "Warm".into();
        b.recipes.push(r.clone());
        b.shortcuts.insert("A".into(), "viewGrid".into());
        assert!(b.valid());
        b.recipes.push(r);
        assert!(!b.valid());
        b.recipes.pop();
        b.shortcuts.insert("A".into(), "resetAll".into());
        assert!(!b.valid());
        b.shortcuts.clear();
        b.recipes[0].values.insert("Exposure".into(), 0.1);
        assert!(!b.valid());
        b.recipes[0].values = crate::controls::CATALOG
            .iter()
            .filter(|p| p.id.starts_with("local_"))
            .map(|p| (p.id.clone(), 1.))
            .collect();
        assert!(!b.valid());
    }
    #[test]
    fn studio_scope_and_channel_bounds() {
        let mut p = start(Space::Develop, Group::Sliders);
        p.filter("Picked", "");
        p.move_control("local_Exposure", 0.1, false);
        p.move_control("Exposure", f64::NAN, false);
        p.move_control("Exposure", 21., false);
        p.move_control("PresetAmount", 1., false);
        p.edit("Exposure", Some(0.3));
        assert!(!p.busy());
        p.move_control("Exposure", 0.05, false);
        let op = argument(&mut p);
        assert_eq!(op["z"], 0.05);
        assert_eq!(op["seq"], 1);
        let mut p = start(Space::Develop, Group::Mono);
        p.move_control("White", 1., false);
        assert!(!p.busy());
        p.move_control("Blue", 1., false);
        assert_eq!(argument(&mut p)["choice"], "Blue");
    }
    #[test]
    fn grading_requires_matching_range_and_bounded_packet() {
        let mut p = start(Space::Develop, Group::Grade(1));
        p.grade(0, [1, 0, 0], false);
        p.grade(1, [21, 0, 0], false);
        assert!(!p.busy());
        p.grade(1, [3, -4, 0], false);
        let op = argument(&mut p);
        assert_eq!((op["x"].as_i64(), op["y"].as_i64()), (Some(3), Some(-4)));
    }
    #[test]
    fn filters_cannot_edit_or_change_source() {
        let mut p = start(Space::Library, Group::Filters);
        p.recipe(&Recipe::example(0), false);
        p.filter("Named preset", "  ");
        p.filter("all", "");
        assert!(!p.busy());
        p.filter("Named preset", "Travel");
        let op = argument(&mut p);
        assert_eq!(op["ticket"], "checked");
        assert_eq!(op["filterName"], "Travel");
        p.receive(
            json!({"kind":"event","name":"context","version":5,"module":"develop","tool":"loupe"}),
        );
        p.filter("Edited", "");
        assert!(!p.busy());
        assert!(p.active_group().is_none());
    }
    #[test]
    fn mask_creation_allows_only_the_expected_transition() {
        let mut p = Panel {
            online: true,
            space: Space::Develop,
            ..Panel::default()
        };
        p.studio_link(Group::Recipe, Some("unknown"));
        assert!(!p.busy());
        p.studio_link(Group::Recipe, Some("brush"));
        let req = p.take_request().unwrap();
        p.receive(json!({"version":5,"kind":"event","name":"context","module":"develop","tool":"masking"}));
        p.receive(
            json!({"version":5,"kind":"ack","accepted":true,"id":req["id"],"message":"HF5/new"}),
        );
        p.recipe(&Recipe::example(0), true);
        let req = p.take_request().unwrap();
        p.receive(json!({"version":5,"kind":"ack","accepted":true,"id":req["id"],"message":r#"Values/{"local_Contrast":1}"#}));
        assert!(p.capture.is_none() && p.active_group().is_none());
    }
    #[test]
    fn amount_requires_live_id_confirmation_and_prior_value() {
        let mut p = Panel {
            online: true,
            space: Space::Develop,
            ticket: Some("1".into()),
            ..Panel::default()
        };
        p.renew();
        p.amount = Some(("warm".into(), Instant::now() + Duration::from_secs(10)));
        p.values.insert(
            "PresetAmount".into(),
            Reading {
                minimum: 0.,
                maximum: 100.,
                value: 45.,
            },
        );
        p.set_amount("warm", 55., false);
        p.set_amount("bad", 55., true);
        p.set_amount("warm", 110., true);
        assert!(!p.busy());
        p.amount.as_mut().unwrap().1 = Instant::now();
        p.set_amount("warm", 55., true);
        assert!(!p.busy());
        p.amount.as_mut().unwrap().1 = Instant::now() + Duration::from_secs(5);
        p.set_amount("warm", 55., true);
        assert_eq!(argument(&mut p)["previous"], 45.);
    }
    #[test]
    #[ignore = "Requires Lua 5.1 or HUEFLETCH_LUA"]
    fn plugin_roundtrip_studio() {
        use std::{
            io::{BufRead, BufReader, Write},
            process::{Command, Stdio},
        };
        let mut child = Command::new(std::env::var("HUEFLETCH_LUA").unwrap_or("lua5.1".into()))
            .args([
                "-e",
                r#"print=function()end;dofile("Tests/StudioWire.lua")"#,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut reader = BufReader::new(child.stdout.take().unwrap());
        let mut p = Panel::default();
        let mut pipe = |p: &mut Panel, fixture: &str| {
            let stream = child.stdin.as_mut().unwrap();
            if !fixture.is_empty() {
                writeln!(stream, "!{fixture}").unwrap();
            }
            while let Some(mut request) = p.take_request() {
                request["version"] = json!(5);
                writeln!(stream, "{request}").unwrap();
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                p.receive(serde_json::from_str(&line).unwrap());
            }
        };
        p.connected();
        pipe(&mut p, "");
        p.query_presets();
        pipe(&mut p, "");
        assert!(p.complete_presets, "{}", p.note);
        p.arm(&["Exposure".into()], Some("preset"));
        pipe(&mut p, "");
        p.preset("preset-1");
        pipe(&mut p, "");
        assert_eq!(p.amount_reading().map(|r| r.value), Some(50.), "{}", p.note);
        p.set_amount("preset-1", 58., true);
        pipe(&mut p, "");
        assert_eq!(p.amount_reading().unwrap().value, 58.);
        p.studio_link(Group::Sliders, None);
        pipe(&mut p, "");
        p.move_control("Exposure", 0.05, false);
        pipe(&mut p, "");
        assert_eq!(p.rejected, 0, "{}", p.note);
        p.studio_link(Group::Mono, None);
        pipe(&mut p, "");
        p.move_control("Blue", 1., false);
        pipe(&mut p, "");
        assert_eq!(p.rejected, 0, "{}", p.note);
        p.space = Space::Masking;
        p.studio_link(Group::Recipe, None);
        pipe(&mut p, "mask");
        p.recipe(&Recipe::example(0), true);
        pipe(&mut p, "");
        assert_eq!(p.capture.take().unwrap()["local_Exposure"], 0.1);
        p.studio_link(Group::Recipe, None);
        pipe(&mut p, "");
        p.recipe(&Recipe::example(0), false);
        pipe(&mut p, "");
        pipe(&mut p, "verify mask");
        p.studio_link(Group::Recipe, None);
        pipe(&mut p, "");
        p.recipe(&Recipe::example(0), false);
        pipe(&mut p, "other mask");
        assert_eq!(p.rejected, 1);
        assert!(p.active_group().is_none());
        p.space = Space::Library;
        p.studio_link(Group::Filters, None);
        pipe(&mut p, "library");
        p.filter("4 stars", "");
        pipe(&mut p, "");
        pipe(&mut p, "verify filter");
        p.filter("Restore", "");
        pipe(&mut p, "");
        pipe(&mut p, "verify restore");
        p.filter("Named preset", "Travel");
        pipe(&mut p, "");
        assert_eq!(p.rejected, 1, "{}", p.note);
        p.filter("Restore", "");
        pipe(&mut p, "other source");
        assert_eq!(p.rejected, 2);
        let mut keys = Playback::default();
        keys.arm(&mut p, Space::Library);
        assert!(keys.start(
            &mut p,
            vec![crate::commands::Operation::Adjust(
                "library/Exposure".into(),
                0.1
            )]
        ));
        pipe(&mut p, "");
        keys.tick(&mut p, Instant::now());
        assert!(keys.live() && !keys.running(), "{}", p.note);
        pipe(&mut p, "verify quick");
        p.space = Space::Crop;
        p.studio_link(Group::Crop, None);
        pipe(&mut p, "crop");
        p.crop_move("Zoom", 0., 1., 0.);
        pipe(&mut p, "");
        pipe(&mut p, "verify zoom");
        assert_eq!(p.rejected, 2, "{}", p.note);
        drop(child.stdin.take());
        assert!(child.wait().unwrap().success());
    }
}
