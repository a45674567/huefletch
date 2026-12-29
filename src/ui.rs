use super::*;
mod guide;
pub mod keyboard;
mod pad;
pub mod studio;
mod system;
use huefletch::{PLUGIN_VERSION, menus};
const MINT: Color32 = Color32::from_rgb(101, 222, 183);
const INK: Color32 = Color32::from_rgb(18, 27, 33);
const SKY: Color32 = Color32::from_rgb(122, 174, 251);
const SWATCHES: [Color32; 8] = [
    Color32::from_rgb(241, 90, 94),
    Color32::from_rgb(246, 156, 74),
    Color32::from_rgb(243, 206, 88),
    Color32::from_rgb(89, 185, 120),
    Color32::from_rgb(67, 208, 196),
    Color32::from_rgb(85, 150, 232),
    Color32::from_rgb(160, 126, 235),
    Color32::from_rgb(221, 111, 190),
];
pub fn fonts(ctx: &Context) {
    let mut f = FontDefinitions::default();
    f.font_data.insert(
        "Inter".into(),
        FontData::from_static(include_bytes!("../Resources/Fonts/Inter-Variable.ttf")).into(),
    );
    f.families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "Inter".into());
    ctx.set_fonts(f);
}
pub fn theme(ctx: &Context, light: bool) {
    let mut v = if light {
        Visuals::light()
    } else {
        Visuals::dark()
    };
    if !light {
        v.panel_fill = Color32::from_rgb(23, 26, 31);
        v.window_fill = Color32::from_rgb(34, 38, 44);
        v.extreme_bg_color = Color32::from_rgb(17, 20, 24);
        v.widgets.inactive.bg_fill = Color32::from_rgb(50, 55, 62);
        v.widgets.inactive.weak_bg_fill = v.widgets.inactive.bg_fill;
        v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(217, 222, 229);
    }
    v.selection.bg_fill = if light {
        Color32::from_rgb(188, 231, 219)
    } else {
        Color32::from_rgb(42, 77, 72)
    };
    v.selection.stroke = Stroke::new(1_f32, if light { INK } else { MINT });
    v.slider_trailing_fill = true;
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(9., 9.);
        s.spacing.button_padding = vec2(12., 6.);
        s.spacing.interact_size.y = 28.;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        s.text_styles
            .insert(TextStyle::Heading, FontId::proportional(25.));
    });
}
fn accent(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        MINT
    } else {
        Color32::from_rgb(0, 103, 87)
    }
}
fn primary(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        Button::new(RichText::new(text).color(INK).strong())
            .fill(MINT)
            .corner_radius(7),
    )
}
fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(ui.visuals().window_fill)
        .corner_radius(11)
        .inner_margin(16)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}
