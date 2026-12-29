//! Platform-independent keyboard and pointer decisions. No event injection or
//! SDK calls happen here. Native callers own the source events and focus checks.
use crate::controls::{Binding, CATALOG, Profile, ScrollSteps};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    Develop,
    Mask,
    Library,
    Other,
    Import,
    Away,
}
impl Context {
    fn scope(self) -> Option<&'static str> {
        match self {
            Self::Develop | Self::Mask => Some("develop"),
            Self::Library => Some("library"),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Down(String, bool),
    Up(String),
    Wheel {
        amount: f32,
        continuous: bool,
        momentum: bool,
        shift: bool,
    },
    Press(Button, u8),
    Release(Button),
    Move {
        dx: f64,
        dy: f64,
        shift: bool,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Button {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Command(String),
    Shortcut(String),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    Begin(String),
    End(String),
    Adjust(String, f64),
    Reset(String),
    Unavailable(String),
    Reveal(String),
    Action(Action),
    Pause(bool),
    Reference,
    OpenPalette,
    ClosePalette,
    RestorePointer,
}
#[derive(Default, Debug, PartialEq)]
pub enum Decision {
    #[default]
    Pass,
    Consume,
    Replay(Vec<Input>),
}
#[derive(Default, Debug)]
pub struct Outcome {
    pub decision: Decision,
    pub intents: Vec<Intent>,
}
impl Outcome {
    fn consume(&mut self) {
        self.decision = Decision::Consume;
    }
    fn replay(&mut self, events: Vec<Input>) {
        if !events.is_empty() {
            self.decision = Decision::Replay(events)
        }
    }
}

#[derive(Default, Clone)]
pub struct Slot {
    pub dial: Option<String>,
    pub down: Option<String>,
    pub up: Option<String>,
    pub normal: Option<f64>,
    pub coarse: Option<f64>,
}
#[derive(Clone)]
pub struct Bindings {
    pub slots: BTreeMap<String, Slot>,
    pub actions: BTreeMap<(String, String), Action>,
    pub combo: Option<String>,
    pub palette: Option<String>,
    pub reference: Option<String>,
    pub pause: Option<String>,
    pub import: [Option<String>; 3],
    pub import_shortcuts: [Option<String>; 3],
    pub advance: bool,
    pub inverted: bool,
    pub coarse: bool,
    pub travel: f32,
    pub paired: bool,
    pub accelerate: bool,
    pub drag_travel: f64,
    pub require_button: bool,
    pub return_pointer: bool,
    pub arrows: bool,
    pub follow_mask: bool,
    pub double_reset: bool,
    pub middle_reset: bool,
    pub navigate: bool,
    pub reveal: bool,
    pub pin: bool,
}
impl Bindings {
    /// Editor events may only affect controls shown on the current panel.
    /// Command combos and shortcuts intended for other applications stay off.
    pub fn editor(profile: &Profile, ids: &[String]) -> Self {
        let mut map = Self::empty();
        map.coarse = profile.coarse;
        map.travel = profile.trackpad_points;
        map.inverted = profile.inverted;
        map.paired = profile.paired_wheel;
        map.accelerate = profile.accelerate;
        map.drag_travel = profile.drag_points;
        map.navigate = false;
        map.arrows = profile.shortcuts.arrows;
        map.require_button = profile.shortcuts.require_button;
        map.middle_reset = profile.shortcuts.middle_reset;
        map.double_reset = profile.shortcuts.double_reset;
        map.return_pointer = false;
        for id in ids {
            map.slots.insert(
                format!("develop/{id}"),
                Slot {
                    dial: profile.dial_key(id).map(str::to_owned),
                    down: profile.assigned(Binding::Decrease, id).map(str::to_owned),
                    up: profile.assigned(Binding::Increase, id).map(str::to_owned),
                    normal: profile.steps.get(id).map(|s| s[0]),
                    coarse: profile.steps.get(id).map(|s| s[1]),
                },
            );
        }
        if map.slots.values().any(|s| {
            [&s.up, &s.down]
                .into_iter()
                .flatten()
                .any(|v| v.contains("Combo+"))
        }) {
            map.combo = crate::shortcuts::optional(&profile.shortcuts.combo)
        }
        map
    }
    fn empty() -> Self {
        Self {
            slots: BTreeMap::new(),
            actions: BTreeMap::new(),
            combo: None,
            palette: None,
            reference: None,
            pause: None,
            import: [None, None, None],
            import_shortcuts: ["P", "X", "LeftOf1"].map(|s| Some(s.into())),
            advance: false,
            inverted: false,
            coarse: false,
            travel: 12.,
            paired: false,
            accelerate: false,
            drag_travel: 6.,
            require_button: true,
            return_pointer: true,
            arrows: true,
            follow_mask: true,
            double_reset: true,
            middle_reset: true,
            navigate: true,
            reveal: false,
            pin: false,
        }
    }
    fn resolve(&self, target: &str, ctx: Context) -> Option<String> {
        if ctx != Context::Mask || !self.follow_mask || target.starts_with("develop/local_") {
            return Some(target.into());
        }
        let id = target.strip_prefix("develop/")?;
        let suffix = match id {
            "LuminanceSmoothing" => "LuminanceNoise",
            "GrainAmount" => "Grain",
            "DefringePurpleAmount" => "Defringe",
            "PresetAmount" => "Amount",
            "Exposure" | "Contrast" | "Highlights" | "Shadows" | "Whites" | "Blacks"
            | "Temperature" | "Tint" | "Texture" | "Clarity" | "Dehaze" | "Saturation"
            | "Sharpness" => id,
            _ => return None,
        };
        let local = format!("local_{suffix}");
        crate::controls::param(&local).map(|_| format!("develop/{local}"))
    }
    fn lookup(&self, scope: &str, chord: &str, dial: bool) -> Option<(&str, i32, bool)> {
        for (c, extra) in [(Some(chord), false), (chord.strip_prefix("Shift+"), true)] {
            let Some(key) = c else { continue };
            for (target, s) in &self.slots {
                if !target.split_once('/').is_some_and(|(a, _)| a == scope) {
                    continue;
                }
                if dial && s.dial.as_deref() == Some(key) {
                    return Some((target, 0, extra));
                }
                if !dial {
                    if s.down.as_deref() == Some(key) {
                        return Some((target, -1, extra));
                    }
                    if s.up.as_deref() == Some(key) {
                        return Some((target, 1, extra));
                    }
                }
            }
        }
        None
    }
    fn action(&self, scope: &str, chord: &str) -> Option<Action> {
        [scope, "any"]
            .into_iter()
            .find_map(|s| self.actions.get(&(s.into(), chord.into())).cloned())
    }
    fn step(&self, id: &str, alternate: bool) -> Option<f64> {
        let (scope, param) = id.split_once('/')?;
        let desc = CATALOG.iter().find(|p| p.scope == scope && p.id == param)?;
        let slot = self.slots.get(id);
        let step = if self.coarse ^ alternate {
            slot.and_then(|s| s.coarse).unwrap_or(desc.coarse)
        } else {
            slot.and_then(|s| s.normal).unwrap_or(desc.normal)
        };
        (step.is_finite() && step > 0.).then_some(step)
    }
    fn adjust(&self, id: &str, ticks: f64, alternate: bool, out: &mut Outcome) {
        if let Some(step) = self.step(id, alternate) {
            let delta = (step * ticks * 10000.).round() / 10000.;
            if delta != 0. && delta.is_finite() {
                out.intents.push(Intent::Adjust(id.to_owned(), delta))
            }
        }
    }
}
impl Default for Bindings {
    fn default() -> Self {
        let mut map = Self::empty();
        let data: serde_json::Value =
            serde_json::from_str(include_str!("../Shared/fixtures/standard-layout.json")).unwrap();
        let system = |s: &str| data["systemKeys"][s].as_str().map(str::to_owned);
        map.combo = system("comboKey");
        map.palette = system("paletteKey");
        map.reference = system("keyReferenceToggle");
        map.pause = system("pauseToggle");
        for scope in ["develop", "library"] {
            for (id, key) in data[scope]["dial"].as_object().unwrap() {
                map.slots.entry(format!("{scope}/{id}")).or_default().dial =
                    key.as_str().map(str::to_owned)
            }
        }
        for key in data["commandKeys"].as_array().unwrap() {
            let field = |v: &serde_json::Value| v.as_str().unwrap().to_owned();
            map.actions.insert(
                (field(&key["scope"]), field(&key["chord"])),
                Action::Command(field(&key["action"]["command"])),
            );
        }
        map
    }
}

fn base(chord: &str) -> &str {
    chord.rsplit('+').next().unwrap_or(chord)
}
#[derive(Default)]
pub struct Speed {
    previous: f64,
    streak: i32,
    positive: bool,
}
impl Speed {
    pub fn scale(&mut self, ticks: i32, at: f64, enabled: bool) -> i32 {
        if !enabled || !at.is_finite() {
            *self = Self::default();
            return ticks;
        }
        if ticks == 0 {
            return 0;
        }
        if self.positive == (ticks > 0) && at > self.previous && at - self.previous <= 0.095 {
            self.streak = (self.streak + 1).min(6)
        } else {
            self.streak = 1
        }
        self.positive = ticks > 0;
        self.previous = at;
        (ticks
            * match self.streak {
                6 => 3,
                3.. => 2,
                _ => 1,
            })
        .clamp(-10, 10)
    }
}
struct Dial {
    chord: String,
    original: String,
    target: Option<String>,
    tap: Option<Action>,
    used: bool,
    began: bool,
    dragged: bool,
    notified: bool,
    scroll: ScrollSteps,
    speed: Speed,
    residual: [f64; 2],
}
impl Dial {
    fn follow(&mut self, map: &Bindings, ctx: Context, out: &mut Outcome) {
        if let Some(scope) = ctx.scope()
            && let Some((id, _, _)) = map.lookup(scope, &self.chord, true)
        {
            self.original = id.into();
            let next = map.resolve(id, ctx);
            if next != self.target {
                if let Some(prev) = self.target.take()
                    && self.began
                {
                    out.intents.push(Intent::End(prev))
                }
                self.began = false;
                self.notified = false;
                self.speed = Speed::default();
                self.residual = [0.; 2];
                self.scroll = ScrollSteps::default();
                self.target = next;
                self.tap = map.action(scope, &self.chord)
            }
        } else if ctx == Context::Mask && map.follow_mask {
            self.target = None;
        }
    }
    fn begin(&mut self, map: &Bindings, out: &mut Outcome) -> Option<&str> {
        self.used = true;
        let Some(id) = &self.target else {
            if !self.notified {
                out.intents.push(Intent::Unavailable(self.original.clone()));
                self.notified = true
            }
            return None;
        };
        if !self.began {
            self.began = true;
            out.intents.push(Intent::Begin(id.clone()));
            if map.reveal {
                out.intents.push(Intent::Reveal(id.clone()))
            }
        }
        Some(id)
    }
    fn finish(self, out: &mut Outcome, restore: bool) {
        if self.began
            && let Some(id) = self.target
        {
            out.intents.push(Intent::End(id))
        }
        if self.dragged && restore {
            out.intents.push(Intent::RestorePointer)
        }
    }
}

#[derive(Default)]
pub struct Engine {
    dial: Option<Dial>,
    combo: Option<(String, bool)>,
    palette: Option<(String, f64, bool)>,
    pinned: bool,
    paused: bool,
    suppress: bool,
    key_ups: BTreeSet<String>,
    mouse_ups: BTreeSet<Button>,
    left: bool,
}
impl Engine {
    pub fn engaged(&self) -> bool {
        self.dial.is_some() || self.combo.is_some() || self.palette.is_some()
    }
    pub fn active(&self) -> Option<&str> {
        self.dial.as_ref()?.target.as_deref()
    }
    pub fn paused(&self) -> bool {
        self.paused
    }
    pub fn palette_open(&self) -> bool {
        self.pinned || self.palette.is_some()
    }
    pub fn close_palette(&mut self) {
        self.pinned = false;
        self.palette = None
    }
    pub fn needs_scroll(&self) -> bool {
        self.engaged() || self.suppress
    }
    pub fn held(&self) -> Vec<Input> {
        let mut events = vec![];
        if let Some(d) = &self.dial
            && !d.used
        {
            events.push(Input::Down(d.chord.clone(), false))
        }
        if let Some((key, false)) = &self.combo {
            events.push(Input::Down(key.clone(), false))
        }
        events
    }
    pub fn cancel(&mut self) -> Outcome {
        let mut out = Outcome::default();
        out.replay(self.held());
        if let Some(d) = self.dial.take() {
            d.finish(&mut out, false)
        }
        if self.palette_open() {
            out.intents.push(Intent::ClosePalette)
        }
        *self = Self {
            paused: self.paused,
            ..Self::default()
        };
        out
    }

    pub fn handle(
        &mut self,
        map: &Bindings,
        ctx: Context,
        event: Input,
        at: f64,
        text_focused: impl FnOnce() -> bool,
    ) -> Outcome {
        let mut out = Outcome::default();
        if let Input::Down(key, repeat) = &event
            && ctx != Context::Away
            && map.pause.as_ref() == Some(key)
        {
            if !repeat {
                out = self.cancel();
                self.paused = !self.paused;
                out.intents.push(Intent::Pause(self.paused));
                self.key_ups.insert(base(key).into());
            }
            if out.decision == Decision::Pass {
                out.consume()
            }
            return out;
        }
        if ctx == Context::Away
            || (ctx == Context::Import && (self.engaged() || self.palette_open() || self.suppress))
        {
            out = self.cancel();
        }
        let pending = std::mem::take(&mut out.decision);
        if let Input::Up(key) = &event
            && self.key_ups.remove(base(key))
        {
            out.consume()
        } else if !self.paused && ctx != Context::Away {
            match &event {
                Input::Down(key, repeat) if ctx == Context::Import => {
                    if *repeat {
                        if self.key_ups.contains(base(key)) {
                            out.consume()
                        }
                    } else if let Some(i) = map.import.iter().position(|s| s.as_ref() == Some(key))
                        && !text_focused()
                    {
                        if let Some(shortcut) = &map.import_shortcuts[i] {
                            out.intents
                                .push(Intent::Action(Action::Shortcut(shortcut.clone())));
                            if map.advance && i < 2 {
                                out.intents
                                    .push(Intent::Action(Action::Shortcut("ArrowRight".into())))
                            }
                        }
                        self.key_ups.insert(base(key).into());
                        out.consume()
                    }
                }
                _ if ctx == Context::Import => {}
                Input::Down(key, repeat) => {
                    self.down(map, ctx, key, *repeat, at, text_focused, &mut out)
                }
                Input::Up(key) => self.up(map, key, at, &mut out),
                _ => self.pointer(map, ctx, &event, at, &mut out),
            }
        }
        if let Decision::Replay(mut v) = pending {
            if out.decision == Decision::Pass {
                v.push(event)
            }
            out.replay(v)
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn down(
        &mut self,
        map: &Bindings,
        ctx: Context,
        key: &str,
        repeat: bool,
        at: f64,
        focused: impl FnOnce() -> bool,
        out: &mut Outcome,
    ) {
        let code = base(key);
        if let Some(d) = &mut self.dial {
            if code == base(&d.chord) {
                out.consume();
                return;
            }
            let arrow = key.strip_prefix("Shift+").unwrap_or(key);
            if map.arrows && matches!(arrow, "ArrowLeft" | "ArrowRight") {
                d.follow(map, ctx, out);
                if let Some(id) = d.begin(map, out) {
                    map.adjust(
                        id,
                        if arrow == "ArrowLeft" { -1. } else { 1. },
                        arrow != key,
                        out,
                    )
                }
                self.key_ups.insert(code.into());
                out.consume()
            } else if !d.used {
                out.replay(vec![
                    Input::Down(d.chord.clone(), false),
                    Input::Down(key.into(), repeat),
                ]);
                self.dial = None;
            }
            return;
        }
        if let Some((held, _, used)) = &mut self.palette {
            if base(held) == code {
                out.consume()
            } else {
                *used = true
            }
            return;
        }
        if key.split('+').any(|k| k == "Combo") {
            return;
        }
        let combo = self.combo.is_some();
        if let Some((held, _)) = &self.combo
            && base(held) == code
        {
            out.consume();
            return;
        }
        let chord = if combo {
            if let Some(k) = key.strip_prefix("Shift+") {
                format!("Shift+Combo+{k}")
            } else {
                format!("Combo+{key}")
            }
        } else {
            key.to_owned()
        };
        let scope = ctx.scope();
        let reference = map.reference.as_ref() == Some(&chord);
        let action = scope.and_then(|s| map.action(s, &chord));
        let nudge = scope.and_then(|s| map.lookup(s, &chord, false));
        let dial = scope.and_then(|s| map.lookup(s, &chord, true));
        let palette =
            matches!(ctx, Context::Develop | Context::Mask) && map.palette.as_ref() == Some(&chord);
        let modifier = scope.is_some() && map.combo.as_ref() == Some(&chord);
        if combo {
            if !(reference || action.is_some() || nudge.is_some()) {
                let mut events = self.held();
                events.push(Input::Down(key.into(), repeat));
                out.replay(events);
                self.combo = None;
                return;
            }
            if let Some((_, used)) = &mut self.combo {
                *used = true
            }
        } else {
            if !(reference
                || palette
                || modifier
                || nudge.is_some()
                || dial.is_some()
                || action.is_some())
            {
                return;
            }
            if repeat && nudge.is_none() {
                if self.key_ups.contains(code) {
                    out.consume()
                }
                return;
            }
            if (!repeat && focused()) || (repeat && !self.key_ups.contains(code)) {
                return;
            }
        }
        out.consume();
        if reference {
            if !repeat {
                out.intents.push(Intent::Reference)
            }
        } else if palette {
            if !self.pinned {
                self.palette = Some((key.into(), at, false));
                out.intents.push(Intent::OpenPalette);
                return;
            }
            self.pinned = false;
            out.intents.push(Intent::ClosePalette)
        } else if modifier {
            self.combo = Some((key.into(), false));
            return;
        } else if let Some((target, direction, shift)) = nudge {
            if let Some(id) = map.resolve(target, ctx) {
                map.adjust(&id, direction.into(), shift, out)
            } else {
                out.intents.push(Intent::Unavailable(target.into()))
            }
        } else if !combo && let Some((target, _, _)) = dial {
            self.dial = Some(Dial {
                chord: key.into(),
                original: target.into(),
                target: map.resolve(target, ctx),
                tap: action,
                used: false,
                began: false,
                dragged: false,
                notified: false,
                scroll: ScrollSteps::default(),
                speed: Speed::default(),
                residual: [0.; 2],
            });
            return;
        } else if let Some(action) = action
            && !repeat
        {
            out.intents.push(Intent::Action(action))
        }
        self.key_ups.insert(code.into());
    }
    fn up(&mut self, map: &Bindings, key: &str, at: f64, out: &mut Outcome) {
        let code = base(key);
        if self.dial.as_ref().is_some_and(|d| base(&d.chord) == code) {
            let d = self.dial.take().unwrap();
            out.consume();
            if d.used {
                self.suppress = true;
                d.finish(out, map.return_pointer);
            } else if let Some(action) = d.tap {
                out.intents.push(Intent::Action(action))
            } else {
                out.replay(vec![Input::Down(d.chord, false), Input::Up(key.into())])
            }
        } else if let Some((held, start, used)) = &self.palette
            && base(held) == code
        {
            self.pinned = map.pin || (!used && at - start < 0.25);
            if !self.pinned {
                out.intents.push(Intent::ClosePalette)
            }
            self.palette = None;
            out.consume()
        } else if let Some((held, used)) = &self.combo
            && base(held) == code
        {
            if *used {
                out.consume()
            } else {
                out.replay(vec![
                    Input::Down(held.clone(), false),
                    Input::Up(key.into()),
                ])
            }
            self.combo = None;
        }
    }

    fn pointer(&mut self, map: &Bindings, ctx: Context, input: &Input, at: f64, out: &mut Outcome) {
        if let Input::Release(b) = input {
            if *b == Button::Left {
                self.left = false
            }
            if self.mouse_ups.remove(b) {
                out.consume()
            }
            return;
        }
        if let Input::Press(b, _) = input {
            if *b == Button::Left {
                self.left = true
            }
            if matches!(b, Button::Back | Button::Forward) && map.navigate && ctx.scope().is_some()
            {
                self.mouse_ups.insert(*b);
                out.intents.push(Intent::Action(Action::Command(
                    if *b == Button::Back {
                        "previousPhoto"
                    } else {
                        "nextPhoto"
                    }
                    .into(),
                )));
                out.consume();
                return;
            }
        }
        if let Input::Wheel { momentum, .. } = input {
            if *momentum {
                if self.suppress || self.dial.as_ref().is_some_and(|d| d.used) {
                    out.consume()
                }
                return;
            }
            self.suppress = false;
        }
        let Some(d) = &mut self.dial else { return };
        d.follow(map, ctx, out);
        let alternate = self.mouse_ups.contains(&Button::Right);
        match *input {
            Input::Wheel {
                amount,
                continuous,
                shift,
                ..
            } if amount.is_finite() && amount != 0. => {
                out.consume();
                d.scroll.focus(Some(0));
                let ticks = if continuous {
                    d.scroll.point(amount, map.travel)
                } else {
                    d.scroll.line(amount, map.paired)
                };
                let ticks = d
                    .speed
                    .scale(ticks, at, map.accelerate && !shift && !alternate);
                if let Some(id) = d.begin(map, out) {
                    map.adjust(
                        id,
                        if map.inverted {
                            -f64::from(ticks)
                        } else {
                            ticks.into()
                        },
                        shift || alternate,
                        out,
                    )
                }
            }
            Input::Press(b, count)
                if d.target.is_some()
                    && (matches!(b, Button::Left | Button::Right)
                        || b == Button::Middle && map.middle_reset) =>
            {
                d.used = true;
                self.mouse_ups.insert(b);
                out.consume();
                if b == Button::Middle || b == Button::Left && count >= 2 && map.double_reset {
                    out.intents.push(Intent::Reset(d.target.clone().unwrap()));
                }
            }
            Input::Move { dx, dy, shift } if self.left || !map.require_button => {
                if self.left {
                    out.consume()
                }
                if !dx.is_finite() || !dy.is_finite() || dx.abs() > 65536. || dy.abs() > 65536. {
                    return;
                }
                let grade = d
                    .target
                    .as_deref()
                    .is_some_and(|s| s.starts_with("develop/huefletch.grade"));
                if dx == 0. && (!grade || dy == 0.) {
                    return;
                }
                d.dragged = true;
                d.used = true;
                let travel = map.drag_travel.clamp(1., 30.);
                for (i, delta) in [dx, -dy].into_iter().enumerate() {
                    if !grade && i == 1 {
                        break;
                    }
                    let r = &mut d.residual[i];
                    if !grade && *r * delta < 0. {
                        *r = 0.
                    }
                    *r += delta;
                    let ticks = (*r / travel).trunc();
                    *r %= travel;
                    if ticks != 0.
                        && let Some(id) = d.begin(map, out)
                    {
                        if grade {
                            if let Some(step) = map.step(id, shift || alternate) {
                                out.intents.push(Intent::Adjust(
                                    format!("{id}/{}", ["x", "y"][i]),
                                    ticks * step,
                                ))
                            }
                        } else {
                            map.adjust(id, ticks, shift || alternate, out)
                        }
                    }
                }
            }
            _ => {}
        }
    }
}
