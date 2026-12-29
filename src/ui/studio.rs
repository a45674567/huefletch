use super::*;
use huefletch::studio::{self, Book, COMMANDS, DATA, Group, Mode, Recipe};
use std::path::Path;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Tool(Group),
    Actions,
    Files,
}
pub struct State {
    tab: Tab,
    pub(super) book: Book,
    previous: Option<Book>,
    error: Option<String>,
    recipe: Recipe,
    selected: String,
    filter: String,
    named: String,
    channel: usize,
    mixer: usize,
    sample: [u8; 3],
    zone: usize,
    drag: Option<Pos2>,
    wheel: ScrollSteps,
    slider: String,
    query: String,
    command: String,
    hotkey: String,
    requested: Option<String>,
    verified: bool,
    delete: bool,
    preset: String,
    preset_query: String,
    pin: String,
    amount: Option<(String, f64, f64)>,
    section: &'static str,
    import: String,
    pad_key: String,
    candidate: Option<Book>,
}
impl State {
    pub fn new(private: bool) -> Self {
        let mut error = None;
        let book = if private {
            Book::default()
        } else {
            Book::saved().unwrap_or_else(|e| {
                error = Some(e.to_string());
                Book::default()
            })
        };
        Self {
            tab: Tab::Tool(Group::Sliders),
            book,
            previous: None,
            error,
            recipe: Recipe::example(0),
            selected: DATA.recipe[0].clone(),
            filter: DATA.filters[0].clone(),
            named: String::new(),
            slider: "Exposure".into(),
            channel: 0,
            mixer: 0,
            sample: [240, 120, 40],
            zone: 0,
            drag: None,
            wheel: ScrollSteps::default(),
            query: String::new(),
            command: "viewGrid".into(),
            hotkey: "G".into(),
            requested: None,
            verified: false,
            delete: false,
            preset: String::new(),
            preset_query: String::new(),
            pin: String::new(),
            amount: None,
            section: "All",
            import: String::new(),
            pad_key: String::new(),
            candidate: None,
        }
    }
    pub fn review(&mut self, index: usize) {
        self.tab = [
            Tab::Tool(Group::Sliders),
            Tab::Tool(Group::Recipe),
            Tab::Tool(Group::Filters),
            Tab::Actions,
            Tab::Tool(Group::Grade(0)),
            Tab::Tool(Group::Mixer(0)),
            Tab::Tool(Group::Crop),
        ][index];
    }
    pub fn clear(&mut self) {
        self.drag = None;
        self.wheel.focus(None);
        self.verified = false;
        self.delete = false;
        self.requested = None;
        self.amount = None;
        self.candidate = None;
    }
}
fn pretty(id: &str) -> String {
    let mut label = String::new();
    for c in id.chars() {
        if !label.is_empty() && (c.is_uppercase() || c.is_ascii_digit()) {
            label.push(' ');
        }
        if label.is_empty() {
            label.push(c.to_ascii_uppercase())
        } else {
            label.push(c)
        }
    }
    label.replace("by ", " × ").replace("  ", " ")
}
fn tool_name(id: &str) -> String {
    let (prefix, key) = id.split_once('/').unwrap_or(("", id));
    match prefix {
        "aiSelection" => format!("AI · {}", pretty(key)),
        "rangeMask" => format!("{} range", pretty(key)),
        _ => pretty(key),
    }
}
impl App {
    pub fn leave_studio(&mut self) {
        self.unlink();
    }
    fn commit_book(&mut self, next: Book, msg: &str) {
        if self.safe_mode || self.studio.error.is_some() {
            self.info =
                "Studio storage is unavailable. Check safe mode or the saved Studio file.".into();
            return;
        }
        match next.save() {
            Ok(()) => {
                self.studio.previous = Some(std::mem::replace(&mut self.studio.book, next));
                self.studio.clear();
                self.info = msg.into()
            }
            Err(e) => self.info = e.to_string(),
        }
    }
    pub fn studio_ui(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.heading("Studio");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        self.panel.online && !self.panel.busy(),
                        Button::new("Check support"),
                    )
                    .clicked()
                {
                    self.leave_studio();
                    self.info.clear();
                    self.panel.probe();
                }
                if self.panel.active_group().is_some() && ui.button("Unlink").clicked() {
                    self.unlink();
                }
            });
        });
        ui.add_space(4.);
        ui.horizontal_wrapped(|ui| {
            for (tab, name) in [
                (Tab::Tool(Group::Sliders), "Sliders"),
                (Tab::Tool(Group::Mono), "B&W"),
                (Tab::Tool(Group::Crop), "Crop"),
                (Tab::Tool(Group::Recipe), "Masks"),
                (Tab::Tool(Group::Filters), "Filters"),
                (Tab::Actions, "Actions"),
                (Tab::Tool(Group::Grade(self.studio.zone)), "Color"),
                (Tab::Files, "Files"),
                (Tab::Tool(Group::Mixer(self.studio.mixer)), "Mixer"),
            ] {
                if ui.selectable_label(self.studio.tab == tab, name).clicked()
                    && self.studio.tab != tab
                {
                    self.leave_studio();
                    self.studio.tab = tab;
                    self.studio.query.clear();
                    self.info.clear();
                }
            }
        });
        ui.separator();
        if let Some(e) = &self.studio.error {
            ui.label(format!(
                "Studio file could not be read. Saving is disabled. {e}"
            ));
        }
        if let Some(values) = self.panel.capture.take() {
            self.studio.recipe.values = values;
            self.studio.recipe.mode = Mode::Replace;
            self.studio.recipe.name.clear();
            self.studio.selected = "Custom".into();
            self.studio.verified = false;
        }
        if self.panel.busy() {
            ui.weak("Waiting for Lightroom…");
        } else if self.offline() {
            ui.weak("Connect to Lightroom Classic to link these tools. You can edit recipes and shortcuts offline.");
        } else {
            ui.label(&self.panel.note);
        }
        ui.add_space(4.);
        match self.studio.tab {
            Tab::Tool(group) => {
                let live = self.panel.active_group() == Some(group);
                if !live {
                    self.studio.verified = false;
                }
                let ready = live && !self.panel.busy();
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(group.title());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if live {
                                ui.colored_label(accent(ui), "Linked");
                            } else {
                                let button = match group {
                                    Group::Filters => "Link source",
                                    Group::Recipe => "Link selected mask",
                                    _ => "Link selection",
                                };
                                if ui
                                    .add_enabled(
                                        self.panel.online
                                            && !self.panel.busy()
                                            && group.supports(self.panel.space, false),
                                        Button::new(button),
                                    )
                                    .clicked()
                                {
                                    self.info.clear();
                                    self.panel.studio_link(group, None)
                                }
                            }
                        });
                    });
                    ui.weak(match group{
                        Group::Grade(_)=>"Select one photo in Develop. Drag across the pad to change hue and saturation on release.",
                        Group::Filters=>"Open Library. Filters apply to the linked source and can change which photos are visible.",
                        Group::Recipe=>"Select a finished mask in Develop, or create one and finish it in Classic.",
                        Group::Mixer(_)=>"Choose an axis, link a photo and select a channel. Pick a color to choose the nearest channel.",
                        Group::Mono=>"Select one black and white photo in Develop. The host checks the conversion on each edit.",
                        Group::Crop=>"Open Crop on a single photo. Adjust edges on an unrotated crop.",
                        Group::Sliders=>"Select one photo in Develop and close Masking. Each step changes the photo immediately.",
                    });
                });
                ui.add_space(6.);
                match group {
                    Group::Grade(i) => self.grade_ui(ui, i, ready),
                    Group::Filters => self.filter_ui(ui, ready),
                    Group::Recipe => self.recipe_ui(ui, ready),
                    Group::Sliders | Group::Mono | Group::Mixer(_) => {
                        self.control_ui(ui, group, ready)
                    }
                    Group::Crop => self.crop_ui(ui, ready),
                }
            }
            Tab::Actions => self.actions_ui(ui),
            Tab::Files => self.studio_files(ui),
        }
    }
    fn filter_ui(&mut self, ui: &mut Ui, ready: bool) {
        card(ui, |ui| {
            for (heading, items) in [
                ("FLAG AND EDIT STATUS", 0..5),
                ("MINIMUM RATING", 5..10),
                ("COLOR LABEL", 10..15),
                ("TYPE AND PRESET", 15..20),
            ] {
                caption(ui, heading);
                ui.horizontal_wrapped(|ui| {
                    for key in &DATA.filters[items] {
                        let title = if key == "1 stars" { "1 star" } else { key };
                        ui.selectable_value(&mut self.studio.filter, key.clone(), title);
                    }
                });
            }
            let named = self.studio.filter == "Named preset";
            if named {
                ui.add(
                    TextEdit::singleline(&mut self.studio.named)
                        .desired_width(320.)
                        .hint_text("Exact Library filter preset name")
                        .char_limit(128),
                );
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        ready && (!named || !self.studio.named.trim().is_empty()),
                        Button::new(format!("Apply  ·  {}", self.studio.filter)),
                    )
                    .clicked()
                {
                    self.panel.filter(&self.studio.filter, &self.studio.named)
                }
                if ui
                    .add_enabled(ready, Button::new("Restore previous filter"))
                    .clicked()
                {
                    self.panel.filter("Restore", "")
                }
            });
            ui.weak(
                "Restore works only if the Library source and the applied filter are unchanged.",
            );
        });
    }
    fn control_ui(&mut self, ui: &mut Ui, group: Group, ready: bool) {
        let mono = group != Group::Sliders;
        if let Group::Mixer(axis) = group {
            let mut selected = axis;
            ui.horizontal_wrapped(|ui| {
                for i in 0..3 {
                    ui.selectable_value(&mut selected, i, Group::Mixer(i).name());
                }
                ui.separator();
                ui.label("Sample");
                if ui.color_edit_button_srgb(&mut self.studio.sample).changed()
                    && let Some(c) = studio::nearest_channel(self.studio.sample)
                {
                    self.studio.channel = c
                }
            });
            if axis != selected {
                self.unlink();
                self.studio.mixer = selected;
                self.studio.tab = Tab::Tool(Group::Mixer(selected));
                return;
            }
        }
        card(ui, |ui| {
            if mono {
                ui.horizontal_wrapped(|ui| {
                    for (i, color) in COLORS.iter().enumerate() {
                        ui.selectable_value(&mut self.studio.channel, i, *color);
                    }
                });
            }
            let key = if matches!(group, Group::Mixer(_)) {
                format!("{}Adjustment{}", group.name(), COLORS[self.studio.channel])
            } else if mono {
                format!("GrayMixer{}", COLORS[self.studio.channel])
            } else {
                self.studio.slider.clone()
            };
            let Some(p) = param(&key) else { return };
            let choice = if mono {
                COLORS[self.studio.channel]
            } else {
                &key
            };
            ui.heading(&p.label);
            ui.add_enabled_ui(ready, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let step = self.profile.increments(p);
                    for d in [-step[1], -step[0], step[0], step[1]] {
                        let d = d.clamp(-p.max_delta.min(20.), p.max_delta.min(20.));
                        if ui.button(format!("{d:+}")).clicked() {
                            self.panel.move_control(choice, d, false)
                        }
                    }
                    if ui.button("Reset slider").clicked() {
                        self.panel.move_control(choice, 0., true)
                    }
                });
            });
            let delta = self.studio.pad(ui, &self.profile, ready, &key, false);
            if let Some([x, _, z]) = delta {
                let ticks = if z != 0. { z } else { x };
                let step = self.profile.increments(p)[usize::from(self.profile.coarse)];
                let limit = 20f64.min(p.max_delta);
                self.panel
                    .move_control(choice, (ticks * step).clamp(-limit, limit), false)
            }
            if !mono {
                ui.separator();
                ui.add(
                    TextEdit::singleline(&mut self.studio.query)
                        .hint_text("Find a slider or section")
                        .desired_width(350.),
                );
                let q = self.studio.query.to_lowercase();
                ScrollArea::vertical()
                    .id_salt("studio-list")
                    .max_height(205.)
                    .show(ui, |ui| {
                        for p in studio::sliders().filter(|p| {
                            format!("{} {} {}", p.section, p.label, p.id)
                                .to_lowercase()
                                .contains(&q)
                        }) {
                            ui.selectable_value(
                                &mut self.studio.slider,
                                p.id.clone(),
                                format!("{}   /   {}", p.section, p.label),
                            );
                        }
                    });
            }
        });
    }
    fn crop_ui(&mut self, ui: &mut Ui, ready: bool) {
        card(ui, |ui| {
            ui.strong("Resize from an edge or corner");
            ui.weak("Move the chosen edge inward or outward by one percent. Lightroom keeps the aspect ratio.");
            ui.add_enabled_ui(ready, |ui| {
                Grid::new("handles").num_columns(3).show(ui, |ui| {
                    for (i, (name, x, y)) in [
                        ("NW", -1., -1.),
                        ("N", 0., -1.),
                        ("NE", 1., -1.),
                        ("W", -1., 0.),
                        ("Zoom", 0., 1.),
                        ("E", 1., 0.),
                        ("SW", -1., 1.),
                        ("S", 0., 1.),
                        ("SE", 1., 1.),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        ui.horizontal(|ui| {
                            ui.add_sized([50., 24.], Label::new(name));
                            for (text, m) in [("−", -1.), ("+", 1.)] {
                                if ui.button(text).clicked() {
                                    self.panel.crop_move(name, m * x, m * y, 0.)
                                }
                            }
                        });
                        if i % 3 == 2 {
                            ui.end_row()
                        }
                    }
                });
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    for (name, x, y, z) in [
                        ("Left", -1., 0., 0.),
                        ("Right", 1., 0., 0.),
                        ("Up", 0., -1., 0.),
                        ("Down", 0., 1., 0.),
                        ("−0.1°", 0., 0., -1.),
                        ("+0.1°", 0., 0., 1.),
                    ] {
                        if ui.button(name).clicked() {
                            self.panel
                                .crop_move(if z == 0. { "Pan" } else { "Rotate" }, x, y, z)
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for handle in &DATA.crop[11..] {
                        if ui.button(handle).clicked() {
                            self.panel.crop_move(handle, 0., 0., 0.)
                        }
                    }
                });
            });
        });
        if let Some([x, y, z]) = self.studio.pad(ui, &self.profile, ready, "Pan", true) {
            if z != 0. {
                self.panel.crop_move("Zoom", 0., z, 0.)
            } else {
                self.panel.crop_move("Pan", x, -y, 0.)
            }
        }
    }

    fn recipe_ui(&mut self, ui: &mut Ui, ready: bool) {
        let busy = self.panel.busy();
        let mut save = false;
        let mut remove = false;
        card(ui, |ui| {
            let original = self.studio.selected.clone();
            let tool = self.studio.recipe.tool.clone();
            let mode = self.studio.recipe.mode;
            ui.add_enabled_ui(!busy,|ui|{
                ui.horizontal_wrapped(|ui|{
                    ComboBox::from_id_salt("recipe").selected_text(&original).width(165.).show_ui(ui,|ui|{
                        for (i,name) in DATA.recipe.iter().enumerate(){
                            if ui.selectable_label(&original==name,name).clicked(){
                                self.studio.recipe=Recipe::example(i);
                                self.studio.selected=name.clone()
                            }
                        }
                        for r in &self.studio.book.recipes{
                            if ui.selectable_label(original==r.name,&r.name).clicked(){
                                self.studio.recipe=r.clone();
                                self.studio.selected=r.name.clone();
                            }
                        }
                    });
                    ComboBox::from_id_salt("brush").width(155.).selected_text(tool_name(&self.studio.recipe.tool)).show_ui(ui,|ui|{
                        for name in &DATA.tools{ui.selectable_value(&mut self.studio.recipe.tool,name.clone(),tool_name(name));}
                    });
                    ui.selectable_value(&mut self.studio.recipe.mode,Mode::Add,"Add");
                    ui.selectable_value(&mut self.studio.recipe.mode,Mode::Replace,"Replace");
                });
                if original!=self.studio.selected || tool!=self.studio.recipe.tool{
                    self.unlink();self.studio.clear();
                }
                let values=&mut self.studio.recipe.values;
                let mut drop_key=None;
                let mut edited=false;
                ScrollArea::vertical().id_salt("local-values").max_height(145.).show(ui,|ui|{
                    for (id,v) in values.iter_mut(){
                        ui.horizontal(|ui|{
                            ui.add_sized([160.,30.],Label::new(label(id)).truncate());
                            edited|=ui.add(DragValue::new(v).speed(if id.ends_with("Exposure"){0.01}else{1.}).range(-10000.0..=10000.0).max_decimals(4)).changed();
                            if ui.button("Remove").clicked(){drop_key=Some(id.clone());}
                        });
                    }
                });
                if let Some(k)=drop_key{values.remove(&k);edited=true;}
                ui.horizontal_wrapped(|ui|{
                    ui.add_enabled_ui(values.len()<18,|ui|{
                        ComboBox::from_id_salt("local-add").selected_text("Add local slider").show_ui(ui,|ui|{
                            for p in CATALOG.iter().filter(|p|p.scope=="develop" && p.id.starts_with("local_")){
                                if !values.contains_key(&p.id) && ui.selectable_label(false,&p.label).clicked(){
                                    values.insert(p.id.clone(),0.);edited=true;
                                }
                            }
                        });
                    });
                    ui.weak(format!("{} of 18",values.len()));
                });
                if edited || self.studio.recipe.mode!=mode{self.studio.verified=false;}
                ui.separator();
                let valid=studio::local(values);
                if ready && self.panel.active_group()==Some(Group::Recipe){
                    ui.checkbox(&mut self.studio.verified,"I finished the mask and verified the selection in Lightroom");
                    ui.add_enabled_ui(valid && self.studio.verified,|ui|{
                        ui.horizontal_wrapped(|ui|{
                            if ui.button("Read listed values").clicked(){self.panel.recipe(&self.studio.recipe,true);}
                            if primary(ui,"Apply to mask").clicked(){self.panel.recipe(&self.studio.recipe,false);}
                        });
                    });
                }else{
                    let can_create=self.panel.online && Group::Recipe.supports(self.panel.space,true);
                    ui.add_enabled_ui(can_create,|ui|{
                        if self.studio.requested.is_some(){
                            ui.horizontal_wrapped(|ui|{
                                if ui.button(format!("Create {} on selected photo",tool_name(&self.studio.recipe.tool))).clicked(){
                                    self.studio.clear();self.info.clear();
                                    self.panel.studio_link(Group::Recipe,Some(&self.studio.recipe.tool));
                                }
                                if ui.button("Cancel").clicked(){self.studio.requested=None;}
                            });
                        }else if ui.button("Create mask in Lightroom…").clicked(){self.studio.requested=Some("create".into())}
                    });
                }
                ui.weak("Add adjusts current values. Replace sets exact values. Check History after interrupted edits.");
                ui.separator();
                ui.horizontal_wrapped(|ui|{
                    if ui.add(TextEdit::singleline(&mut self.studio.recipe.name).hint_text("New recipe name").desired_width(175.).char_limit(48)).changed(){self.studio.delete=false;}
                    save=ui.add_enabled(self.studio.recipe.valid(),Button::new("Save as new")).clicked();
                    if self.studio.book.recipes.iter().any(|r|r.name==self.studio.selected){
                        if self.studio.delete{
                            remove=ui.button(format!("Delete {}",self.studio.selected)).clicked();
                            if ui.button("Cancel").clicked(){self.studio.delete=false}
                        }else if ui.button("Delete saved…").clicked(){self.studio.delete=true}
                    }
                });
            });
        });
        if save || remove {
            let mut next = self.studio.book.clone();
            if save {
                next.recipes.push(self.studio.recipe.clone());
            } else {
                next.recipes.retain(|r| r.name != self.studio.selected);
            }
            self.commit_book(
                next,
                if save {
                    "Recipe saved"
                } else {
                    "Recipe removed"
                },
            );
            if self
                .studio
                .book
                .recipes
                .iter()
                .any(|r| r.name == self.studio.recipe.name)
            {
                self.studio.selected = self.studio.recipe.name.clone();
            } else if remove {
                self.studio.selected = "Custom".into();
                self.studio.recipe.name.clear();
            }
        }
    }
    fn actions_ui(&mut self, ui: &mut Ui) {
        let ready = self.panel.online && self.panel.space != Space::Offline && !self.panel.busy();
        if ready && !ui.ctx().wants_keyboard_input() && self.studio.requested.is_none() {
            ui.input(|input| {
                if !input.focused || !input.modifiers.is_none() {
                    return;
                }
                for e in &input.events {
                    if let Event::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        modifiers,
                        ..
                    } = e
                        && modifiers.is_none()
                        && let Some(command) = self.studio.book.shortcuts.get(key.symbol_or_name())
                    {
                        self.studio.requested = Some(command.clone());
                        break;
                    }
                }
            });
        }
        if let Some(cmd) = self.studio.requested.clone() {
            card(ui, |ui| {
                ui.strong(format!(
                    "Run {} on the active Lightroom selection?",
                    pretty(&cmd)
                ));
                ui.horizontal(|ui| {
                    if ui.add_enabled(ready, Button::new("Run action")).clicked() {
                        self.studio.requested = None;
                        self.info.clear();
                        self.panel.run_command(&cmd);
                    }
                    if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        self.studio.requested = None;
                    }
                });
            });
            return;
        }
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading(pretty(&self.studio.command));
                if ui.add_enabled(ready, Button::new("Run…")).clicked() {
                    self.studio.requested = Some(self.studio.command.clone());
                }
            });
            ui.weak("Shortcuts work only on this page. Review the current selection before confirming an action.");
            let mut change = None;
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("action-key")
                    .width(55.)
                    .selected_text(&self.studio.hotkey)
                    .show_ui(ui, |ui| {
                        for k in ('A'..='Z').chain('0'..='9') {
                            ui.selectable_value(
                                &mut self.studio.hotkey,
                                k.to_string(),
                                k.to_string(),
                            );
                        }
                    });
                let used = self.studio.book.shortcuts.get(&self.studio.hotkey);
                if ui
                    .button(if used.is_some() {
                        "Reassign key"
                    } else {
                        "Assign key"
                    })
                    .clicked()
                {
                    change = Some(true)
                }
                if let Some(c) = used {
                    if ui.button("Clear key").clicked() {
                        change = Some(false)
                    }
                    ui.weak(format!("Currently {}", pretty(c)));
                }
            });
            if let Some(set) = change {
                let mut next = self.studio.book.clone();
                next.shortcuts.remove(&self.studio.hotkey);
                if set {
                    next.shortcuts
                        .insert(self.studio.hotkey.clone(), self.studio.command.clone());
                }
                self.commit_book(next, "Studio shortcut saved");
            }
            ui.separator();
            ui.add(
                TextEdit::singleline(&mut self.studio.query)
                    .hint_text("Find a Studio action")
                    .desired_width(320.),
            );
            let q = self.studio.query.to_lowercase();
            ScrollArea::vertical()
                .id_salt("action-choices")
                .max_height(235.)
                .show(ui, |ui| {
                    for &id in COMMANDS.iter() {
                        let title = pretty(id);
                        if !title.to_lowercase().contains(&q) && !id.to_lowercase().contains(&q) {
                            continue;
                        }
                        let keys = self
                            .studio
                            .book
                            .shortcuts
                            .iter()
                            .filter_map(|(k, v)| (v == id).then_some(k.as_str()))
                            .collect::<Vec<_>>()
                            .join(", ");
                        if ui
                            .selectable_label(
                                self.studio.command == id,
                                format!("{title}    {keys}"),
                            )
                            .clicked()
                        {
                            self.studio.command = id.into()
                        }
                    }
                });
        });
    }
    fn studio_files(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            ui.strong("Studio library");
            let b = &self.studio.book;
            ui.label(format!(
                "Recipes  {}    ·    Preset pins  {}    ·    Local shortcuts  {}",
                b.recipes.len(),
                b.pins.len(),
                b.shortcuts.len()
            ));
            ui.weak("Choose all or part of a schema 1 Studio profile. Preset files stay in Lightroom. The previous library can be restored until you quit or save another change.");
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("studio-sections")
                    .width(120.)
                    .selected_text(self.studio.section)
                    .show_ui(ui, |ui| {
                        for s in Book::SECTIONS {
                            if ui
                                .selectable_value(&mut self.studio.section, s, s)
                                .changed()
                            {
                                self.studio.candidate = None;
                            }
                        }
                    });
                if ui.button("Export").clicked() {
                    self.info = show_result(
                        self.studio
                            .book
                            .export(self.studio.section)
                            .and_then(|bytes| storage::export("json", &bytes)),
                        |p| format!("Saved {}", p.display()),
                    );
                }
                if let Some(previous) = self.studio.previous.clone()
                    && ui.button("Undo last change").clicked()
                {
                    self.commit_book(previous, "Studio library restored")
                }
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(
                        TextEdit::singleline(&mut self.studio.import)
                            .hint_text("Path to Studio JSON")
                            .desired_width(370.),
                    )
                    .changed()
                {
                    self.studio.candidate = None;
                }
                if ui.button("Review file").clicked() {
                    self.studio.candidate = match self
                        .studio
                        .book
                        .load_section(Path::new(self.studio.import.trim()), self.studio.section)
                    {
                        Ok(b) => Some(b),
                        Err(e) => {
                            self.info = e.to_string();
                            None
                        }
                    }
                }
            });
            if let Some(candidate) = &self.studio.candidate {
                ui.label(format!(
                    "After import you will have {} recipes, {} pins and {} shortcuts.",
                    candidate.recipes.len(),
                    candidate.pins.len(),
                    candidate.shortcuts.len()
                ));
                if ui
                    .button(format!("Import {}", self.studio.section))
                    .clicked()
                {
                    self.commit_book(candidate.clone(), "Studio library imported")
                }
            }
        });
        let mut next = self.studio.book.clone();
        let prefs = &mut next.preferences;
        let mut changed = false;
        card(ui, |ui| {
            ui.strong("Gesture preferences");
            ui.horizontal_wrapped(|ui| {
                for (speed, label) in [("8", "Fine"), ("4", "Normal"), ("2", "Fast")] {
                    changed |= ui
                        .selectable_value(&mut prefs.speed, speed.into(), label)
                        .changed();
                }
                changed |= ui.checkbox(&mut prefs.reverse, "Reverse scroll").changed();
                changed |= ui
                    .checkbox(&mut prefs.right, "Right button accelerates")
                    .changed();
                changed |= ui
                    .checkbox(&mut prefs.contrast, "High contrast pads")
                    .changed();
            });
        });
        if changed {
            self.commit_book(next, "Gesture preferences saved")
        }
    }

    pub(super) fn preset_ui(&mut self, ui: &mut Ui, matches: bool) {
        let ready = self.panel.linked() && !self.panel.busy();
        let mut updated = None;
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(matches && !self.panel.busy(), Button::new("Load presets"))
                    .clicked()
                {
                    self.studio.preset.clear();
                    self.studio.requested = None;
                    self.info.clear();
                    self.panel.query_presets()
                }
                ui.add(
                    TextEdit::singleline(&mut self.studio.preset_query)
                        .hint_text("Search group or preset")
                        .desired_width(205.),
                );
                if !self.panel.presets.is_empty() {
                    ui.weak(if self.panel.complete_presets {
                        "Complete list"
                    } else {
                        "Partial list · repair disabled"
                    });
                }
            });
            let q = self.studio.preset_query.to_lowercase();
            let title = |p: &huefletch::panel::Preset| format!("{} / {}", p.group, p.name);
            let active = self
                .panel
                .presets
                .iter()
                .find(|p| p.id == self.studio.preset)
                .cloned();
            let active_pin = self
                .studio
                .book
                .pins
                .iter()
                .find(|p| p.id == self.studio.pin)
                .cloned();
            let selected = self.studio.preset.clone();
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("preset-picker")
                    .width(270.)
                    .selected_text(
                        active
                            .as_ref()
                            .map(title)
                            .unwrap_or_else(|| "Choose preset".into()),
                    )
                    .show_ui(ui, |ui| {
                        for p in self
                            .panel
                            .presets
                            .iter()
                            .filter(|p| title(p).to_lowercase().contains(&q))
                        {
                            ui.selectable_value(&mut self.studio.preset, p.id.clone(), title(p));
                        }
                    });
                if let Some(p) = &active {
                    if ui
                        .add_enabled(
                            ready && self.panel.preset_id() != Some(&p.id),
                            Button::new("Apply preset"),
                        )
                        .clicked()
                    {
                        self.studio.amount = None;
                        self.info.clear();
                        self.panel.preset(&p.id)
                    }
                    if ui
                        .add_enabled(
                            !self.studio.book.pins.iter().any(|pin| pin.id == p.id),
                            Button::new("Pin"),
                        )
                        .clicked()
                    {
                        let mut next = self.studio.book.clone();
                        next.pins.push(p.clone());
                        self.studio.pin = p.id.clone();
                        updated = Some(next);
                    }
                }
            });
            if !self.studio.book.pins.is_empty() {
                let pin_id = self.studio.pin.clone();
                ui.horizontal_wrapped(|ui| {
                    ComboBox::from_id_salt("pins")
                        .width(270.)
                        .selected_text(
                            active_pin
                                .as_ref()
                                .map(title)
                                .unwrap_or_else(|| "Pinned presets".into()),
                        )
                        .show_ui(ui, |ui| {
                            for p in &self.studio.book.pins {
                                let missing = self.panel.complete_presets
                                    && !self.panel.presets.iter().any(|v| v.id == p.id);
                                ui.selectable_value(
                                    &mut self.studio.pin,
                                    p.id.clone(),
                                    format!(
                                        "{}{}",
                                        if missing { "Missing · " } else { "" },
                                        title(p)
                                    ),
                                );
                            }
                        });
                    if let Some(pin) = &active_pin {
                        let mut next = self.studio.book.clone();
                        next.pins.retain(|item| item.id != pin.id);
                        if ui.button("Unpin").clicked() {
                            self.studio.pin.clear();
                            updated = Some(next.clone());
                        }
                        if self.panel.presets.iter().any(|p| p.id == pin.id)
                            && ui.button("Select pin").clicked()
                        {
                            self.studio.preset = pin.id.clone();
                        }
                        if let Some(p) = &active
                            && self.panel.complete_presets
                            && p.id != pin.id
                        {
                            if self.studio.requested.as_deref() == Some("pin") {
                                if ui.button("Confirm relink").clicked() {
                                    next.pins.retain(|item| item.id != p.id);
                                    next.pins.push(p.clone());
                                    self.studio.pin = p.id.clone();
                                    updated = Some(next)
                                }
                                if ui.button("Cancel").clicked() {
                                    self.studio.requested = None;
                                }
                            } else if ui.button("Relink pin…").clicked() {
                                self.studio.requested = Some("pin".into());
                            }
                        }
                    }
                });
                if self.studio.pin != pin_id {
                    self.studio.requested = None;
                }
            }
            if self.studio.preset != selected {
                self.studio.requested = None;
                self.studio.amount = None;
            }
            if let (Some(r), Some(id)) = (
                self.panel.amount_reading(),
                self.panel.preset_id().map(str::to_owned),
            ) {
                if self
                    .studio
                    .amount
                    .as_ref()
                    .is_none_or(|(applied, old, _)| *applied != id || *old != r.value)
                {
                    self.studio.amount = Some((id.clone(), r.value, r.value));
                    self.studio.verified = false;
                }
                let name = self
                    .panel
                    .presets
                    .iter()
                    .find(|p| p.id == id)
                    .map(title)
                    .unwrap_or_else(|| id.clone());
                ui.checkbox(
                    &mut self.studio.verified,
                    format!("I verified {name} and Amount in Classic"),
                );
                if let Some((_, _, draft)) = &mut self.studio.amount {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(Slider::new(draft, r.minimum..=r.maximum).text("Amount"));
                        if ui
                            .add_enabled(
                                ready && self.studio.verified && *draft != r.value,
                                Button::new("Apply amount"),
                            )
                            .clicked()
                        {
                            self.panel.set_amount(&id, *draft, true);
                            self.studio.verified = false;
                        }
                    });
                }
            } else {
                self.studio.amount = None;
                if self.panel.preset_id().is_some() {
                    ui.weak("Amount is unavailable or its adjustment window has expired.");
                }
            }
        });
        if let Some(next) = updated {
            self.commit_book(next, "Preset pins updated")
        }
    }
}