fn caption(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .size(11.)
            .extra_letter_spacing(1.1)
            .weak()
            .strong(),
    );
}
fn title(ui: &mut Ui, text: &str, detail: &str) {
    ui.heading(text);
    ui.label(RichText::new(detail).weak());
    ui.add_space(10.);
}
fn label(key: &str) -> &str {
    param(key).map_or(key, |p| p.label.as_str())
}
fn nav(ui: &mut Ui, text: &str, active: bool) -> bool {
    let color = if active {
        accent(ui)
    } else {
        ui.visuals().text_color()
    };
    let fill = if active {
        ui.visuals().selection.bg_fill
    } else {
        Color32::TRANSPARENT
    };
    ui.add_sized(
        [ui.available_width(), 26.],
        Button::new(RichText::new(text).color(color))
            .fill(fill)
            .corner_radius(6),
    )
    .clicked()
}
fn show_result<T>(result: std::io::Result<T>, message: impl FnOnce(T) -> String) -> String {
    result.map(message).unwrap_or_else(|e| e.to_string())
}
impl App {
    pub fn draw(&mut self, ctx: &Context) {
        TopBottomPanel::top("header")
            .exact_height(62.)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add_space(10.);
                    let (rect, _) = ui.allocate_exact_size(vec2(30., 30.), Sense::hover());
                    for (i, &tint) in SWATCHES.iter().take(6).enumerate() {
                        let a = Vec2::angled(i as f32 * std::f32::consts::TAU / 6.);
                        ui.painter().line_segment(
                            [
                                rect.center() + a * 13.,
                                rect.center() + a * 4. + a.rot90() * 6.,
                            ],
                            Stroke::new(4_f32, tint),
                        );
                    }
                    ui.label(RichText::new("Huefletch").strong().size(21.));
                    ui.add_space(6.);
                    ui.label(
                        RichText::new("RUST   /   ALPHA")
                            .size(10.5)
                            .extra_letter_spacing(1.)
                            .weak(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(10.);
                        if self.offline() {
                            if primary(ui, "Connect to Classic").clicked() {
                                self.connect()
                            }
                            ui.weak("Local practice");
                        } else {
                            if ui.button("Disconnect").clicked() {
                                self.disconnect("Disconnected. Practice controls are local.")
                            }
                            ui.colored_label(
                                accent(ui),
                                if self.panel.online {
                                    self.panel.space.name()
                                } else {
                                    "Connecting…"
                                },
                            );
                        }
                        ui.separator();
                        if ui
                            .selectable_label(self.page == Page::Setups, "Setups")
                            .clicked()
                        {
                            if self.page == Page::Setups {
                                self.page = Page::Edit;
                            } else {
                                if self.page == Page::Studio {
                                    self.leave_studio();
                                }
                                self.open_setups();
                                self.page = Page::Setups;
                            }
                        }
                        if ui
                            .selectable_label(self.page == Page::Studio, "Studio")
                            .clicked()
                        {
                            if self.page == Page::Studio {
                                self.leave_studio();
                                self.page = Page::Edit;
                            } else {
                                self.unlink();
                                self.info.clear();
                                self.floating = false;
                                self.page = Page::Studio;
                            }
                        }
                        if ui
                            .selectable_label(self.page == Page::Guide, "Get started")
                            .clicked()
                        {
                            if self.page == Page::Studio {
                                self.leave_studio();
                            }
                            self.unlink();
                            self.floating = false;
                            self.page = Page::Guide;
                        }
                    });
                })
            });
        TopBottomPanel::bottom("status")
            .min_height(39.)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(10.);
                    let note = if !self.info.is_empty() {
                        self.info.as_str()
                    } else if self.offline() {
                        "Practice mode    /    Changes stay on this computer."
                    } else {
                        self.panel.note.as_str()
                    };
                    ui.add(
                        Label::new(RichText::new(note).size(13.))
                            .wrap()
                            .selectable(true),
                    );
                    if !self.info.is_empty() && ui.small_button("Dismiss").clicked() {
                        self.info.clear()
                    }
                })
            });
        SidePanel::left("rail")
            .exact_width(177.)
            .resizable(false)
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.;
                    ui.spacing_mut().interact_size.y = 26.;
                    for (i, s) in LAYOUTS.iter().enumerate() {
                        if i == 0 || i == 8 {
                            ui.add_space(11.);
                            caption(ui, if i == 0 { "DEVELOP" } else { "WORKSPACES" });
                            ui.add_space(4.);
                        }
                        if nav(
                            ui,
                            s,
                            self.page == Page::Edit
                                && self.profile.view.index == i
                                && !self.profile.view.custom,
                        ) {
                            self.choose(i)
                        }
                    }
                    ui.add_space(9.);
                    ui.separator();
                    ui.add_space(7.);
                    caption(ui, "TOOLS");
                    ui.add_space(4.);
                    for (page, text) in [
                        (Page::Keyboard, "Keyboard"),
                        (Page::Devices, "Controllers"),
                        (Page::Export, "XMP presets"),
                        (Page::Health, "Diagnostics"),
                        (Page::Settings, "Settings"),
                    ] {
                        if nav(ui, text, self.page == page) {
                            if self.page == Page::Studio {
                                self.leave_studio();
                            }
                            self.page = page;
                        }
                    }
                })
            });
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(24),
            )
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .id_salt(self.page as u8)
                    .show(ui, |ui| match self.page {
                        Page::Edit => self.editor(ui),
                        Page::Keyboard => self.keyboard(ui),
                        Page::Devices => self.devices(ui),
                        Page::Health => self.health(ui),
                        Page::Guide => self.guide(ui),
                        Page::Export => self.export(ui),
                        Page::Settings => self.settings(ui),
                        Page::Studio => self.studio_ui(ui),
                        Page::Setups => self.setup_browser(ui),
                    });
            });
    }
    fn editor(&mut self, ui: &mut Ui) {
        let (area, _, tool) = self.layout();
        let matches = self.panel.online && self.panel.space == area;
        ui.horizontal(|ui| {
            ui.add(Label::new(RichText::new(self.panel_title()).heading()).truncate())
                .on_hover_text(self.panel_title());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.panel.linked() {
                    if ui.button("Unlink").clicked() {
                        self.unlink()
                    }
                    if ui
                        .add_enabled(!self.panel.busy(), Button::new("Refresh"))
                        .clicked()
                    {
                        self.panel.read()
                    }
                } else if self.profile.view.index < 11 && !self.offline() {
                    ui.add_enabled_ui(matches && !self.panel.busy(), |ui| {
                        if primary(ui, "Link selection").clicked() {
                            self.info.clear();
                            self.stop_inputs();
                            self.panel.arm(&self.ids(), tool);
                        }
                    });
                } else if self.offline()
                    && self.profile.view.index < 11
                    && ui.button("Reset group").clicked()
                {
                    for key in self.ids() {
                        self.practice.remove(&key);
                        self.included.remove(&key);
                    }
                }
                if ui
                    .selectable_label(self.always_on_top, "Keep on top")
                    .clicked()
                {
                    self.always_on_top = !self.always_on_top;
                    ui.ctx().send_viewport_cmd(ViewportCommand::WindowLevel(
                        if self.always_on_top {
                            WindowLevel::AlwaysOnTop
                        } else {
                            WindowLevel::Normal
                        },
                    ));
                }
            });
        });
        if !self.offline() && !matches {
            ui.label(format!(
                "Open {} in Lightroom Classic to use these controls.",
                area.name()
            ));
        } else if self.profile.view.index < 11 {
            ui.weak(if self.offline() {
                "Try the controls locally or connect to Lightroom Classic."
            } else if self.panel.linked() {
                "Linked to one photo. Changing photos or tools requires a new link."
            } else {
                "Select one photo with Auto Sync off, then link the selection."
            });
        } else {
            ui.weak("Actions apply to Lightroom’s current selection.");
        }
        ui.add_space(7.);
        if self.profile.view.index == 5 {
            ui.horizontal_wrapped(|ui| {
                for (i, c) in SWATCHES.iter().enumerate() {
                    let (r, response) = ui.allocate_exact_size(vec2(35., 36.), Sense::click());
                    ui.painter().circle_filled(r.center(), 12., *c);
                    if i == self.profile.view.color {
                        ui.painter().circle_stroke(
                            r.center(),
                            16.,
                            Stroke::new(1.5_f32, ui.visuals().text_color()),
                        );
                    }
                    if response.on_hover_text(COLORS[i]).clicked() && self.profile.view.color != i {
                        self.unlink();
                        self.profile.view.color = i;
                        self.focus = 0;
                    }
                }
            });
        }
        if self.profile.view.index == 6 {
            ui.horizontal_wrapped(|ui| {
                for (i, range) in GRADES.iter().enumerate() {
                    if ui
                        .selectable_label(self.profile.view.grade == i, *range)
                        .clicked()
                        && self.profile.view.grade != i
                    {
                        self.unlink();
                        self.profile.view.grade = i;
                        self.focus = 0;
                    }
                }
            });
        }
        let ids = self.ids();
        if !ids.is_empty() {
            let ready = self.offline() || self.panel.linked();
            if self.pad.visible && self.offline() {
                self.adjustment_pad(ui, &ids);
            } else {
                card(ui, |ui| {
                    for (i, key) in ids.iter().enumerate() {
                        if i > 0 {
                            ui.separator();
                        }
                        let detached = self.profile.view.detached(i);
                        ui.horizontal(|ui| {
                            if ui
                                .add_sized(
                                    [32., 30.],
                                    Button::new(if detached { "↙" } else { "↗" }),
                                )
                                .on_hover_text(if detached {
                                    "Dock slider"
                                } else {
                                    "Detach slider into a floating window"
                                })
                                .clicked()
                            {
                                self.profile.view.toggle(i);
                                self.cancel_child_edits();
                            }
                            if detached {
                                if ui
                                    .add_sized(
                                        [32., 30.],
                                        Button::new(self.profile.dial_key(key).unwrap_or("·"))
                                            .selected(self.focus == i),
                                    )
                                    .clicked()
                                {
                                    self.focus = i;
                                }
                                if ui.selectable_label(self.focus == i, label(key)).clicked() {
                                    self.focus = i;
                                }
                                ui.weak("Detached");
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.button("Dock").clicked() {
                                        self.profile.view.toggle(i);
                                        self.cancel_child_edits();
                                    }
                                    if let Some(r) = self.reading(key) {
                                        ui.monospace(format!("{:.2}", r.value));
                                    }
                                });
                            } else {
                                ui.add_enabled_ui(ready, |ui| self.slider(ui, i, key));
                            }
                        });
                    }
                });
            }
            ui.add_space(4.);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("−")
                    .on_hover_text("Decrease focused slider")
                    .clicked()
                {
                    self.nudge(-1, false)
                }
                if ui
                    .button("+")
                    .on_hover_text("Increase focused slider")
                    .clicked()
                {
                    self.nudge(1, false)
                }
                ui.selectable_value(&mut self.profile.coarse, false, "Normal");
                ui.selectable_value(&mut self.profile.coarse, true, "Coarse");
                if self.offline()
                    && ui
                        .selectable_label(
                            self.pad.visible,
                            if self.pad.visible {
                                "Show sliders"
                            } else {
                                "Practice pad"
                            },
                        )
                        .clicked()
                {
                    self.pad.visible = !self.pad.visible;
                    self.pad.cancel();
                }
                ui.weak("↑ ↓  Select     ← →  Adjust");
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Quick menu    Space").clicked() {
                self.radial = true;
            }
            if area == Space::Develop {
                ComboBox::from_id_salt("layout-bank")
                    .width(122.)
                    .selected_text(if self.profile.view.custom {
                        self.panel_title()
                    } else {
                        "Custom layout"
                    })
                    .show_ui(ui, |ui| {
                        for i in 0..6 {
                            if ui
                                .selectable_label(
                                    self.profile.view.custom && i == self.profile.view.slot,
                                    format!("{}   {}", i + 1, self.profile.titles[i]),
                                )
                                .clicked()
                            {
                                self.select_slot(i)
                            }
                        }
                    });
                if ui.button("Edit layout…").clicked() {
                    self.unlink();
                    self.draft = self.profile.slot(self.profile.view.slot).to_vec();
                    self.draft_title = self.profile.titles[self.profile.view.slot].clone();
                    self.configure = true
                }
            }
            if ui.button("Edit menu…").clicked() {
                self.unlink();
                self.menu_draft = Some((
                    area,
                    self.profile.quick_menu(area).map(|(_, cmd)| cmd.to_owned()),
                ));
            }
            if !ids.is_empty() {
                ui.toggle_value(&mut self.floating, "Float panel");
                if ids
                    .iter()
                    .enumerate()
                    .any(|(i, _)| self.profile.view.detached(i))
                    && ui.button("Dock all").clicked()
                {
                    self.profile.view.dock_all();
                    self.cancel_child_edits();
                }
            }
        });
        if self.profile.view.index == 7 {
            self.preset_ui(ui, matches);
        }
        if self.profile.view.index == 10 {
            ui.add_enabled_ui(self.panel.linked() && !self.panel.busy(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    for s in [
                        "1:1", "4:5", "4:3", "5:7", "2:3", "16:9", "Center", "Original", "Reset",
                    ] {
                        if ui.button(s).clicked() {
                            self.panel.frame(s, 0., 0.)
                        }
                    }
                    for (s, h, x, y) in [
                        ("Left", "Pan", -1., 0.),
                        ("Right", "Pan", 1., 0.),
                        ("Up", "Pan", 0., -1.),
                        ("Down", "Pan", 0., 1.),
                        ("Zoom +", "Zoom", 0., 1.),
                        ("Zoom −", "Zoom", 0., -1.),
                    ] {
                        if ui.button(s).clicked() {
                            self.panel.frame(h, x, y)
                        }
                    }
                })
            });
        } else {
            let actions: &[(&str, &str)] = match area {
                Space::Library => &[
                    ("Previous", "previousPhoto"),
                    ("Next", "nextPhoto"),
                    ("Pick", "flagPick"),
                    ("Unflag", "flagRemove"),
                    ("Reject", "flagReject"),
                    ("Grid", "viewGrid"),
                    ("Loupe", "viewLoupe"),
                    ("Compare", "viewCompare"),
                ],
                Space::Remove => &[
                    ("Heal", "removeModeHeal"),
                    ("Clone", "removeModeClone"),
                    ("Remove", "removeModeRemove"),
                    ("Detect objects", "removeModeObjects"),
                    ("Generative AI", "removeModeGenerative"),
                ],
                Space::Masking => &[("Toggle mask overlay", "toggleMaskOverlay")],
                _ => &[
                    ("Before", "viewDevelopBefore"),
                    ("After", "viewDevelopLoupe"),
                    ("Side by side", "viewDevelopBeforeAfterHoriz"),
                    ("Stacked", "viewDevelopBeforeAfterVert"),
                ],
            };
            if !self.offline() || ids.is_empty() {
                ui.add_enabled_ui(matches && !self.panel.busy(), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for &(text, cmd) in actions {
                            if ui.button(text).clicked() {
                                self.panel.action(cmd, None)
                            }
                        }
                    });
                    if area == Space::Library {
                        caption(ui, "RATING");
                        ui.horizontal_wrapped(|ui| {
                            for n in 0..=5 {
                                if ui.button(n.to_string()).clicked() {
                                    self.panel.action("rating", Some(&n.to_string()))
                                }
                            }
                        });
                        caption(ui, "LABEL");
                        ui.horizontal_wrapped(|ui| {
                            for s in ["red", "yellow", "green", "blue", "purple", "none"] {
                                if ui.button(s).clicked() {
                                    self.panel.action("colorLabel", Some(s))
                                }
                            }
                        });
                    }
                });
            }
        }
    }
    fn slider(&mut self, ui: &mut Ui, index: usize, id: &str) {
        let r = self.reading(id).unwrap_or_else(|| practice(id));
        let mut value = r.value;
        let mut reset = false;
        let mut changed = false;
        let active = index == self.focus;
        let color = if self.profile.view.index == 5 {
            SWATCHES[self.profile.view.color]
        } else if active {
            accent(ui)
        } else {
            SKY
        };
        ui.push_id(id, |ui| {
            ui.horizontal(|ui| {
                let key = self.profile.dial_key(id).unwrap_or("·");
                if ui
                    .add_sized(
                        [32., 30.],
                        Button::new(RichText::new(key).monospace().color(if active {
                            INK
                        } else {
                            ui.visuals().text_color()
                        }))
                        .fill(if active {
                            color
                        } else {
                            ui.visuals().extreme_bg_color
                        }),
                    )
                    .clicked()
                {
                    self.focus = index;
                }
                if ui
                    .add_sized(
                        [148., 32.],
                        Label::new(label(id)).sense(Sense::click()).truncate(),
                    )
                    .on_hover_text(id)
                    .clicked()
                {
                    self.focus = index;
                }
                let n = if id.ends_with("Exposure") || id == "straightenAngle" {
                    2
                } else {
                    0
                };
                ui.spacing_mut().slider_width = (ui.available_width() - 151.).max(78.);
                let response = ui.add(
                    Slider::new(&mut value, r.minimum..=r.maximum)
                        .show_value(false)
                        .trailing_fill(true)
                        .max_decimals(n),
                );
                if response.changed() {
                    changed = true;
                    self.focus = index
                }
                if response.double_clicked() {
                    reset = true
                }
                let numeric = ui.add_sized(
                    [64., 29.],
                    DragValue::new(&mut value)
                        .range(r.minimum..=r.maximum)
                        .fixed_decimals(n)
                        .speed(if n == 2 { 0.01 } else { 1. }),
                );
                if numeric.changed() {
                    changed = true;
                    self.focus = index
                }
                if ui.small_button("Reset").clicked() {
                    reset = true
                }
            });
        });
        if reset {
            self.set(id, None)
        } else if changed {
            self.set(id, Some(value))
        }
    }

    fn keyboard(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.heading("Keyboard");
            ui.add_space(14.);
            for (i, s) in [
                "Sliders",
                "Commands",
                "Play keys",
                "System keys",
                "Workspaces",
                "Classic",
            ]
            .into_iter()
            .enumerate()
            {
                if ui.selectable_value(&mut self.keyboard.tab, i, s).changed() {
                    self.keyboard.stop();
                    self.keyboard.config = None;
                }
            }
        });
        if self.keyboard.tab == 5 {
            return self.classic_keys(ui);
        }
        if self.keyboard.tab == 4 {
            return self.workspace_editor(ui);
        }
        if self.keyboard.tab == 3 {
            return self.system_keys(ui);
        }
        self.keyboard.config = None;
        if self.keyboard.tab == 1 {
            return self.command_editor(ui);
        }
        if self.keyboard.tab == 2 {
            return self.performance_ui(ui);
        }
        ui.weak(
            "Choose a slider and a key. Use Play keys for Library and the full Develop catalog.",
        );
        ui.add_space(10.);
        card(ui, |ui| {
            let available: Vec<_> = CATALOG
                .iter()
                .filter(|p| (p.scope == "library") == self.keyboard.library)
                .map(huefletch::commands::parameter_key)
                .collect();
            let key = ui
                .data_mut(|d| d.get_temp::<String>(Id::new("bind")))
                .unwrap_or_else(|| "Exposure".into());
            let mut choice = if available.contains(&key) {
                key
            } else {
                available[0].clone()
            };
            let mut kind = ui
                .data_mut(|d| d.get_temp::<Binding>(Id::new("kind")))
                .unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("binding-slider")
                    .width(196.)
                    .selected_text(keyboard::key_label(&choice))
                    .show_ui(ui, |ui| {
                        for v in available {
                            ui.selectable_value(&mut choice, v.clone(), keyboard::key_label(&v));
                        }
                    });
                for mode in Binding::ALL {
                    ui.selectable_value(&mut kind, mode, mode.label());
                }
                if ui.button("Unassign").clicked() {
                    self.profile.bind(kind, &choice, "")
                }
                ui.data_mut(|d| d.insert_temp(Id::new("kind"), kind));
                if primary(ui, "Save profile").clicked() {
                    self.save()
                }
            });
            ui.data_mut(|d| d.insert_temp(Id::new("bind"), choice.clone()));
            ui.add_space(8.);
            if kind == Binding::Dial {
                self.keyboard.combo = false
            }
            let width = (ui.available_width() - 96.) / 12.;
            for (i, row) in [
                "1234567890-=",
                "QWERTYUIOP[]",
                r"ASDFGHJKL;'\",
                "ZXCVBNM,./",
            ]
            .iter()
            .enumerate()
            {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.;
                    ui.add_space([0., 12., 27., 47.][i]);
                    for c in row.chars() {
                        let key = self.keyboard.chord(c);
                        let target = Binding::ALL.into_iter().find_map(|mode| {
                            self.profile
                                .keymap(mode)
                                .iter()
                                .find(|(id, k)| {
                                    **k == key
                                        && huefletch::commands::scope_of(id)
                                            == huefletch::commands::scope_of(&choice)
                                })
                                .map(|(id, _)| (mode, id.to_owned()))
                        });
                        let active = target
                            .as_ref()
                            .is_some_and(|(mode, id)| *mode == kind && id == &choice);
                        let fill = if active {
                            MINT
                        } else if target.is_some() {
                            ui.visuals().selection.bg_fill
                        } else {
                            ui.visuals().extreme_bg_color
                        };
                        let text = if active {
                            INK
                        } else {
                            ui.visuals().text_color()
                        };
                        let r = ui.add_sized(
                            [width, 51.],
                            Button::new(RichText::new(c.to_string()).size(17.).color(text))
                                .fill(fill)
                                .corner_radius(7),
                        );
                        let warning = (kind != Binding::Dial)
                            .then(|| {
                                self.profile.shortcuts.classic.collision(
                                    huefletch::commands::scope_of(&choice),
                                    &key,
                                    None,
                                )
                            })
                            .flatten();
                        let hint = target.map_or_else(
                            || "Unassigned".to_owned(),
                            |(m, id)| format!("{}   {}", m.label(), label(&id)),
                        );
                        let hint = if let Some(action) = warning {
                            format!("{hint}\nClassic default · {action}")
                        } else {
                            hint
                        };
                        if r.on_hover_text(hint).clicked() {
                            if self.profile.conflict(kind, &choice, &key) {
                                self.info =
                                    "Remove the conflicting command before assigning a step key."
                                        .into()
                            } else {
                                self.profile.bind(kind, &choice, &key);
                                self.info = warning.map_or_else(
                                    || format!("{key} assigned."),
                                    |a| format!("{key} assigned. Classic uses it for {a}."),
                                )
                            }
                        }
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.keyboard.library, false, "Develop");
                ui.selectable_value(&mut self.keyboard.library, true, "Library");
                ui.separator();
                ui.checkbox(&mut self.keyboard.shift, "Shift");
                ui.add_enabled(
                    kind != Binding::Dial,
                    Checkbox::new(
                        &mut self.keyboard.combo,
                        format!(
                            "{} combo",
                            self.profile.shortcuts.label(&self.profile.shortcuts.combo)
                        ),
                    ),
                );
                ui.weak("Occupied keys move to the new slider.");
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(Slider::new(&mut self.profile.trackpad_points,4.0..=40.0).text("Trackpad points per step"));
            ui.checkbox(&mut self.profile.paired_wheel,"Paired wheel events").on_hover_text("Use only if one wheel notch consistently produces two steps, as with some X11 drivers.");
        });
        ui.add_space(5.);
        ui.horizontal_wrapped(|ui|{
            ui.add(Slider::new(&mut self.profile.drag_points,1.0..=30.0).text("Drag points per step"));
            ui.checkbox(&mut self.profile.accelerate,"Accelerate rapid scrolling").on_hover_text("Double the step after three rapid ticks and triple it after six. Shift disables acceleration.");
        });
        let selected = ui
            .data_mut(|d| d.get_temp::<String>(Id::new("bind")))
            .unwrap_or_default();
        if let Some(p) = huefletch::commands::parameter(&selected) {
            ui.horizontal_wrapped(|ui| {
                let mut increments = self.profile.increments(p);
                ui.label(format!("{} steps", p.label));
                for (i, v) in increments.iter_mut().enumerate() {
                    ui.label(["Normal", "Coarse"][i]);
                    if ui
                        .add(
                            DragValue::new(v)
                                .range(p.step_min..=p.step_max)
                                .speed(p.step_min),
                        )
                        .changed()
                    {
                        self.profile
                            .steps
                            .entry(selected.clone())
                            .or_insert([p.normal, p.coarse])[i] = *v;
                    }
                }
                if ui.button("Use defaults").clicked() {
                    self.profile.steps.remove(&selected);
                }
            });
        }
        ui.weak("Hold a key in the main editor and drag horizontally. Middle-click or double-click to reset. Mask sliders inherit their Develop keys unless reassigned.");
        caption(ui, "CURRENT ASSIGNMENTS");
        ui.horizontal_wrapped(|ui| {
            for mode in Binding::ALL {
                for (id, binding) in self.profile.keymap(mode) {
                    if id.starts_with("library/") != self.keyboard.library {
                        continue;
                    }
                    let prefix = match mode {
                        Binding::Dial => "",
                        Binding::Increase => "+ ",
                        Binding::Decrease => "− ",
                    };
                    if ui
                        .button(format!("{binding}   {prefix}{}", keyboard::key_label(id)))
                        .clicked()
                    {
                        ui.data_mut(|d| {
                            d.insert_temp(Id::new("bind"), id.clone());
                            d.insert_temp(Id::new("kind"), mode)
                        });
                        self.keyboard.shift = binding.starts_with("Shift+");
                        self.keyboard.combo = binding.contains("Combo+");
                    }
                }
            }
        });
    }
    fn save(&mut self) {
        if self.safe_mode {
            self.info = "Safe mode. Resume normally before saving over an existing profile.".into();
            return;
        }
        self.info = show_result(storage::save(&self.profile), |_| "Profile saved".into())
    }
    fn devices(&mut self, ui: &mut Ui) {
        title(
            ui,
            "Controllers",
            "Live controls require a linked selection. Unlinking disables external control.",
        );
        #[cfg(any(windows, target_os = "macos"))]
        {
            card(ui, |ui| {
                ui.strong("Global shortcuts");
                ui.label("Control + Alt + arrows select and adjust sliders while Lightroom Classic is frontmost. On Mac use Option for Alt.");
                if self.keys.is_some() {
                    if ui.button("Turn off shortcuts").clicked() {
                        self.keys = None
                    }
                } else if ui
                    .add_enabled(self.panel.linked(), Button::new("Enable shortcuts"))
                    .clicked()
                {
                    match native::Keys::start() {
                        Ok(keys) => self.keys = Some(keys),
                        Err(s) => self.info = s,
                    }
                }
            });
            card(ui, |ui| {
                ui.strong("Scroll in Classic");
                ui.label(if cfg!(windows){"Hold Control + left Alt and scroll over Lightroom to adjust the selected slider. Add Shift for the alternate step."}else{"Hold Control + Option and scroll over Lightroom to adjust the selected slider. Add Shift for the alternate step. Requires Accessibility permission."});
                if self.wheel.is_some() {
                    if ui.button("Turn off scroll control").clicked() {
                        self.wheel = None
                    }
                } else if ui
                    .add_enabled(self.panel.linked(), Button::new("Enable scroll control"))
                    .clicked()
                {
                    match native::Wheel::start() {
                        Ok(wheel) => self.wheel = Some(wheel),
                        Err(e) => self.info = e,
                    }
                }
            });
            card(ui, |ui| {
                ui.strong("Hold slider keys in Classic");
                ui.label("Hold a linked slider’s key and scroll or press Left and Right. Shift changes the step. A tap goes back to Lightroom on release.");
                let ids = self.ids();
                ui.horizontal_wrapped(|ui| {
                    for id in &ids {
                        if let Some(key) = self.profile.dial_key(id) {
                            ui.label(
                                RichText::new(format!("{key}  {}", label(id)))
                                    .strong()
                                    .color(accent(ui)),
                            );
                        }
                    }
                });
                if let Some(d) = &self.dials {
                    ui.label(if d.listening() {
                        "Listening in Lightroom Classic"
                    } else {
                        "Ready when Classic is in front"
                    });
                    if ui.button("Turn off held keys").clicked() {
                        self.dials = None;
                        if self.queued.as_ref().is_some_and(|e| e.external) {
                            self.queued = None
                        }
                    }
                } else if ui
                    .add_enabled(
                        self.panel.linked() && !self.panel.busy(),
                        Button::new("Enable held keys"),
                    )
                    .clicked()
                {
                    match native::Dials::new(&self.profile, ids) {
                        Err(e) => self.info = e,
                        Ok(d) => self.dials = Some(d),
                    }
                }
                ui.weak("Only linked Hold keys are active. Unlink to stop. Test text fields and shortcuts with a disposable catalog first.");
            });
        }
        self.controller_ui(ui)
    }
    fn export_preset(&mut self) {
        let fields = self
            .included
            .iter()
            .map(|k| (k.clone(), self.practice.get(k).copied().unwrap_or(0.)))
            .collect();
        self.info = show_result(
            storage::xmp(&self.name, &fields).and_then(|x| storage::export("xmp", x.as_bytes())),
            |p| format!("Saved {}", p.display()),
        );
    }
    fn export(&mut self, ui: &mut Ui) {
        title(
            ui,
            "XMP presets",
            "Export selected practice values as a new Camera Raw preset. Existing files stay untouched.",
        );
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut self.name);
                if primary(ui, "Export XMP").clicked() {
                    self.export_preset();
                }
            });
            ui.separator();
            for key in PRESET_FIELDS {
                ui.horizontal(|ui| {
                    let mut checked = self.included.contains(key);
                    let mut value = self.practice.get(key).copied().unwrap_or(0.);
                    let limit = if key == "Exposure" { 5. } else { 100. };
                    ui.add_sized([144., 28.], Checkbox::new(&mut checked, label(key)));
                    ui.spacing_mut().slider_width = ui.available_width() - 94.;
                    if ui
                        .add(
                            Slider::new(&mut value, -limit..=limit)
                                .max_decimals(if key == "Exposure" { 2 } else { 0 }),
                        )
                        .changed()
                    {
                        self.practice.insert(key.into(), value);
                        checked = true
                    }
                    if checked {
                        self.included.insert(key.into());
                    } else {
                        self.included.remove(key);
                    }
                });
            }
        });
    }
    fn health(&mut self, ui: &mut Ui) {
        title(
            ui,
            "Diagnostics",
            "Response times measure the interval between dispatch and a matched slider reply.",
        );
        let (samples, median, p95) = self.panel.statistics();
        let ms = |n: Option<u128>| n.map_or("—".to_string(), |v| format!("{v} ms"));
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("Huefletch {VERSION}"));
                ui.label("Protocol 5");
                if ui
                    .add_enabled(
                        self.panel.online && !self.panel.busy(),
                        Button::new("Check now"),
                    )
                    .clicked()
                {
                    self.panel.ping()
                }
            });
            ui.separator();
            ui.label(format!("Expected plug-in    {PLUGIN_VERSION}"));
            ui.label(format!(
                "Loaded plug-in     {}",
                if self.panel.plugin.is_empty() {
                    "Unavailable"
                } else {
                    &self.panel.plugin
                }
            ));
            if self.panel.online && self.panel.plugin != PLUGIN_VERSION {
                ui.weak("Check the loaded build in Lightroom’s Plug-in Manager.");
            }
            ui.label(format!("Workspace    {}", self.panel.space.name()));
            if !cfg!(target_os = "linux") {
                if ui.button("Verify installed adapter").clicked() {
                    self.adapter_status = match storage::installed_adapter() {
                        Ok(()) => "All 17 files match the expected adapter.".into(),
                        Err(e) => format!("Could not verify the installed files. {e}"),
                    };
                }
                ui.label(&self.adapter_status);
            }
        });
        ui.add_space(6.);
        ui.columns(3, |cols| {
            for (i, (name, val)) in [
                ("PING", ms(self.panel.ping_ms)),
                ("MEDIAN", ms(median)),
                ("95TH PERCENTILE", ms(p95)),
            ]
            .into_iter()
            .enumerate()
            {
                card(&mut cols[i], |ui| {
                    caption(ui, name);
                    ui.heading(val);
                });
            }
        });
        ui.add_space(6.);
        ui.label(format!(
            "{samples} samples     /     {} rejected     /     {} input events",
            self.panel.rejected, self.input_count
        ));
        ui.horizontal(|ui|{
        if ui.button("Reset statistics").clicked(){self.panel.reset_stats();self.input_count=0}
        if ui.button("Export report").clicked(){
            let data=serde_json::json!({"schema":1,"app":VERSION,"os":std::env::consts::OS,"arch":std::env::consts::ARCH,"linked":self.panel.linked(),"matches_plugin":self.panel.plugin==PLUGIN_VERSION,"ping_ms":self.panel.ping_ms,"samples":samples,"median_ms":median,"p95_ms":p95,"rejected":self.panel.rejected,"input_events":self.input_count});
            self.info=show_result(storage::export("json",data.to_string().as_bytes()),|p|format!("Saved {}",p.display()));
        }
    });
        ui.weak("Saved locally. Reports exclude tokens, keys, file paths and photo information.");
        if self.offline() {
            card(ui, |ui| {
                ui.strong("Offline input test");
                ui.weak("Click Start, then try a key, scroll or click here. Escape stops the test. Only the last event is shown.");
                if !self.test_input {
                    if ui.button("Start input test").clicked() {
                        self.test_input = true;
                        self.test_result.clear()
                    }
                } else {
                    if ui.button("Stop input test").clicked()
                        || !ui.input(|i| i.focused)
                        || ui.input(|i| i.key_pressed(Key::Escape))
                    {
                        self.test_input = false;
                        self.test_result.clear();
                    } else {
                        ui.input_mut(|input| {
                            for e in &input.events {
                                let detail = match e {
                                    Event::Key {
                                        key,
                                        pressed,
                                        repeat,
                                        ..
                                    } => format!(
                                        "{}   {}",
                                        key.name(),
                                        if *repeat {
                                            "Repeat"
                                        } else if *pressed {
                                            "Down"
                                        } else {
                                            "Up"
                                        }
                                    ),
                                    Event::MouseWheel { delta, unit, .. } => {
                                        input.smooth_scroll_delta = Vec2::ZERO;
                                        format!(
                                            "{unit:?}   Horizontal {:+.1}   Vertical {:+.1}",
                                            delta.x, delta.y
                                        )
                                    }
                                    Event::PointerButton {
                                        button,
                                        pressed: true,
                                        ..
                                    } => format!("{button:?} click"),
                                    _ => continue,
                                };
                                self.input_count = self.input_count.saturating_add(1);
                                self.test_result = detail;
                            }
                        });
                        ui.monospace(&self.test_result);
                    }
                }
            });
        }
    }
    fn settings(&mut self, ui: &mut Ui) {
        title(
            ui,
            "Settings",
            "The Rust edition uses its own profile. Existing Huefletch preferences are preserved.",
        );
        card(ui, |ui| {
            if self.safe_mode {
                ui.strong("Safe mode");
                ui.weak("Live connections are disabled. Resume to reload saved settings.");
                let resume = ui.button("Resume normally").clicked();
                if ui
                    .button("Archive current file and restore previous save")
                    .clicked()
                {
                    self.info = show_result(storage::recover_profile(), |archive| {
                        format!(
                            "Saved original to {}. Resume normally to reload.",
                            archive.display()
                        )
                    });
                }
                if resume {
                    let profile = storage::profile().or_else(|e| {
                        if e.kind() == std::io::ErrorKind::NotFound {
                            Ok(Profile::default())
                        } else {
                            Err(e)
                        }
                    });
                    match profile {
                        Ok(p) => {
                            self.unlink();
                            if let Err(e) = session::Session::resume() {
                                self.info = e.to_string();
                                return;
                            }
                            self.safe_mode = false;
                            self.profile = p;
                            theme(ui.ctx(), self.profile.light);
                            self.controller.changed_profile(&self.profile);
                            self.studio = studio::State::new(false);
                            self.info = "Resumed. Connect manually when ready.".into();
                        }
                        Err(e) => self.info = e.to_string(),
                    }
                }
                ui.separator();
            }
            ui.strong("Lightroom Classic");
            if cfg!(target_os = "linux") {
                ui.label("Use a trusted Mac or Windows host with local SSH forwards on ports 50650 and 50651. Copy the private bridge token to ~/.config/huefletch/bridge-token with permissions 0600.");
            } else {
                ui.label(format!("Optional Lightroom adapter {PLUGIN_VERSION}. Quit Classic and other Huefletch editions before installation."));
                ui.label("Extract the adapter ZIP and paste the full path to the LightroomAdapter folder.");
                if ui
                    .add(
                        TextEdit::singleline(&mut self.adapter_folder)
                            .desired_width(f32::INFINITY)
                            .hint_text("LightroomAdapter folder"),
                    )
                    .changed()
                {
                    self.confirm_install = false;
                }
                let folder = PathBuf::from(self.adapter_folder.trim().trim_matches('"'));
                ui.checkbox(
                    &mut self.confirm_install,
                    "Back up the current plug-in and install this copy",
                );
                if ui
                    .add_enabled(
                        self.confirm_install && folder.is_absolute() && self.offline(),
                        Button::new("Install plug-in"),
                    )
                    .clicked()
                {
                    self.confirm_install = false;
                    self.backups.clear();
                    self.restore = None;
                    self.info = show_result(storage::install(&folder, host::closed), |old| {
                        old.map_or("Installed. Open Lightroom Classic.".into(), |p| {
                            format!("Installed. Previous copy saved at {}", p.display())
                        })
                    });
                }
                if ui
                    .add_enabled(self.offline(), Button::new("Find plug-in backups"))
                    .clicked()
                {
                    self.restore = None;
                    self.backups.clear();
                    match storage::backups() {
                        Ok(list) => {
                            self.info = format!(
                                "Found {} compatible backup(s). Only restore copies you trust.",
                                list.len()
                            );
                            self.backups = list;
                        }
                        Err(e) => self.info = e.to_string(),
                    }
                }
                if !self.backups.is_empty() {
                    ui.weak(
                        "Select a Huefletch backup. The current plug-in will also be backed up.",
                    );
                    ScrollArea::vertical()
                        .id_salt("backup-list")
                        .max_height(125.)
                        .show(ui, |ui| {
                            for (i, b) in self.backups.iter().enumerate() {
                                ui.radio_value(
                                    &mut self.restore,
                                    Some(i),
                                    format!("{}   /   {}", b.version, b.name),
                                );
                            }
                        });
                    if let Some(index) = self.restore
                        && ui
                            .add_enabled(
                                self.offline(),
                                Button::new("Back up current plug-in and restore selection"),
                            )
                            .clicked()
                    {
                        self.info = show_result(
                            storage::restore(&self.backups[index], host::closed),
                            |old| {
                                old.map_or("Restored. Open Classic.".into(), |p| {
                                    format!("Restored. Previous copy saved at {}", p.display())
                                })
                            },
                        );
                        self.confirm_install = false;
                        self.restore = None;
                        self.backups.clear();
                    }
                }
            }
            if let Ok(dir) = storage::home() {
                ui.label(format!("Data folder   {}", dir.display()));
            }
        });
        card(ui, |ui| {
            ui.strong("Appearance and editing");
            if ui
                .checkbox(&mut self.profile.light, "Light appearance")
                .changed()
            {
                theme(ui.ctx(), self.profile.light)
            }
            if ui
                .checkbox(
                    &mut self.profile.inverted,
                    "Reverse dial and scroll direction",
                )
                .changed()
            {
                self.controller.changed_profile(&self.profile);
            }
            ui.add(
                Slider::new(&mut self.profile.step, 0.1..=10.)
                    .text("Step multiplier")
                    .logarithmic(true),
            );
            ui.horizontal_wrapped(|ui| {
                if primary(ui, "Save profile").clicked() {
                    self.save()
                }
                if ui.button("Export profile").clicked() {
                    self.info = show_result(
                        storage::export("json", &serde_json::to_vec_pretty(&self.profile).unwrap()),
                        |p| format!("Exported {}", p.display()),
                    );
                }
                if ui.button("Reset in memory").clicked() {
                    self.unlink();
                    self.focus = 0;
                    self.profile = Profile::default();
                    self.controller.changed_profile(&self.profile);
                    theme(ui.ctx(), false)
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.import_path)
                        .hint_text("Path to a profile or keymap JSON file")
                        .desired_width(310.),
                );
                if ui.button("Import legacy keys").on_hover_text("Replace in-memory keys and steps with compatible Mac or Windows bindings. Review before saving.").clicked(){
                    match huefletch::migrate::load(std::path::Path::new(self.import_path.trim()),&self.profile){
                        Ok(imported)=>{
                            self.unlink();
                            self.focus=0;
                            self.profile=imported.profile;
                            self.controller.changed_profile(&self.profile);
                            self.info=format!("Loaded {} bindings and skipped {}. Review Keyboard and try Play keys before saving.",imported.count,imported.skipped);
                        }
                        Err(e)=>self.info=e.to_string()
                    }
                }
                if ui.button("Load profile").clicked() {
                    match storage::load_profile(std::path::Path::new(self.import_path.trim())) {
                        Ok(p) => {
                            self.unlink();
                            self.focus = 0;
                            self.profile = p;
                            self.controller.changed_profile(&self.profile);
                            theme(ui.ctx(), self.profile.light);
                            self.info = "Profile loaded. Save to keep it.".into()
                        }
                        Err(e) => self.info = e.to_string(),
                    }
                }
            });
        });
        if cfg!(target_os = "linux") {
            card(ui, |ui| {
                ui.strong("Session token file");
                ui.weak("Optional full path to a private token file. Leave blank to use the default. The path is never saved.");
                ui.add_enabled(
                    self.offline(),
                    TextEdit::singleline(&mut self.token_path)
                        .desired_width(f32::INFINITY)
                        .hint_text("/path/to/bridge-token"),
                );
                if ui.button("Check file permissions and format").clicked() {
                    let check = if self.token_path.trim().is_empty() {
                        storage::token()
                    } else {
                        storage::session_token(&PathBuf::from(self.token_path.trim()))
                    };
                    self.info = match check {
                        Ok(_) => "Private token file is ready.".into(),
                        Err(e) => e.to_string(),
                    };
                }
            });
        }
        card(ui, |ui| {
            ui.strong("Profile recovery");
            ui.weak("Preview the previous save in memory. Save the profile to keep it.");
            if ui
                .add_enabled(
                    !self.safe_mode && self.offline(),
                    Button::new("Load previous save"),
                )
                .clicked()
            {
                match storage::previous_save() {
                    Ok(profile) => {
                        self.unlink();
                        self.focus = 0;
                        self.profile = profile;
                        self.controller.changed_profile(&self.profile);
                        theme(ui.ctx(), self.profile.light);
                        self.info = "Previous save loaded. Review it before saving.".into();
                    }
                    Err(e) => self.info = format!("Previous profile unavailable. {e}"),
                }
            }
        });
        card(ui, |ui| self.updates.show(ui));
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to(
                "User guide",
                "https://github.com/a45674567/huefletch/blob/rust-desktop/docs/RUST.md",
            );
            ui.label(format!("Huefletch {VERSION}"));
        });
    }
}

