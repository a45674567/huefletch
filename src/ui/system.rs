use super::*;
use huefletch::{
    commands::{self, Step},
    shortcuts::Favorite,
};

fn choice(ui: &mut Ui, id: &str, key: &mut String, reference: bool) {
    ui.label(id);
    ComboBox::from_id_salt(id)
        .selected_text(if key.is_empty() { "Off" } else { key.as_str() })
        .width(135.)
        .show_ui(ui, |ui| {
            ui.selectable_value(key, String::new(), "Off");
            if id == "Pause" {
                ui.selectable_value(key, "Ctrl+Escape".into(), "Ctrl+Escape");
            }
            for shift in ["", "Shift+"] {
                for v in [
                    "Tab", "Grave", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10",
                    "F11", "F12",
                ] {
                    let name = format!("{shift}{v}");
                    ui.selectable_value(key, name.clone(), name);
                }
                for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890[]".chars() {
                    let name = format!("{shift}{c}");
                    ui.selectable_value(key, name.clone(), name);
                    if reference {
                        let name = format!("{shift}Combo+{c}");
                        ui.selectable_value(key, name.clone(), name);
                    }
                }
            }
        });
    ui.end_row();
}
impl App {
    pub(super) fn system_keys(&mut self, ui: &mut Ui) {
        let k = &mut self.keyboard;
        let s = k
            .config
            .get_or_insert_with(|| self.profile.shortcuts.clone());
        ui.weak("System shortcuts work in Play keys. Try the Import mappings in Import practice.");
        let mut apply = false;
        ui.horizontal_wrapped(|ui| {
            apply = primary(ui, "Apply and save").clicked();
            if ui.button("Discard changes").clicked() {
                *s = self.profile.shortcuts.clone()
            }
            if ui.button("Defaults").clicked() {
                *s = Default::default()
            }
        });
        if !s.valid() || s.conflict(&self.profile) {
            ui.colored_label(ui.visuals().warn_fg_color,"Choose distinct system keys. Check slider, command and Import assignments for conflicts.");
            apply = false;
        }
        ui.columns(2, |cols| {
            card(&mut cols[0], |ui| {
                caption(ui, "PLAY KEYS");
                Grid::new("system-roles").show(ui, |ui| {
                    choice(ui, "Combo", &mut s.combo, false);
                    choice(ui, "Palette", &mut s.palette, false);
                    choice(ui, "Reference", &mut s.reference, true);
                    choice(ui, "Pause", &mut s.pause, false);
                });
            });
            card(&mut cols[1], |ui| {
                caption(ui, "IMPORT PRACTICE");
                Grid::new("import-roles").show(ui, |ui| {
                    for (name, key) in ["Include", "Exclude", "Toggle"]
                        .into_iter()
                        .zip(&mut s.import)
                    {
                        choice(ui, name, key, false)
                    }
                });
                ui.checkbox(&mut s.advance, "Advance after Include or Exclude");
            });
        });
        card(ui, |ui| {
            caption(ui, "INPUT AND FEEDBACK");
            ui.columns(2, |cols| {
                let ui = &mut cols[0];
                ui.checkbox(&mut s.require_button, "Require a button press to drag");
                ui.checkbox(&mut s.arrows, "Adjust held sliders with arrow keys");
                ui.checkbox(&mut s.double_reset, "Double-click to reset");
                ui.checkbox(&mut s.middle_reset, "Middle-click to reset");
                ui.checkbox(&mut s.follow_mask, "Inherit Develop keys for mask sliders");
                let ui = &mut cols[1];
                ui.checkbox(&mut s.navigate, "Mouse back and forward change photos");
                ui.checkbox(&mut s.reveal, "Reveal Develop panels in Play keys");
                ui.checkbox(&mut s.hud, "Show slider readout");
                ui.add_enabled(
                    s.hud,
                    Slider::new(&mut s.hud_scale, 0.75..=2.)
                        .text("Readout size")
                        .step_by(0.05),
                );
            });
        });
        card(ui, |ui| {
            caption(ui, "DEVELOP PALETTE");
            ui.checkbox(&mut s.pin, "Keep open after choosing a favorite");
            let mut choices: Vec<_> = self
                .studio
                .book
                .pins
                .iter()
                .map(|p| Favorite {
                    title: p.name.clone(),
                    action: Step::new("applyPreset", Some(&p.id)),
                })
                .filter(Favorite::valid)
                .collect();
            choices.extend(commands::choices().into_iter().map(|action| Favorite {
                title: action.label(),
                action,
            }));
            k.palette_step = k.palette_step.min(choices.len().saturating_sub(1));
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("add-action")
                    .width(250.)
                    .selected_text(&choices[k.palette_step].title)
                    .show_ui(ui, |ui| {
                        for (i, f) in choices.iter().enumerate() {
                            ui.selectable_value(&mut k.palette_step, i, &f.title);
                        }
                    });
                if ui
                    .add_enabled(
                        s.favorites.len() < 100 && !s.favorites.contains(&choices[k.palette_step]),
                        Button::new("Add favorite"),
                    )
                    .clicked()
                {
                    s.favorites.push(choices[k.palette_step].clone())
                }
            });
            let mut change = None;
            for (i, f) in s.favorites.iter_mut().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut f.title)
                            .desired_width(165.)
                            .char_limit(100),
                    );
                    ui.weak(f.action.label());
                    if ui.add_enabled(i > 0, Button::new("Up")).clicked() {
                        change = Some((i, true))
                    }
                    if ui.button("Remove").clicked() {
                        change = Some((i, false))
                    }
                });
            }
            if let Some((i, up)) = change {
                if up {
                    s.favorites.swap(i, i - 1)
                } else {
                    s.favorites.remove(i);
                }
            }
        });
        if apply && s.valid() && !s.conflict(&self.profile) {
            let edited = s.clone();
            self.unlink();
            self.profile.shortcuts = edited;
            self.save();
        }
    }
    pub(super) fn key_reference(&mut self, ctx: &Context) {
        if !self.keyboard.reference {
            return;
        }
        let k = &mut self.keyboard;
        let mut open = true;
        let scope = if k.library { "library" } else { "develop" };
        let s = &self.profile.shortcuts;
        egui::Window::new("Key reference")
            .open(&mut open)
            .default_width(440.)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(if k.library { "Library" } else { "Develop" });
                    ui.label("Filter");
                    ui.text_edit_singleline(&mut k.filter);
                });
                let query = k.filter.to_lowercase();
                let mut entries = vec![];
                for cmd in self.profile.commands.iter().filter(|c| c.includes(scope)) {
                    entries.push((s.label(&cmd.chord), "Tap", cmd.title.clone()))
                }
                for kind in Binding::ALL {
                    for (id, key) in self.profile.keymap(kind) {
                        if commands::scope_of(id) == scope {
                            entries.push((
                                s.label(key),
                                kind.label(),
                                keyboard::key_label(id).into(),
                            ))
                        }
                    }
                }
                entries.sort();
                ScrollArea::vertical().max_height(360.).show(ui, |ui| {
                    Grid::new("reference-rows").striped(true).show(ui, |ui| {
                        for (key, kind, title) in entries {
                            if format!("{key} {kind} {title}")
                                .to_lowercase()
                                .contains(&query)
                            {
                                ui.strong(key);
                                ui.weak(kind);
                                ui.label(title);
                                ui.end_row();
                            }
                        }
                    });
                });
            });
        k.reference = open;
    }
}