impl App {
    fn grade_ui(&mut self, ui: &mut Ui, zone: usize, ready: bool) {
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (i, name) in GRADES.iter().enumerate() {
                    if ui.selectable_label(i == zone, *name).clicked() && i != zone {
                        self.unlink();
                        self.studio.zone = i;
                        self.studio.tab = Tab::Tool(Group::Grade(i));
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui|{
                let (rect,response)=ui.allocate_exact_size(vec2(238.,220.),Sense::drag());
                let painter=ui.painter();
                let c=rect.center();
                for i in 0..120{
                    let point=|n:i32|c+Vec2::angled(n as f32*std::f32::consts::TAU/120.)*93.;
                    let color:Color32=egui::ecolor::Hsva::new(i as f32/120.,0.65,0.94,1.).into();
                    painter.line_segment([point(i),point(i+1)],Stroke::new(14_f32,color));
                }
                let ink=ui.visuals().text_color();
                for axis in [Vec2::X,Vec2::Y]{
                    painter.line_segment([c-axis*80.,c+axis*80.],Stroke::new(1_f32,ink.gamma_multiply(0.4)));
                }
                painter.circle_filled(c,4.,ink);
                let prefs=&self.studio.book.preferences;
                let fast=ui.input(|i|i.modifiers.shift || (prefs.right && i.pointer.secondary_down()));
                let factor=if fast{5}else{1};
                let active=ready && self.studio.zone==zone && ui.input(|i|i.focused && !i.modifiers.ctrl && !i.modifiers.alt && !i.modifiers.command);
                if !active{self.studio.drag=None;}
                if active && response.drag_started_by(PointerButton::Primary){
                    self.studio.drag=ui.input(|i|i.pointer.press_origin());
                }
                if let Some(start)=self.studio.drag && let Some(pos)=response.interact_pointer_pos(){
                    let travel=prefs.speed.parse::<f32>().unwrap_or(4.);
                    let axis=|n:f32|((n/travel).trunc()*factor as f32).clamp(-20.,20.) as i32;
                    let x=axis(pos.x-start.x);
                    let y=axis(start.y-pos.y);
                    painter.line_segment([start,rect.clamp(pos)],Stroke::new(2_f32,ink));
                    painter.text(c+vec2(0.,44.),Align2::CENTER_CENTER,format!("{x:+}   /   {y:+}"),FontId::monospace(14.),ink);
                    if response.drag_stopped_by(PointerButton::Primary) && active{
                        self.panel.grade(zone,[x,y,0],false);
                    }
                }
                if response.drag_stopped(){self.studio.drag=None;}
                let scroll=active && response.hovered() && self.studio.drag.is_none();
                self.studio.wheel.focus(scroll.then_some(zone));
                if scroll{
                    let mut ticks=0;
                    ui.input_mut(|input|{
                        for event in &input.events{
                            if let Event::MouseWheel{unit,delta,..}=event{
                                let y=if delta.y==0. && fast{delta.x}else{delta.y};
                                ticks+=match unit{
                                    MouseWheelUnit::Line=>self.studio.wheel.line(y,self.profile.paired_wheel),
                                    MouseWheelUnit::Point=>self.studio.wheel.point(y,self.profile.trackpad_points),
                                    _=>0,
                                };
                                input.smooth_scroll_delta=Vec2::ZERO;
                            }
                        }
                    });
                    let z=(ticks*factor*if prefs.reverse{-1}else{1}).clamp(-20,20);
                    if z!=0{self.panel.grade(zone,[0,0,z],false)}
                }
                ui.vertical(|ui|{
                    ui.strong(GRADES[zone]);
                    ui.weak("Horizontal drag changes hue. Drag up to increase saturation. Scroll for luminance.");
                    ui.add_enabled_ui(active,|ui|{
                        Grid::new("grade-axes").show(ui,|ui|{
                            for (axis,title) in ["Hue","Saturation","Luminance"].iter().enumerate(){
                                ui.label(*title);
                                for n in [-5,-1,1,5]{
                                    if ui.button(format!("{n:+}")).clicked(){
                                        let mut xyz=[0;3];xyz[axis]=n;
                                        self.panel.grade(zone,xyz,false);
                                    }
                                }
                                ui.end_row();
                            }
                        });
                        if self.studio.requested.as_deref()==Some("reset"){
                            ui.horizontal(|ui|{
                                if ui.button("Reset all three axes").clicked(){self.panel.grade(zone,[0;3],true);self.studio.requested=None;}
                                if ui.button("Cancel").clicked(){self.studio.requested=None;}
                            });
                        }else if ui.button("Reset range…").clicked(){self.studio.requested=Some("reset".into());}
                    });
                });
            });
            ui.weak("Hold Shift for larger steps. Changing the range requires a new link.");
        });
    }
}