impl App {
    fn workspace_action(&mut self, space: Space, cmd: &str) {
        if self.layout().0 != space {
            return;
        }
        match cmd {
            "menu" => self.radial = true,
            "link" => {
                if self.panel.linked() {
                    self.unlink()
                } else if self.panel.online && self.panel.space == space && !self.panel.busy() {
                    let (_, ids, tool) = self.layout();
                    self.panel.arm(&ids, tool);
                }
            }
            "resetSlider" => {
                if let Some(id) = self.ids().get(self.focus) {
                    self.set(id, None)
                }
            }
            "prevLayout" | "nextLayout" => {
                let (lo, n) = if space == Space::Masking {
                    (8, 2)
                } else {
                    (0, 14)
                };
                let v = &self.profile.view;
                let i = if v.custom { 8 + v.slot } else { v.index - lo };
                let idx = (i + if cmd == "nextLayout" { 1 } else { n - 1 }) % n;
                if idx >= 8 {
                    self.select_slot(idx - 8)
                } else {
                    self.choose(idx + lo)
                }
            }
            _ if !self.offline()
                && (self.panel.space != space || self.panel.busy())
                && !matches!(cmd, "prev" | "next" | "step")
                && !cmd.starts_with(['@', '#']) => {}
            "prev" => self.cycle(-1),
            "next" => self.cycle(1),
            "+" => self.nudge(1, false),
            "-" => self.nudge(-1, false),
            "step" => self.profile.coarse = !self.profile.coarse,
            _ if cmd.starts_with('@') => self.choose(cmd[1..].parse().unwrap()),
            _ if cmd.starts_with('#') => self.select_slot(cmd[1..].parse().unwrap()),
            _ if let Some((command, arg)) = cmd.split_once('/') => {
                self.panel.action(command, Some(arg))
            }
            _ if space == Space::Crop => self.panel.frame(cmd, 0., 0.),
            _ => self.panel.action(cmd, None),
        }
    }
    pub fn overlays(&mut self, ctx: &Context) {
        self.key_reference(ctx);
        if self.radial {
            let space = self.layout().0;
            let options = self.profile.quick_menu(space);
            let mut picked = None;
            let response = Modal::new(Id::new("quick")).show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                let (area, _) = ui.allocate_exact_size(vec2(456., 392.), Sense::hover());
                let center = area.center();
                ui.painter().circle_stroke(
                    center,
                    145.,
                    Stroke::new(2_f32, ui.visuals().selection.bg_fill),
                );
                ui.painter()
                    .circle_filled(center, 76., ui.visuals().extreme_bg_color);
                ui.painter().text(
                    center - vec2(0., 13.),
                    Align2::CENTER_CENTER,
                    space.name(),
                    FontId::proportional(18.),
                    accent(ui),
                );
                ui.painter().text(
                    center + vec2(0., 13.),
                    Align2::CENTER_CENTER,
                    "Esc to close",
                    FontId::proportional(12.),
                    ui.visuals().text_color(),
                );
                for (i, (name, cmd)) in options.iter().enumerate() {
                    let point =
                        center + Vec2::angled((i as f32 - 2.) * std::f32::consts::FRAC_PI_4) * 145.;
                    let enabled = if cmd.starts_with(['@', '#'])
                        || matches!(*cmd, "prev" | "next" | "step")
                    {
                        true
                    } else if matches!(*cmd, "+" | "-") {
                        self.offline() || self.panel.linked()
                    } else {
                        !self.panel.busy()
                            && self.panel.space == space
                            && (space != Space::Crop || self.panel.linked())
                    };
                    let rect = Rect::from_center_size(point, vec2(115., 42.));
                    let shortcut = Key::from_name(&(i + 1).to_string()).unwrap();
                    let pressed = ui
                        .add_enabled_ui(enabled, |ui| {
                            ui.put(
                                rect,
                                Button::new(format!("{}   {name}", i + 1)).corner_radius(9),
                            )
                        })
                        .inner
                        .clicked();
                    if enabled
                        && (pressed
                            || ctx.input(|i| i.key_pressed(shortcut) && i.modifiers.is_none()))
                    {
                        picked = Some(*cmd);
                    }
                }
            });
            if response.should_close() {
                self.radial = false
            } else if let Some(cmd) = picked {
                self.radial = false;
                self.workspace_action(space, cmd);
            }
        }
        if self.menu_draft.is_some() {
            self.edit_menu(ctx)
        }
        if self.configure {
            let response = Modal::new(Id::new("layout")).show(ctx, |ui| {
                ui.set_width(452.);
                ui.horizontal(|ui| {
                    ui.heading(format!("Layout {}", self.profile.view.slot + 1));
                    ui.add(
                        TextEdit::singleline(&mut self.draft_title)
                            .char_limit(24)
                            .desired_width(256.),
                    );
                });
                ui.weak("Arrange up to six Develop sliders. Saving updates your profile.");
                let mut candidate = self.profile.clone();
                candidate.replace_slot(
                    self.profile.view.slot,
                    &self.draft_title,
                    self.draft.clone(),
                );
                let valid = candidate.valid();
                if !valid {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        "Give each layout a unique name.",
                    );
                }
                let count = self.draft.len();
                for (i, key) in self.draft.clone().iter().enumerate() {
                    ui.push_id(i, |ui| {
                        ui.horizontal(|ui| {
                            ui.add_sized([218., 28.], Label::new(label(key)).truncate());
                            if ui.add_enabled(i > 0, Button::new("↑")).clicked() {
                                self.draft.swap(i, i - 1)
                            }
                            if ui.add_enabled(i + 1 < count, Button::new("↓")).clicked() {
                                self.draft.swap(i, i + 1)
                            }
                            if ui.add_enabled(count > 1, Button::new("Remove")).clicked() {
                                self.draft.remove(i);
                            }
                        })
                    });
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(self.draft.len() < 6, |ui| {
                        ComboBox::from_id_salt("add")
                            .width(210.)
                            .selected_text("Add slider…")
                            .show_ui(ui, |ui| {
                                for key in custom_options() {
                                    if !self.draft.contains(&key)
                                        && ui.selectable_label(false, label(&key)).clicked()
                                    {
                                        self.draft.push(key);
                                        break;
                                    }
                                }
                            });
                    });
                    if ui.button("Close").clicked() {
                        self.configure = false
                    }
                    if ui
                        .add_enabled_ui(valid, |ui| primary(ui, "Save layout"))
                        .inner
                        .clicked()
                    {
                        self.profile.replace_slot(
                            self.profile.view.slot,
                            &self.draft_title,
                            self.draft.clone(),
                        );
                        self.select_slot(self.profile.view.slot);
                        self.save();
                        self.configure = false;
                    }
                });
            });
            if response.should_close() {
                self.configure = false
            }
        }
    }
}
pub fn palette_id() -> ViewportId {
    ViewportId::from_hash_of("sliders")
}