impl App {
    pub(super) fn workspace_editor(&mut self, ui: &mut Ui) {
        ui.weak("Function keys apply while the matching editing panel has focus. Hold Shift for a second set.");
        ui.horizontal_wrapped(|ui| {
            for (i, space) in menus::SPACES.into_iter().enumerate() {
                ui.selectable_value(&mut self.keyboard.workspace, i, space.name());
            }
        });
        let space = menus::SPACES[self.keyboard.workspace];
        let mut keys = self
            .profile
            .workspace_keys
            .get(space.name())
            .cloned()
            .unwrap_or_default();
        let mut save = false;
        ui.horizontal(|ui| {
            save = primary(ui, "Save profile").clicked();
            if ui.button("Clear workspace keys").clicked() {
                keys.clear();
            }
            ui.weak(format!("{} assigned", keys.len()));
        });
        card(ui, |ui| {
            Grid::new(("workspace-shortcuts", space.name()))
                .striped(true)
                .show(ui, |ui| {
                    for (title, cmd) in menus::workspace_actions(space) {
                        ui.label(title);
                        let mut value = keys.get(cmd).cloned().unwrap_or_default();
                        let old = value.clone();
                        ComboBox::from_id_salt((space.name(), cmd))
                            .selected_text(if value.is_empty() {
                                "Unassigned"
                            } else {
                                &value
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut value, String::new(), "Unassigned");
                                for key in menus::function_keys() {
                                    let active = keys.iter().any(|(c, k)| k == &key && c != cmd);
                                    ui.add_enabled_ui(!active, |ui| {
                                        ui.selectable_value(&mut value, key.clone(), key);
                                    });
                                }
                            });
                        if value != old {
                            if value.is_empty() {
                                keys.remove(cmd);
                            } else {
                                keys.insert(cmd.into(), value);
                            }
                        }
                        ui.end_row();
                    }
                });
        });
        self.profile
            .workspace_keys
            .insert(space.name().into(), keys);
        if save {
            self.save()
        }
    }
}
