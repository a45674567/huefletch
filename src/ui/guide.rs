use super::*;
use huefletch::{classic::LANGUAGES, commands};

impl App {
    pub(super) fn guide(&mut self, ui: &mut Ui) {
        ui.heading("Get started");
        ui.weak(
            "Opening this guide stops linked controls. You can return here from any workspace.",
        );
        let offline = self.offline();
        let key = self
            .profile
            .keys
            .get("Exposure")
            .map(|k| self.profile.shortcuts.label(k));
        card(ui, |ui| {
            caption(ui, "01   /   PRACTICE");
            ui.strong("Change exposure");
            if !offline {
                ui.label("Disconnect from Classic before practising on local values.");
                if ui.button("Disconnect").clicked() {
                    self.disconnect("Local practice is ready.")
                }
            } else {
                ui.label(key.map_or_else(||"In Light, select Exposure and adjust it with Left and Right.".into(),|k|format!("In Light, hold {k} and scroll over the editor. Hold Shift to switch step size.")));
                ui.label("Use Float panel for a separate window or the arrow beside a slider to detach just that row.");
                ui.horizontal_wrapped(|ui| {
                    if primary(ui, "Open Light").clicked() {
                        self.choose(0);
                    }
                    if ui.button("Export local settings").clicked() {
                        self.page = Page::Export;
                    }
                });
            }
        });
        card(ui, |ui| {
            caption(ui, "02   /   CONTROLS");
            ui.strong("Set up your keyboard or MIDI controller");
            ui.label("Assign a key to hold or tap. Try it in Play keys. Check Classic for shortcuts that a new assignment could replace.");
            ui.horizontal_wrapped(|ui| {
                for (tab, name) in [
                    (0, "Assign keys"),
                    (2, "Play keys"),
                    (5, "Classic shortcuts"),
                ] {
                    if ui.button(name).clicked() {
                        self.keyboard.config = None;
                        self.keyboard.tab = tab;
                        self.page = Page::Keyboard;
                    }
                }
                if ui.button("Controllers").clicked() {
                    self.page = Page::Devices;
                }
            });
        });
        card(ui, |ui| {
            caption(ui, "03   /   LIVE EDITING");
            ui.strong("Connect to Lightroom Classic");
            if cfg!(target_os = "linux") {
                ui.label("Install the adapter in Classic on a Mac or Windows PC. Forward both local ports over SSH. Select a private copy of the host token in Settings.");
            } else {
                ui.label("Extract the matching adapter archive. Quit Classic, install the LightroomAdapter folder from Settings, then reopen Classic and check Plug-in Manager.");
            }
            ui.label("Use a test catalog. Choose one photo in Develop, connect, open Light and link the selection. Try one small adjustment and check History.");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Settings").clicked() {
                    self.page = Page::Settings;
                }
                if ui.button("Diagnostics").clicked() {
                    self.page = Page::Health;
                }
                ui.weak(if self.panel.online {
                    "Connected"
                } else if offline {
                    "Disconnected"
                } else {
                    "Connecting…"
                });
            });
        });
    }

    pub(super) fn classic_keys(&mut self, ui: &mut Ui) {
        let k = &mut self.keyboard;
        let d = &mut self.profile.shortcuts.classic;
        let mut save = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Classic host");
            ui.selectable_value(&mut d.mac, true, "Mac");
            ui.selectable_value(&mut d.mac, false, "Windows");
            ui.separator();
            ui.label("Language");
            ComboBox::from_id_salt("interface-language")
                .selected_text(
                    LANGUAGES
                        .iter()
                        .find(|(id, _)| *id == d.language)
                        .map_or("English", |(_, title)| *title),
                )
                .show_ui(ui, |ui| {
                    for (code, title) in LANGUAGES {
                        ui.selectable_value(&mut d.language, code.to_owned(), title);
                    }
                });
            save = primary(ui, "Save profile").clicked();
        });
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Develop", "Library", "Import"].into_iter().enumerate() {
                ui.selectable_value(&mut k.classic_scope, i, name);
            }
            ui.separator();
            ui.add(
                TextEdit::singleline(&mut k.search_classic)
                    .hint_text("Find an action or key")
                    .char_limit(100),
            );
            if ui.button("Clear").clicked() {
                k.search_classic.clear();
            }
        });
        let scope = ["develop", "library", "import"][k.classic_scope];
        ui.weak(if scope=="import" {"Community-reported defaults. Verify keys on your own layout before enabling live input."}else{"US keyboard defaults. A highlighted row shares a key with a Huefletch tap. Check your layout in Classic."});
        let query = k.search_classic.trim().to_lowercase();
        let d = &self.profile.shortcuts.classic;
        let mut assigned = std::collections::BTreeMap::new();
        if scope == "import" {
            for (role, key) in ["include", "exclude", "toggle"]
                .into_iter()
                .zip(&self.profile.shortcuts.import)
            {
                if d.collision(scope, key, Some(role)).is_some() {
                    assigned.insert(key.as_str(), role);
                }
            }
        } else {
            for cmd in self.profile.commands.iter().filter(|c| c.includes(scope)) {
                if d.collision(scope, &cmd.chord, None).is_some() {
                    assigned.insert(cmd.chord.as_str(), cmd.title.as_str());
                }
            }
            for mode in [Binding::Decrease, Binding::Increase] {
                for (id, key) in self.profile.keymap(mode) {
                    if commands::scope_of(id) == scope && d.collision(scope, key, None).is_some() {
                        assigned.insert(key.as_str(), keyboard::key_label(id));
                    }
                }
            }
        }
        let mut rows: Vec<_> = d
            .rows(scope)
            .filter_map(|(key, title, _)| {
                let label = d.label(key);
                let owner = assigned.get(key).copied();
                (query.is_empty()
                    || format!("{label} {title} {}", owner.unwrap_or(""))
                        .to_lowercase()
                        .contains(&query))
                .then_some((label, title, owner))
            })
            .collect();
        rows.sort_by_key(|r| r.2.is_none());
        card(ui, |ui| {
            if rows.is_empty() {
                ui.label("No matching shortcuts in this module.");
                return;
            }
            ScrollArea::vertical()
                .id_salt(("defaults", scope, &query))
                .max_height((ui.available_height() - 28.).clamp(240., 500.))
                .show(ui, |ui| {
                    Grid::new(("classic", scope))
                        .striped(true)
                        .max_col_width((ui.available_width() - 230.).max(225.))
                        .show(ui, |ui| {
                            for (label, title, owner) in rows {
                                ui.strong(label);
                                ui.vertical(|ui| {
                                    ui.label(title);
                                    if let Some(name) = owner {
                                        ui.colored_label(
                                            ui.visuals().warn_fg_color,
                                            format!("Also assigned to {name}"),
                                        );
                                    }
                                });
                                ui.end_row();
                            }
                        });
                });
        });
        if save {
            self.save();
        }
    }
}