impl App {
    fn panel_title(&self) -> &str {
        self.profile.view.title(&self.profile)
    }

    fn edit_menu(&mut self, ctx: &Context) {
        let Some((space, mut slots)) = self.menu_draft.take() else {
            return;
        };
        let items = menus::choices(space);
        let mut save = false;
        let mut cancel = false;
        let result = Modal::new(Id::new("menu-settings")).show(ctx, |ui| {
            ui.set_width(435.);
            ui.heading(format!("{} quick menu", space.name()));
            ui.weak("Choose a shortcut for each position. Reusing one swaps positions.");
            ui.add_space(4.);
            for (i, pos) in [
                "Top",
                "Top right",
                "Right",
                "Bottom right",
                "Bottom",
                "Bottom left",
                "Left",
                "Top left",
            ]
            .iter()
            .enumerate()
            {
                ui.horizontal(|ui| {
                    ui.add_sized([124., 30.], Label::new(format!("{}    {pos}", i + 1)));
                    let name = items.iter().find(|item| item.1 == slots[i]).unwrap().0;
                    ComboBox::from_id_salt(("menu-position", i))
                        .width(260.)
                        .selected_text(name)
                        .show_ui(ui, |ui| {
                            for &(title, cmd) in &items {
                                let item_name = if let Some(id) = cmd.strip_prefix('#') {
                                    format!(
                                        "{title}   /   {}",
                                        self.profile.titles[id.parse::<usize>().unwrap()]
                                    )
                                } else {
                                    title.to_owned()
                                };
                                if ui.selectable_label(slots[i] == cmd, item_name).clicked() {
                                    menus::assign(&mut slots, i, cmd);
                                }
                            }
                        });
                });
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Restore defaults").clicked() {
                    slots = menus::default_ids(space);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    save = primary(ui, "Save menu").clicked();
                    cancel = ui.button("Cancel").clicked();
                });
            });
        });
        if save {
            self.profile.menus.insert(space.name().into(), slots);
            self.save();
        } else if !result.should_close() && !cancel {
            self.menu_draft = Some((space, slots));
        }
    }
    pub fn floating_panel(&mut self, ctx: &Context) {
        let blocked = self.radial || self.configure || self.menu_draft.is_some();
        let id = palette_id();
        self.origin = id;
        ctx.show_viewport_immediate(
            id,
            ViewportBuilder::default()
                .with_title("Huefletch • Sliders")
                .with_always_on_top()
                .with_inner_size([586., 430.])
                .with_min_inner_size([510., 190.]),
            |ctx, class| {
                if class == ViewportClass::Embedded || ctx.input(|i| i.viewport().close_requested())
                {
                    self.floating = false;
                    self.cancel_child_edits();
                    return;
                }
                if ctx.input(|i| i.focused) && !blocked {
                    self.focused_input(ctx, None);
                }
                CentralPanel::default().show(ctx, |ui| {
                    ui.add_enabled_ui(!blocked, |ui| {
                        ui.horizontal(|ui| {
                            ui.heading(self.panel_title());
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button("Dock").clicked() {
                                    self.floating = false;
                                    self.cancel_child_edits();
                                }
                                if self.panel.linked() && ui.button("Unlink").clicked() {
                                    self.unlink()
                                }
                                ui.colored_label(
                                    accent(ui),
                                    if self.offline() {
                                        "Practice"
                                    } else if self.panel.linked() {
                                        "Linked"
                                    } else {
                                        "Unlinked"
                                    },
                                );
                            });
                        });
                        ui.separator();
                        let ids = self.ids();
                        let ready = self.offline() || self.panel.linked();
                        if ids.is_empty() {
                            ui.weak("Choose a slider layout in the main window.");
                        } else {
                            if !ready {
                                ui.weak("Link a selection in the main window to adjust sliders.");
                            }
                            ScrollArea::vertical().show(ui, |ui| {
                                ui.add_enabled_ui(ready, |ui| {
                                    for (i, key) in ids.iter().enumerate() {
                                        self.slider(ui, i, key);
                                        ui.separator();
                                    }
                                    ui.horizontal(|ui| {
                                        ui.selectable_value(
                                            &mut self.profile.coarse,
                                            false,
                                            "Normal",
                                        );
                                        ui.selectable_value(
                                            &mut self.profile.coarse,
                                            true,
                                            "Coarse",
                                        );
                                        ui.weak("↑ ↓  Select     ← →  Adjust");
                                    });
                                });
                            });
                        }
                    });
                });
            },
        );
        self.origin = ViewportId::ROOT;
    }
}

