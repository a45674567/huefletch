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
    pub tab: usize,
    pub library: bool,
    pub shift: bool,
    pub combo: bool,
    draft: Option<(Option<usize>, Command)>,
    engine: g::Engine,
    playback: Playback,
    events: Vec<egui::Event>,
    last: String,
}
fn display(key: &str) -> String {
    key.replace("Combo+", "Tab+")
}
impl Keyboard {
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
        self.engine.cancel();
        self.events.clear();
        if self.playback.live() {
            self.last = "Stopped. Check the last edit in Lightroom.".into()
        }
        self.playback.stop()
    }
    pub fn capture(&mut self, raw: &mut RawInput) {
        self.events.clear();
        if !raw.focused
            || raw.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::WindowFocused(false)
                        | egui::Event::Key {
                            key: Key::Escape,
                            pressed: true,
                            ..
                        }
                )
            })
        {
            self.stop();
            return;
        }
        raw.events.retain(|e|{
   if matches!(e,egui::Event::Key{..}|egui::Event::MouseWheel{..}){
    self.events.push(e.clone());
   }
   !matches!(e,egui::Event::Key{key:Key::Tab,modifiers,..} if !modifiers.ctrl&&!modifiers.command&&!modifiers.alt)
  })
    }
}
impl App {
    pub fn play_keys(&mut self, ctx: &Context, focused: bool) {
        let k = &mut self.keyboard;
        if self.page != Page::Keyboard {
            k.draft = None;
            k.last.clear()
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
        let context = if k.library {
            g::Context::Library
        } else {
            g::Context::Develop
        };
        let (time, mods) = ctx.input(|i| (i.time, i.modifiers));
        for e in std::mem::take(&mut k.events) {
            let Some(input) = self.input.convert(&e, mods, time, false) else {
                continue;
            };
            let outcome = k.engine.handle(&map, context, input, time, || false);
            if matches!(e, egui::Event::MouseWheel { .. })
                && outcome.decision == g::Decision::Consume
            {
                ctx.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO)
            }
            for intent in outcome.intents {
                let ops = match intent {
                    Intent::Action(Action::Command(chord)) => {
                        let Some(c) = self
                            .profile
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
                        vec![Operation::Adjust(key, delta * self.profile.step)]
                    }
                    _ => continue,
                };
                k.last = ops
                    .iter()
                    .map(Operation::label)
                    .collect::<Vec<_>>()
                    .join("  →  ");
                if live && !k.playback.start(&mut self.panel, ops) {
                    k.last = if k.playback.live() {
                        "Busy. Additional input skipped.".into()
                    } else {
                        self.panel.note.clone()
                    };
                    return;
                }
            }
        }
    }
    pub(super) fn performance_ui(&mut self, ui: &mut Ui) {
        ui.weak("Tap a command or step key. Hold a slider key and use the wheel or Left and Right arrows.");
        ui.add_space(12.);
        let k = &mut self.keyboard;
        let scope = k.scope();
        let live = k.playback.live();
        let mut arm = false;
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (library, s) in [(false, "Develop"), (true, "Library")] {
                    if ui.selectable_label(k.library == library, s).clicked()
                        && k.library != library
                    {
                        k.stop();
                        k.library = library;
                        k.last.clear()
                    }
                }
                ui.separator();
                if live {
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
            ui.label(if k.library {
                "Live keys can change every selected photo in Library."
            } else {
                "Live keys affect the current Lightroom selection, including resets."
            });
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
        caption(ui, "TAP   /   COMMANDS");
        let mut count = 0;
        for c in self.profile.commands.iter().filter(|c| c.includes(scope)) {
            count += 1;
            ui.horizontal_wrapped(|ui| {
                ui.strong(display(&c.chord));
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
                            RichText::new(format!("  {}   {}  ", display(chord), key_label(id)))
                                .background_color(ui.visuals().extreme_bg_color),
                        )
                        .extend(),
                    );
                }
            });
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
                            for v in "ABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890[]".chars() {
                                ui.selectable_value(&mut key, v, v.to_string());
                            }
                        });
                    let mut combo = c.chord.contains("Combo+");
                    let mut shift = c.chord.starts_with("Shift+");
                    ui.checkbox(&mut combo, "Tab combo");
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
            });
            if apply {
                let mut next = self.profile.clone();
                if let Some(i) = index {
                    let Some(old) = next.commands.get_mut(*i) else {
                        k.draft = None;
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
                        ui.colored_label(accent(ui), display(&c.chord));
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