impl State {
    fn pad(
        &mut self,
        ui: &mut Ui,
        profile: &Profile,
        ready: bool,
        id: &str,
        crop: bool,
    ) -> Option<[f64; 3]> {
        let prefs = &self.book.preferences;
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 64.), Sense::drag());
        let ink = if prefs.contrast {
            ui.visuals().strong_text_color()
        } else {
            ui.visuals().text_color()
        };
        let active = ready
            && !ui.ctx().wants_keyboard_input()
            && ui.input(|i| {
                i.focused && !i.modifiers.alt && !i.modifiers.command && !i.modifiers.ctrl
            });
        if self.pad_key != id || !active {
            self.drag = None;
            self.wheel.focus(None);
            self.pad_key = id.into();
        }
        let fast = ui.input(|i| i.modifiers.shift || (prefs.right && i.pointer.secondary_down()));
        let factor = if fast { 5. } else { 1. };
        let limit = if crop { 10. } else { 20. };
        let unit = prefs.speed.parse::<f32>().unwrap_or(4.);
        let axis = |v: f32| ((v / unit).trunc() * factor).clamp(-limit, limit) as f64;
        let mut movement = None;
        let mut caption = if crop {
            "Drag to pan   ·   Scroll to zoom"
        } else {
            "Drag horizontally or scroll   ·   Shift for larger steps"
        }
        .to_owned();
        if active && response.drag_started_by(PointerButton::Primary) {
            self.drag = ui.input(|i| i.pointer.press_origin())
        }
        if let Some(origin) = self.drag
            && let Some(pos) = response.interact_pointer_pos()
        {
            let x = axis(pos.x - origin.x);
            let y = if crop { axis(origin.y - pos.y) } else { 0. };
            caption = if crop {
                format!("Horizontal {x:+}    Vertical {y:+}")
            } else {
                format!("{x:+} steps")
            };
            if response.drag_stopped_by(PointerButton::Primary) && (x != 0. || y != 0.) {
                movement = Some([x, y, 0.]);
            }
        }
        let scroll = active && response.hovered() && self.drag.is_none();
        self.wheel.focus(scroll.then_some(0));
        if scroll {
            let mut ticks = 0i32;
            ui.input_mut(|input| {
                for e in &input.events {
                    if let Event::MouseWheel { unit, delta, .. } = e {
                        let y = if delta.y == 0. && fast {
                            delta.x
                        } else {
                            delta.y
                        };
                        ticks = ticks.saturating_add(match unit {
                            MouseWheelUnit::Line => self.wheel.line(y, profile.paired_wheel),
                            MouseWheelUnit::Point => self.wheel.point(y, profile.trackpad_points),
                            _ => 0,
                        });
                        input.smooth_scroll_delta = Vec2::ZERO;
                    }
                }
            });
            if ticks != 0 {
                movement = Some([
                    0.,
                    0.,
                    (ticks as f32 * factor * if prefs.reverse { -1. } else { 1. })
                        .clamp(-limit, limit) as f64,
                ]);
            }
        }
        if response.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
            self.drag = None
        }
        let painter = ui.painter();
        painter.rect_filled(rect.shrink(3.), 8., ui.visuals().extreme_bg_color);
        painter.rect_stroke(
            rect.shrink(3.),
            8.,
            Stroke::new(
                if prefs.contrast { 2_f32 } else { 1_f32 },
                if active {
                    accent(ui)
                } else {
                    ui.visuals().weak_text_color()
                },
            ),
            StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            caption,
            FontId::proportional(14.),
            if active {
                ink
            } else {
                ui.visuals().weak_text_color()
            },
        );
        movement
    }
}