impl App {
    fn controller_ui(&mut self, ui: &mut Ui) {
        use huefletch::midi::{Control, Role};
        let c = &mut self.controller;
        let demo = c.selected().is_none();
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong("MIDI input");
                if let Some(name) = c.selected() {
                    ui.label(name);
                    if ui.button("Disconnect").clicked() {
                        self.queued = None;
                        *c = controller::Controller::new(&self.profile)
                    }
                } else {
                    ui.colored_label(accent(ui), "Test controller");
                    if ui
                        .add_enabled(!c.scanning(), Button::new("Find inputs"))
                        .clicked()
                    {
                        c.refresh()
                    }
                }
            });
            if !c.status.is_empty() {
                ui.weak(&c.status);
            }
            let mut pick = None;
            if !c.sources.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for (i, source) in c.sources.iter().enumerate() {
                        if ui.push_id(i, |ui| ui.button(&source.1)).inner.clicked() {
                            pick = Some(source.clone())
                        }
                    }
                });
            }
            if let Some(source) = pick {
                c.connect(source, &self.profile)
            }
        });
        if c.selected().is_none() != demo {
            return;
        }
        let live = c.session.live();
        let mut m = c.session.map().clone();
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong("Relative encoder");
                ui.add_enabled_ui(!live, |ui| {
                    for (idx, text) in ["Two’s complement", "Binary offset", "Sign and magnitude"]
                        .iter()
                        .enumerate()
                    {
                        ui.selectable_value(&mut m.format, idx as u8, *text);
                    }
                    ui.checkbox(&mut m.reverse, "Reverse");
                });
            });
            ui.add_enabled_ui(!live, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let mut dial = m.get(Role::Dial).unwrap_or(Control::cc(1, 16));
                    ui.label("Channel");
                    let changed = ui
                        .add(DragValue::new(&mut dial.channel).range(1..=16))
                        .changed();
                    ui.label("CC");
                    if (ui
                        .add(DragValue::new(&mut dial.number).range(0..=127))
                        .changed()
                        || changed)
                        && let Err(msg) = m.set(Role::Dial, Some(dial))
                    {
                        c.session.note = msg.into();
                    }
                    ui.weak(
                        [
                            "−1 = 127     +1 = 1",
                            "−1 = 63     +1 = 65",
                            "−1 = 65     +1 = 1",
                        ][m.format as usize],
                    );
                });
                ui.separator();
                Grid::new("midi-mapping")
                    .min_col_width(90.)
                    .spacing([14., 6.])
                    .show(ui, |ui| {
                        for role in Role::ALL {
                            let assigned = m.get(role);
                            let learning = c.session.learning() == Some(role);
                            ui.label(role.label());
                            ui.label(assigned.map_or_else(|| "Unassigned".into(), Control::label));
                            if ui
                                .selectable_label(
                                    learning,
                                    if learning { "Cancel" } else { "Learn" },
                                )
                                .clicked()
                            {
                                c.invalidate();
                                c.session.learn(role)
                            }
                            if role != Role::Dial
                                && ui
                                    .add_enabled(assigned.is_some(), Button::new("Clear"))
                                    .clicked()
                            {
                                let _ = m.set(role, None);
                            }
                            ui.end_row();
                        }
                    });
            });
            if &m != c.session.map() {
                c.invalidate();
                c.session.replace(m.clone());
            }
        });
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(accent(ui), if live { "LIVE MIDI" } else { "PRACTICE" });
                let sample = &c.session.sample;
                if !live {
                    for (i, title) in ["Exposure", "Contrast", "Highlights"]
                        .into_iter()
                        .enumerate()
                    {
                        let color = if sample.index == i {
                            accent(ui)
                        } else {
                            ui.visuals().weak_text_color()
                        };
                        ui.colored_label(color, format!("{title} {:+}", sample.values[i]));
                    }
                    ui.weak(if sample.coarse { "Coarse" } else { "Normal" });
                }
            });
            if demo {
                ui.horizontal_wrapped(|ui| {
                    let (minus, plus) = [(127, 1), (63, 65), (65, 1)][m.format as usize];
                    for (title, raw) in [
                        ("Turn −", [176, 16, minus]),
                        ("Turn +", [176, 16, plus]),
                        ("Note 36", [144, 36, 127]),
                        ("Note 37", [144, 37, 127]),
                        ("CC 38", [176, 38, 127]),
                    ] {
                        if ui.button(title).clicked() {
                            if raw[1] == 16 {
                                c.session.receive(&[raw], false);
                            } else {
                                c.session.receive(&[raw, [raw[0], raw[1], 0]], false);
                            }
                        }
                    }
                });
                ui.weak("Test controls use channel 1 and CC 16. Choose Learn, then try a button. No photos are edited.");
            }
            if !c.session.last.is_empty() {
                ui.weak(format!("Received   {}", c.session.last));
            }
            ui.label(&c.session.note);
            if !demo {
                ui.horizontal_wrapped(|ui| {
                    if live {
                        if ui.button("Stop live MIDI").clicked() {
                            self.queued = None;
                            c.pause("Live input stopped. Test the dial to resume.");
                        }
                    } else {
                        if ui
                            .add_enabled(
                                c.session.learning().is_none(),
                                Button::new("Save for this input"),
                            )
                            .clicked()
                        {
                            c.save()
                        }
                        if ui
                            .add_enabled(
                                !self.safe_mode && self.panel.linked() && c.session.can_enable(),
                                Button::new("Enable live MIDI"),
                            )
                            .clicked()
                        {
                            c.invalidate();
                            c.session.enable();
                        }
                        let [minus, plus] = c.session.directions();
                        ui.weak(format!(
                            "Tested    − {}    + {}",
                            if minus { "yes" } else { "no" },
                            if plus { "yes" } else { "no" }
                        ));
                    }
                });
                ui.weak(if self.safe_mode {
                    "Live MIDI is unavailable in safe mode."
                } else if cfg!(target_os = "linux") {
                    "Live input requires a linked selection and the main editor in focus."
                } else {
                    "Live input requires a linked selection and Lightroom Classic in front."
                });
            }
        });
    }
}

