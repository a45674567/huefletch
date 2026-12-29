use super::*;
use huefletch::{
    commands::{self, Command, Operation, Step},
    gestures::{self as g, Action, Intent},
    panel::Playback,
};
pub fn key_label(id: &str) -> &str {
    commands::parameter(id).map_or(id, |p| &p.label)
}
#[derive(Default)]
pub struct Keyboard {
    #[cfg(any(target_os = "macos", windows))]
    native: Option<native::Player>,
    #[cfg(any(target_os = "macos", windows))]
    culling: Option<native::Import>,

    pub tab: usize,
    pub workspace: usize,
    pub library: bool,
    pub shift: bool,
    pub combo: bool,
    draft: Option<(Option<usize>, Command)>,
    engine: g::Engine,
    pointer: editor_input::EditorInput,
    playback: Playback,
    events: Vec<egui::Event>,
    last: String,
    pub reference: bool,
    pub import: bool,
    pub palette_step: usize,
    pub filter: String,
    pub classic_scope: usize,
    pub search_classic: String,
    pub config: Option<huefletch::shortcuts::Shortcuts>,
    captured: [bool; 3],
}
impl Keyboard {
    pub fn playing(&self) -> bool {
        self.playback.live()
    }

    pub fn chord(&self, c: char) -> String {
        format!(
            "{}{}{c}",
            if self.shift { "Shift+" } else { "" },
            if self.combo { "Combo+" } else { "" }
        )
    }
    fn scope(&self) -> &'static str {
        if self.library { "library" } else { "develop" }
    }
    fn space(&self) -> Space {
        if self.library {
            Space::Library
        } else {
            Space::Develop
        }
    }
    pub fn stop(&mut self) {
        #[cfg(any(target_os = "macos", windows))]
        {
            self.native = None;
            self.culling = None;
        }
        self.engine = Default::default();
        self.pointer.clear();
        self.reference = false;
        self.captured = [false; 3];
        self.events.clear();
        if self.playback.live() {
            self.last = "Stopped. Check the last edit in Lightroom.".into()
        }
        self.playback.stop()
    }
    pub fn capture(&mut self, raw: &mut RawInput, profile: &Profile) {
        self.events.clear();
        #[cfg(any(target_os = "macos", windows))]
        if self.native.is_some() || self.culling.is_some() {
            return;
        }
        if !raw.focused
            || raw.events.iter().any(|e| {
                matches!(e, egui::Event::WindowFocused(false))
                    || matches!(
                        e,
                        egui::Event::Key {
                                key: Key::Escape, pressed: true, modifiers, .. } if !modifiers.ctrl
                    )
            })
        {
            self.stop();
            return;
        }
        let map = profile.performance(self.scope());
        let mut held = self.engine.active().is_some();
        raw.events.retain(|e| {
            if !matches!(
                e,
                egui::Event::Key { .. }
                    | egui::Event::MouseWheel { .. }
                    | egui::Event::PointerMoved(_)
                    | egui::Event::PointerButton { .. }
            ) {
                return true;
            }
            self.events.push(e.clone());
            match e {
                egui::Event::Key {
                    key,
                    physical_key,
                    pressed,
                    modifiers,
                    ..
                } if !modifiers.ctrl && !modifiers.alt && !modifiers.command => {
                    let k = physical_key.unwrap_or(*key);
                    if map.slots.values().any(|s| {
                        s.dial
                            .as_deref()
                            .is_some_and(|d| d.trim_start_matches("Shift+") == k.symbol_or_name())
                    }) {
                        held = *pressed
                    }
                    k != Key::Tab
                }
                egui::Event::PointerButton {
                    button, pressed, ..
                } if (*button as usize) < 3 => {
                    let flag = &mut self.captured[*button as usize];
                    if *pressed {
                        *flag = held && !self.import && !self.engine.paused()
                    }
                    let take = *flag;
                    if !pressed {
                        *flag = false
                    }
                    !take
                }
                _ => true,
            }
        })
    }
}
impl App {
    pub fn play_keys(&mut self, ctx: &Context, focused: bool) {
        let k = &mut self.keyboard;
        if self.page != Page::Keyboard {
            k.draft = None;
            k.config = None;
            k.last.clear()
        }
        #[cfg(any(target_os = "macos", windows))]
        if let Some(session) = k.culling.as_mut() {
            if self.page != Page::Keyboard
                || k.tab != 2
                || !self.panel.online
                || !k.import
                || ctx.input(|i| i.key_pressed(Key::Escape))
            {
                k.stop();
                return;
            }
            match session.poll(&self.profile) {
                Ok(Some(msg)) => k.last = msg.to_owned(),
                Ok(None) => {}
                Err(e) => {
                    k.stop();
                    k.last = e;
                }
            }
            return;
        }
        #[cfg(any(target_os = "macos", windows))]
        if self.page == Page::Keyboard
            && k.tab == 2
            && let Some(player) = k.native.as_mut()
        {
            if ctx.input(|i| i.key_pressed(Key::Escape)) || !k.playback.live() {
                k.stop();
                return;
            }
            match player.poll(&self.profile, k.playback.running()) {
                Err(reason) => {
                    k.stop();
                    k.last = reason;
                }
                Ok(intents) => {
                    k.playback.tick(&mut self.panel, Instant::now());
                    if !k.playback.live() {
                        k.stop();
                        k.last = self.panel.note.clone();
                    } else if !intents.is_empty() {
                        k.consume(intents, &self.profile, &mut self.panel);
                    }
                }
            }
            return;
        }
        if k.reference
            && self.page == Page::Keyboard
            && k.tab == 2
            && focused
            && ctx.wants_keyboard_input()
        {
            k.playback.stop();
            k.engine.cancel();
            k.events.clear();
            return;
        }
        if self.page != Page::Keyboard || k.tab != 2 || !focused || ctx.wants_keyboard_input() {
            k.stop();
            return;
        }
        let live = k.playback.live();
        k.playback.tick(&mut self.panel, Instant::now());
        if live && !k.playback.live() {
            k.stop();
            k.last = format!("Stopped. {}", self.panel.note);
            return;
        }
        if k.events.is_empty() {
            return;
        }
        let scope = k.scope();
        let map = self.profile.performance(scope);
        let context = if k.import {
            g::Context::Import
        } else if k.library {
            g::Context::Library
        } else {
            g::Context::Develop
        };
        let (time, mods) = ctx.input(|i| (i.time, i.modifiers));
        for e in std::mem::take(&mut k.events) {
            let input = match &e {
                egui::Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } if modifiers.ctrl && !modifiers.alt && !modifiers.shift => {
                    Some(g::Input::Down("Ctrl+Escape".into(), *repeat))
                }
                _ => k
                    .pointer
                    .convert(&e, mods, time, true, k.engine.active().is_some()),
            };
            let Some(input) = input else {
                continue;
            };
            let outcome = k.engine.handle(&map, context, input, time, || false);
            if matches!(e, egui::Event::MouseWheel { .. })
                && outcome.decision == g::Decision::Consume
            {
                ctx.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO)
            }
            k.consume(outcome.intents, &self.profile, &mut self.panel);
            if live && !k.playback.live() {
                return;
            }
        }
    }
}
impl Keyboard {
    fn consume(&mut self, intents: Vec<Intent>, profile: &Profile, panel: &mut Panel) {
        let k = self;
        let scope = k.scope();
        let live = k.playback.live();
        let mut reveal = None;
        for intent in intents {
            let mut ops = match intent {
                Intent::Reveal(id) if !k.library => {
                    reveal = id
                        .strip_prefix("develop/")
                        .map(|key| Operation::Action(Step::new("revealPanel", Some(key))));
                    continue;
                }
                Intent::Pause(v) => {
                    k.playback.stop();
                    k.reference = false;
                    k.last = if v {
                        "Paused".into()
                    } else {
                        "Resumed in practice".into()
                    };
                    return;
                }
                Intent::Reference => {
                    k.reference = !k.reference;
                    k.playback.stop();
                    return;
                }
                Intent::Action(Action::Shortcut(key)) if k.import => {
                    if key == "ArrowRight" {
                        k.last.push_str("  →  Next photo")
                    } else {
                        k.last = match key.as_str() {
                            "P" => "Include",
                            "X" => "Exclude",
                            _ => "Toggle",
                        }
                        .into()
                    }
                    continue;
                }
                Intent::Reset(id) if !k.library => vec![Operation::Reset(id)],
                Intent::Action(Action::Command(ref name))
                    if matches!(name.as_str(), "previousPhoto" | "nextPhoto") =>
                {
                    vec![Operation::Action(Step::new(name, None))]
                }
                Intent::Action(Action::Command(chord)) => {
                    let Some(c) = profile
                        .commands
                        .iter()
                        .find(|c| c.includes(scope) && c.chord == chord)
                    else {
                        continue;
                    };
                    c.steps
                        .iter()
                        .cloned()
                        .map(Operation::Action)
                        .collect::<Vec<_>>()
                }
                Intent::Adjust(key, delta) => {
                    vec![Operation::Adjust(key, delta * profile.step)]
                }
                _ => continue,
            };
            if let Some(panel) = reveal.take() {
                ops.insert(0, panel);
            }
            k.last = ops
                .iter()
                .map(Operation::label)
                .collect::<Vec<_>>()
                .join("  →  ");
            if live && !k.reference && !k.import && !k.playback.start(panel, ops) {
                k.last = if k.playback.live() {
                    "Busy. Additional input skipped.".into()
                } else {
                    panel.note.clone()
                };
                return;
            }
        }
    }
}
impl App {
    pub(super) fn performance_ui(&mut self, ui: &mut Ui) {
        ui.weak("Tap a command or step key. Hold a slider key and use the wheel or Left and Right arrows.");
        ui.add_space(12.);
        let k = &mut self.keyboard;
        let scope = k.scope();
        let live = k.playback.live();
        let mut arm = false;
        #[cfg(any(target_os = "macos", windows))]
        let mut external = false;
        #[cfg(any(target_os = "macos", windows))]
        let mut cull = false;
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (library, s) in [(false, "Develop"), (true, "Library")] {
                    if ui
                        .selectable_label(!k.import && k.library == library, s)
                        .clicked()
                        && (k.import || k.library != library)
                    {
                        k.stop();
                        k.import = false;
                        k.library = library;
                        k.last.clear()
                    }
                }
                if ui.selectable_label(k.import, "Import practice").clicked() && !k.import {
                    k.stop();
                    k.import = true;
                    k.last.clear()
                }
                ui.separator();
                if k.engine.paused() {
                    if ui.button("Resume practice").clicked() {
                        k.stop()
                    }
                } else if k.import {
                    #[cfg(not(any(target_os = "macos", windows)))]
                    ui.weak("Rehearsal only");
                    #[cfg(any(target_os = "macos", windows))]
                    if let Some(mode) = &k.culling {
                        ui.strong(if mode.active() {
                            "Import active"
                        } else {
                            "Waiting for Import"
                        });
                        if ui.button("Stop").clicked() {
                            k.stop()
                        }
                    } else {
                        cull = ui
                            .add_enabled(
                                self.panel.online && !self.safe_mode && !self.panel.busy(),
                                Button::new("Arm Import in Classic"),
                            )
                            .clicked();
                    }
                } else if live {
                    ui.colored_label(SWATCHES[0], "●  LIVE");
                    if ui.button("Stop  ·  Esc").clicked() {
                        k.stop()
                    }
                } else {
                    ui.strong("Practice");
                    arm = ui
                        .add_enabled(
                            self.panel.online
                                && self.panel.space == k.space()
                                && !self.panel.busy(),
                            Button::new("Enable live keys"),
                        )
                        .clicked();
                }
            });
            ui.add_space(6.);
            ui.label(if k.import {
                if cfg!(any(target_os="macos",windows)){
                    "Practice here. Experimental live mode requires English Classic, a US keyboard and an open Import grid. Check the first selection before continuing."
                }else{"Try Include, Exclude and Toggle here. No keys are sent to Lightroom."}
            } else if k.library {
                "Live keys can change every selected photo in Library."
            } else {
                "Live keys affect the current Lightroom selection, including resets."
            });
            #[cfg(any(target_os = "macos", windows))]
            if !k.import && !self.safe_mode {
                if let Some(n) = &k.native {
                    ui.strong(if n.attached() {
                        "Classic keys active. Escape stops playback."
                    } else {
                        "Switch to the Classic photo canvas within 12 seconds."
                    });
                } else if !live && !k.engine.paused() {
                    external = ui
                        .add_enabled(
                            self.panel.online
                                && self.panel.space == k.space()
                                && !self.panel.busy(),
                            Button::new("Use keymap in Classic"),
                        )
                        .clicked();
                    ui.weak("Experimental. Commands and macros affect the current selection. Click or change focus to stop.");
                }
            }
            ui.weak("Connect and match the Classic workspace to enable. Escape or leaving this page stops future steps.");
            ui.separator();
            caption(
                ui,
                if live {
                    "LAST INPUT"
                } else {
                    "PREVIEW   /   NO REQUESTS SENT"
                },
            );
            ui.label(
                RichText::new(if k.last.is_empty() {
                    "Press an assigned key…"
                } else {
                    &k.last
                })
                .size(17.)
                .color(accent(ui)),
            );
            if let Some(key) = k.engine.active() {
                ui.label(format!("Holding {key}"));
            }
            if live {
                ui.label(&self.panel.note);
            }
        });
        if k.import {
            for (title, key) in ["Include", "Exclude", "Toggle"]
                .iter()
                .zip(&self.profile.shortcuts.import)
            {
                ui.label(format!("{title}    {}", self.profile.shortcuts.label(key)));
            }
            return;
        }
        if k.engine.palette_open() {
            card(ui, |ui| {
                ui.strong("Palette");
                if self.profile.shortcuts.favorites.is_empty() {
                    ui.weak("Add tools and presets under System keys.");
                }
                for f in &self.profile.shortcuts.favorites {
                    if ui
                        .add_enabled(!k.playback.running(), Button::new(&f.title))
                        .on_hover_text(f.action.label())
                        .clicked()
                    {
                        k.last = f.action.label();
                        if live {
                            k.playback
                                .start(&mut self.panel, vec![Operation::Action(f.action.clone())]);
                        }
                        if !self.profile.shortcuts.pin {
                            k.engine.close_palette()
                        }
                    }
                }
                if ui.small_button("Close palette").clicked() {
                    k.engine.close_palette()
                }
            });
        }
        let sys = &self.profile.shortcuts;
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(format!("Reference   {}", sys.label(&sys.reference)))
                .clicked()
            {
                k.stop();
                k.reference = true;
            }
            if !k.library {
                ui.label(format!("Palette   {}", sys.label(&sys.palette)));
            }
            ui.label(format!("Pause   {}", sys.label(&sys.pause)));
        });
        caption(ui, "TAP   /   COMMANDS");
        let mut count = 0;
        for c in self.profile.commands.iter().filter(|c| c.includes(scope)) {
            count += 1;
            ui.horizontal_wrapped(|ui| {
                ui.strong(self.profile.shortcuts.label(&c.chord));
                ui.label(&c.title);
                ui.weak(c.description());
            });
        }
        if count == 0 {
            ui.weak("Add a command under Commands.");
        }
        for kind in Binding::ALL {
            let values: Vec<_> = self
                .profile
                .keymap(kind)
                .iter()
                .filter(|(id, _)| commands::scope_of(id) == scope)
                .collect();
            if values.is_empty() {
                continue;
            }
            caption(ui, &kind.label().to_uppercase());
            ui.horizontal_wrapped(|ui| {
                for (id, chord) in values {
                    ui.add(
                        Label::new(
                            RichText::new(format!(
                                "  {}   {}  ",
                                self.profile.shortcuts.label(chord),
                                key_label(id)
                            ))
                            .background_color(ui.visuals().extreme_bg_color),
                        )
                        .extend(),
                    );
                }
            });
        }
        #[cfg(any(target_os = "macos", windows))]
        if cull {
            self.unlink();
            let k = &mut self.keyboard;
            match native::Import::arm(&self.profile) {
                Ok(mode) => {
                    k.last = "Switch to the Classic Import grid within 12 seconds.".into();
                    k.culling = Some(mode);
                }
                Err(e) => k.last = e,
            }
        }
        #[cfg(any(target_os = "macos", windows))]
        if external {
            self.unlink();
            let k = &mut self.keyboard;
            match native::Player::new(k.library) {
                Ok(n) => {
                    k.playback.arm(&mut self.panel, k.space());
                    if k.playback.live() {
                        k.native = Some(n);
                        k.last.clear()
                    }
                }
                Err(err) => k.last = err,
            }
        }
        if arm {
            self.unlink();
            let k = &mut self.keyboard;
            k.last.clear();
            k.playback.arm(&mut self.panel, k.space());
        }
    }
    pub(super) fn command_editor(&mut self, ui: &mut Ui) {
        ui.weak("Commands run in Play keys. A tap can share a slider’s hold key. Each delay follows an accepted step.");
        ui.add_space(10.);
        let k = &mut self.keyboard;
        let mut save = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(k.draft.is_none(), Button::new("+ New command"))
                .clicked()
            {
                k.draft = Some((
                    None,
                    Command {
                        scope: k.scope().into(),
                        chord: "Combo+G".into(),
                        title: "Grid".into(),
                        steps: vec![Step::new("viewGrid", None)],
                    },
                ));
            }
            save = ui
                .add_enabled_ui(k.draft.is_none(), |ui| {
                    primary(ui, "Save profile").clicked()
                })
                .inner;
        });
        if let Some((index, c)) = &mut k.draft {
            let mut apply = false;
            let mut cancel = false;
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut c.title)
                            .desired_width(200.)
                            .char_limit(80)
                            .hint_text("Display name"),
                    );
                    for (s, l) in [
                        ("develop", "Develop"),
                        ("library", "Library"),
                        ("any", "Both"),
                    ] {
                        ui.selectable_value(&mut c.scope, s.into(), l);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Tap");
                    let mut key = c.chord.chars().last().unwrap_or('A');
                    ComboBox::from_id_salt("command-chord")
                        .selected_text(key.to_string())
                        .show_ui(ui, |ui| {
                            for v in PHYSICAL_KEYS.chars() {
                                ui.selectable_value(&mut key, v, v.to_string());
                            }
                        });
                    let mut combo = c.chord.contains("Combo+");
                    let mut shift = c.chord.starts_with("Shift+");
                    ui.checkbox(
                        &mut combo,
                        format!(
                            "{} combo",
                            self.profile.shortcuts.label(&self.profile.shortcuts.combo)
                        ),
                    );
                    ui.checkbox(&mut shift, "Shift");
                    c.chord = format!(
                        "{}{}{key}",
                        if shift { "Shift+" } else { "" },
                        if combo { "Combo+" } else { "" }
                    );
                });
                let options = commands::choices();
                let mut remove = None;
                let mut earlier = None;
                for (i, s) in c.steps.iter_mut().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{}.", i + 1));
                        let mut current = s.clone();
                        current.delay = 0.;
                        ComboBox::from_id_salt(("macro", i))
                            .width(240.)
                            .selected_text(current.label())
                            .show_ui(ui, |ui| {
                                for option in &options {
                                    if ui
                                        .selectable_label(*option == current, option.label())
                                        .clicked()
                                    {
                                        *s = Step {
                                            delay: s.delay,
                                            ..option.clone()
                                        }
                                    }
                                }
                            });
                        ui.label("Delay");
                        ui.add(
                            DragValue::new(&mut s.delay)
                                .range(0.0..=10.)
                                .speed(0.05)
                                .suffix(" s"),
                        );
                        if i > 0 && ui.button("Up").clicked() {
                            earlier = Some(i)
                        }
                        if ui.button("Remove").clicked() {
                            remove = Some(i)
                        }
                    });
                }
                if let Some(i) = earlier {
                    c.steps.swap(i, i - 1)
                }
                if let Some(i) = remove {
                    c.steps.remove(i);
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(c.steps.len() < 50, Button::new("+ Add step"))
                        .clicked()
                    {
                        c.steps.push(Step::new("nextPhoto", None))
                    }
                    apply = primary(ui, "Apply").clicked();
                    cancel = ui.button("Cancel").clicked()
                });
                for scope in ["develop", "library"] {
                    if c.includes(scope)
                        && let Some(a) = self
                            .profile
                            .shortcuts
                            .classic
                            .collision(scope, &c.chord, None)
                    {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            format!("Classic uses {} in {scope} for {a}.", c.chord),
                        );
                    }
                }
            });
            if apply {
                let mut next = self.profile.clone();
                if let Some(i) = index {
                    let Some(old) = next.commands.get_mut(*i) else {
                        k.draft = None;
                        k.config = None;
                        return;
                    };
                    *old = c.clone()
                } else {
                    next.commands.push(c.clone())
                }
                if next.valid() {
                    self.profile = next;
                    cancel = true;
                    self.info = "Command updated. Save profile to keep changes.".into()
                } else {
                    self.info =
                        "Check the title, steps and key conflicts. Use up to 200 steps per profile."
                            .into()
                }
            }
            if cancel {
                k.draft = None
            }
        } else {
            let mut remove = None;
            for (i, c) in self.profile.commands.iter().enumerate() {
                card(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(accent(ui), self.profile.shortcuts.label(&c.chord));
                        ui.strong(&c.title);
                        ui.weak(&c.scope);
                        if ui.button("Edit").clicked() {
                            k.draft = Some((Some(i), c.clone()))
                        }
                        if ui.button("Remove").clicked() {
                            remove = Some(i)
                        }
                    });
                    ui.label(c.description());
                })
            }
            if let Some(i) = remove {
                self.profile.commands.remove(i);
            }
        }
        if save {
            self.save()
        }
    }
}