impl App {
    pub fn window_focused(ctx: &Context, id: ViewportId) -> bool {
        ctx.input(|i| {
            if id == ViewportId::ROOT {
                i.focused
            } else {
                i.raw
                    .viewports
                    .get(&id)
                    .is_some_and(|v| v.focused == Some(true) && !v.close_requested())
            }
        })
    }
    fn cancel_child_edits(&mut self) {
        self.input.clear();
        if self
            .queued
            .as_ref()
            .is_some_and(|e| e.owner != ViewportId::ROOT)
        {
            self.queued = None;
        }
    }
    pub fn detached_panels(&mut self, ctx: &Context) {
        if self.page != Page::Edit || self.profile.view.count() == 0 {
            return;
        }
        let blocked = self.radial || self.configure || self.menu_draft.is_some();
        for (i, key) in self.ids().iter().enumerate() {
            if !self.profile.view.detached(i) {
                continue;
            }
            let id = ViewportId::from_hash_of(("row", self.profile.view.key(), key));
            let name = label(key);
            let mut close = false;
            self.origin = id;
            let mut builder = ViewportBuilder::default()
                .with_title(format!("Huefletch • {name}"))
                .with_always_on_top()
                .with_inner_size([542., 112.])
                .with_min_inner_size([494., 112.]);
            if !ctx.input(|inp| inp.raw.viewports.contains_key(&id))
                && let Some(rect) = ctx.input(|inp| inp.viewport().inner_rect)
            {
                builder = builder.with_position(
                    rect.min
                        + vec2(
                            (rect.width() - 552.).max(0.),
                            160. + i as f32 * ((rect.height() - 300.) / 5.).clamp(40., 130.),
                        ),
                );
            }
            ctx.show_viewport_immediate(id, builder, |ctx, class| {
                if class == ViewportClass::Embedded
                    || ctx.input(|inp| inp.viewport().close_requested())
                {
                    close = true;
                    return;
                }
                if ctx.input(|inp| inp.focused) && !blocked {
                    self.focused_input(ctx, Some(i));
                }
                CentralPanel::default().show(ctx, |ui| {
                    ui.push_id(id, |ui| {
                        let ready = self.offline() || self.panel.linked();
                        ui.horizontal(|ui| {
                            ui.strong(self.panel_title());
                            if self.offline() {
                                ui.weak("Practice");
                            } else if self.panel.linked() {
                                ui.colored_label(accent(ui), "Linked");
                            } else {
                                ui.weak("Link in the main editor");
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                close = ui.button("Dock").clicked();
                                if self.panel.linked() && ui.button("Unlink").clicked() {
                                    self.unlink();
                                }
                                ui.add_enabled(
                                    !blocked && ready,
                                    egui::Checkbox::new(&mut self.profile.coarse, "Coarse"),
                                );
                            });
                        });
                        ui.separator();
                        ui.add_enabled_ui(
                            !blocked && (self.offline() || self.panel.linked()),
                            |ui| {
                                self.slider(ui, i, key);
                            },
                        );
                    });
                });
            });
            self.origin = ViewportId::ROOT;
            if close {
                self.profile.view.toggle(i);
                self.cancel_child_edits();
            }
        }
    }
}

#[derive(Default)]
pub struct SetupBrowser {
    named: huefletch::setups::Setups,
    previous: Option<Profile>,
    draft: String,
    confirm: Option<String>,
    error: Option<String>,
}
impl App {
    fn open_setups(&mut self) {
        if self.safe_mode {
            return;
        }
        self.setups.confirm = None;
        self.setups.error = None;
        match (huefletch::setups::Setups::load(), storage::previous()) {
            (Ok(named), Ok(previous)) => {
                self.setups.named = named;
                self.setups.previous = previous;
            }
            (Err(e), _) | (_, Err(e)) => self.setups.error = Some(e.to_string()),
        }
    }
    fn switch_setup(&mut self, ctx: &Context, next: Profile) {
        if self.panel.busy() || self.queued.is_some() || self.safe_mode {
            return;
        }
        if let Err(e) = storage::switch(&self.profile, &next) {
            self.info = e.to_string();
            return;
        }
        self.unlink();
        self.floating = false;
        self.setups.previous = Some(std::mem::replace(&mut self.profile, next));
        self.controller.changed_profile(&self.profile);
        self.focus = 0;
        self.setups.confirm = None;
        self.page = Page::Edit;
        theme(ctx, self.profile.light);
        self.info = "Setup applied. Restore the previous setup from Setups.".into();
    }
    fn setup_browser(&mut self, ui: &mut Ui) {
        title(
            ui,
            "Setups",
            "Save the current layout, detached sliders, keys, steps, menus and appearance together.",
        );
        if self.safe_mode {
            ui.weak("Restart without safe mode to manage saved setups.");
            return;
        }
        if let Some(error) = &self.setups.error {
            ui.label(format!("Saved setups could not be opened. {error}"));
            if ui.button("Retry").clicked() {
                self.open_setups()
            }
            return;
        }
        let ready = !self.panel.busy() && self.queued.is_none();
        let mut apply = None;
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong("Current setup");
                ui.weak(summary(&self.profile));
            });
            ui.horizontal_wrapped(|ui| {
                let count = self.setups.named.entries().count();
                ui.add(
                    TextEdit::singleline(&mut self.setups.draft)
                        .char_limit(32)
                        .desired_width(240.)
                        .hint_text("Setup name"),
                );
                if ui
                    .add_enabled(
                        !self.setups.draft.trim().is_empty() && count < huefletch::setups::LIMIT,
                        Button::new("Save as new"),
                    )
                    .clicked()
                {
                    match self.setups.named.save_as(&self.setups.draft, &self.profile) {
                        Ok(()) => {
                            self.setups.draft.clear();
                            self.setups.confirm = None;
                            self.info = "Setup saved".into();
                        }
                        Err(e) => self.info = e.to_string(),
                    }
                }
                ui.weak(format!("{count} of {} saved", huefletch::setups::LIMIT));
            });
        });
        ui.add_space(6.);
        if ready {
            ui.weak("Applying a setup unlinks the selection and saves your current settings for one-step undo.");
        } else {
            ui.weak("Wait for Lightroom to finish the current request before switching.");
        }
        if let Some(previous) = &self.setups.previous {
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong("Previous setup");
                    ui.weak(summary(previous));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add_enabled(ready, Button::new("Restore")).clicked() {
                            apply = Some(previous.clone())
                        }
                    });
                });
            });
        }
        ui.add_space(6.);
        caption(ui, "SAVED SETUPS");
        if self.setups.named.entries().next().is_none() {
            ui.weak("Enter a name above to save your first setup.");
        }
        let mut remove = None;
        for (name, p) in self.setups.named.entries() {
            ui.push_id(name, |ui| {
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.strong(name);
                            ui.weak(summary(p));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if self.setups.confirm.as_ref() == Some(name) {
                                if ui.button("Delete copy").clicked() {
                                    remove = Some(name.clone())
                                }
                                if ui.button("Cancel").clicked() {
                                    self.setups.confirm = None;
                                }
                            } else {
                                if ui.add_enabled(ready, Button::new("Apply")).clicked() {
                                    apply = Some(p.clone())
                                }
                                if ui.button("Delete…").clicked() {
                                    self.setups.confirm = Some(name.clone());
                                }
                            }
                        });
                    });
                    ui.collapsing("Review layouts", |ui| {
                        for (i, title) in p.titles.iter().enumerate() {
                            ui.strong(title);
                            ui.label(
                                p.slot(i)
                                    .iter()
                                    .map(|k| label(k))
                                    .collect::<Vec<_>>()
                                    .join(" · "),
                            );
                        }
                    });
                });
            });
        }
        if let Some(name) = remove {
            self.info = show_result(self.setups.named.delete(&name), |_| {
                "Saved copy deleted".into()
            });
            self.setups.confirm = None;
        } else if let Some(next) = apply {
            self.switch_setup(ui.ctx(), next);
        }
    }
}
fn summary(p: &Profile) -> String {
    format!(
        "{}  ·  {} detached overall  ·  {} keys  ·  {}×",
        p.view.title(p),
        p.view.count(),
        p.keys.len() + p.increase.len() + p.decrease.len(),
        p.step
    )
}

impl App {
    pub fn app_shortcuts(&mut self, ctx: &Context) {
        if self.test_input {
            return;
        }
        if ctx.wants_keyboard_input()
            || self.radial
            || self.configure
            || self.menu_draft.is_some()
            || !ctx.input(|i| i.focused)
        {
            return;
        }
        if self.page == Page::Edit {
            let space = self.layout().0;
            let picked = self
                .profile
                .workspace_keys
                .get(space.name())
                .and_then(|keys| {
                    ctx.input(|input| {
                        input.events.iter().find_map(|e| {
                            let Event::Key {
                                key,
                                pressed: true,
                                repeat: false,
                                modifiers,
                                ..
                            } = e
                            else {
                                return None;
                            };
                            if modifiers.ctrl || modifiers.command || modifiers.alt {
                                return None;
                            }
                            let key = format!(
                                "{}{}",
                                if modifiers.shift { "Shift+" } else { "" },
                                key.name()
                            );
                            keys.iter()
                                .find(|(_, s)| **s == key)
                                .map(|(cmd, _)| cmd.clone())
                        })
                    })
                });
            if let Some(cmd) = picked {
                self.workspace_action(space, &cmd);
                return;
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::Num1)) {
            self.unlink();
            self.page = Page::Export;
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::Num2)) {
            self.unlink();
            self.floating = false;
            self.page = Page::Studio;
        } else if self.page == Page::Export
            && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::E))
        {
            self.export_preset()
        }
    }
    pub fn draw_readout(&mut self, ctx: &Context) {
        let Some((key, since, outside)) = self.readout.as_ref() else {
            return;
        };
        if since.elapsed() > Duration::from_millis(1100)
            || !self.profile.shortcuts.hud
            || self.page != Page::Edit && !*outside
        {
            self.readout = None;
            return;
        }
        let Some(r) = self.reading(key) else { return };
        let scale = self.profile.shortcuts.hud_scale;
        let name = label(key);
        let fraction =
            ((r.value - r.minimum) / (r.maximum - r.minimum).max(0.001)).clamp(0., 1.) as f32;
        let draw = |ui: &mut Ui| {
            ui.set_width(236. * scale);
            ui.horizontal(|ui| {
                ui.label(RichText::new(name).size(14. * scale).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{:+.2}", r.value))
                            .size(16. * scale)
                            .monospace()
                            .color(accent(ui)),
                    );
                });
            });
            ui.add(
                ProgressBar::new(fraction)
                    .desired_height(5. * scale)
                    .fill(accent(ui)),
            );
        };
        if *outside {
            #[cfg(any(target_os = "macos", windows))]
            if native::classic_frontmost() {
                ctx.show_viewport_immediate(
                    ViewportId::from_hash_of("live-readout"),
                    ViewportBuilder::default()
                        .with_title("Huefletch readout")
                        .with_active(false)
                        .with_mouse_passthrough(true)
                        .with_decorations(false)
                        .with_resizable(false)
                        .with_window_level(WindowLevel::AlwaysOnTop)
                        .with_inner_size(vec2(265. * scale, 68. * scale))
                        .with_position(pos2(45., 72.)),
                    |ctx, class| {
                        if class != ViewportClass::Embedded {
                            CentralPanel::default().show(ctx, draw);
                        }
                    },
                );
            }
        } else if !self.radial && !self.configure {
            Area::new(Id::new("readout"))
                .interactable(false)
                .order(Order::Foreground)
                .anchor(Align2::RIGHT_BOTTOM, vec2(-22., -46.))
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, draw);
                });
        }
        ctx.request_repaint_after(Duration::from_millis(80));
    }
}
