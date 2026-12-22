#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[cfg(any(windows, target_os = "macos"))]
mod native;
mod ui;
use eframe::egui::{self, *};
use huefletch::{
    VERSION,
    bridge::{Client, Event as BridgeEvent},
    controls::*,
    panel::{Panel, Reading, Space},
    storage,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    time::{Duration, Instant},
};

fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../Resources/Icon/icon-1024.png"))
        .unwrap();
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1010., 754.])
            .with_min_inner_size([810., 640.])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native("Huefletch", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Edit,
    Keyboard,
    Devices,
    Export,
    Health,
    Settings,
}
struct DeferredEdit {
    key: String,
    value: Option<f64>,
    at: Instant,
    external: bool,
}
impl DeferredEdit {
    fn current(&self, focused: bool) -> bool {
        if self.at.elapsed() > Duration::from_millis(350) {
            return false;
        }
        if !self.external {
            return focused;
        }
        #[cfg(any(windows, target_os = "macos"))]
        {
            native::classic_frontmost()
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            false
        }
    }
}
struct App {
    page: Page,
    index: usize,
    custom: bool,
    slot: usize,
    draft_title: String,
    menu_draft: Option<(Space, [String; 8])>,
    floating: bool,
    radial: bool,
    configure: bool,
    draft: Vec<String>,
    color: usize,
    grade: usize,
    focus: usize,
    scroll: ScrollSteps,
    client: Option<Client>,
    panel: Panel,
    profile: Profile,
    practice: BTreeMap<String, f64>,
    included: BTreeSet<String>,
    name: String,
    import_path: String,
    info: String,
    confirm_install: bool,
    backups: Vec<storage::Backup>,
    restore: Option<usize>,
    always_on_top: bool,
    shots: Option<PathBuf>,
    shot: usize,
    frames: u32,
    last_frame: Instant,
    queued: Option<DeferredEdit>,
    outside: bool,
    #[cfg(any(windows, target_os = "macos"))]
    keys: Option<native::Keys>,
    #[cfg(any(windows, target_os = "macos"))]
    midi: Option<native::Midi>,
    #[cfg(any(windows, target_os = "macos"))]
    sources: Vec<(String, String)>,
    midi_live: bool,
    midi_sample: i32,
    midi_tests: [bool; 2],
    input_count: u32,
}
impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let shots = std::env::args_os()
            .nth(1)
            .filter(|s| s == "--review")
            .and_then(|_| std::env::args_os().nth(2))
            .map(PathBuf::from);
        let mut info = String::new();
        let profile = if shots.is_some() || std::env::args().any(|a| a == "--safe-mode") {
            Profile::default()
        } else {
            storage::profile().unwrap_or_else(|e| {
                if e.kind() != std::io::ErrorKind::NotFound {
                    info = format!("Profile could not be loaded. {e}")
                }
                Profile::default()
            })
        };
        ui::fonts(&cc.egui_ctx);
        ui::theme(&cc.egui_ctx, profile.light);
        Self {
            page: Page::Edit,
            index: 0,
            custom: false,
            slot: 0,
            draft_title: String::new(),
            menu_draft: None,
            floating: false,
            radial: false,
            configure: false,
            draft: Vec::new(),
            color: 0,
            grade: 0,
            focus: 0,
            scroll: ScrollSteps::default(),
            client: None,
            panel: Panel::default(),
            profile,
            practice: BTreeMap::new(),
            included: BTreeSet::new(),
            name: "My preset".into(),
            import_path: String::new(),
            info,
            confirm_install: false,
            backups: Vec::new(),
            restore: None,
            always_on_top: false,
            shots,
            shot: 0,
            frames: 0,
            last_frame: Instant::now(),
            queued: None,
            outside: false,
            #[cfg(any(windows, target_os = "macos"))]
            keys: None,
            #[cfg(any(windows, target_os = "macos"))]
            midi: None,
            #[cfg(any(windows, target_os = "macos"))]
            sources: Vec::new(),
            midi_live: false,
            midi_sample: 0,
            midi_tests: [false; 2],
            input_count: 0,
        }
    }
    fn layout(&self) -> (Space, Vec<String>, Option<&'static str>) {
        if self.custom && self.index == 0 {
            return (Space::Develop, self.profile.slot(self.slot).to_vec(), None);
        }
        layout(self.index, self.color, self.grade)
    }
    fn ids(&self) -> Vec<String> {
        self.layout().1
    }
    fn offline(&self) -> bool {
        self.client.is_none()
    }
    fn stop_inputs(&mut self) {
        self.queued = None;
        #[cfg(any(windows, target_os = "macos"))]
        {
            self.keys = None;
        }
        self.midi_live = false;
    }
    fn unlink(&mut self) {
        self.radial = false;
        self.scroll.focus(None);
        self.stop_inputs();
        self.panel.unlink("Selection unlinked");
    }
    fn select_slot(&mut self, i: usize) {
        self.unlink();
        self.slot = i;
        self.index = 0;
        self.custom = true;
        self.focus = 0;
        self.page = Page::Edit;
    }
    fn choose(&mut self, index: usize) {
        if self.index != index || self.custom {
            self.custom = false;
            self.unlink();
            self.focus = 0;
            self.index = index;
        }
        self.page = Page::Edit;
    }
    fn connect(&mut self) {
        self.restore = None;
        self.confirm_install = false;
        self.unlink();
        self.info.clear();
        match storage::token() {
            Ok(token) => {
                self.client = Some(Client::connect(token));
                self.panel.note = "Connecting to Lightroom…".into()
            }
            Err(e) => {
                self.info = format!("Check the bridge token. {e}");
                self.page = Page::Settings;
            }
        }
    }
    fn disconnect(&mut self, reason: &str) {
        self.scroll.focus(None);
        self.client = None;
        self.stop_inputs();
        self.panel.disconnected(reason);
        self.info = reason.into()
    }
    fn bridge(&mut self, focused: bool) {
        while let Some(event) = self.client.as_ref().and_then(|c| c.poll()) {
            match event {
                BridgeEvent::Connected => self.panel.connected(),
                BridgeEvent::Closed(reason) => {
                    self.disconnect(&reason);
                    break;
                }
                BridgeEvent::Message(m) => {
                    let old = self.panel.space;
                    self.panel.receive(m);
                    if self.panel.space != old && self.layout().0 != self.panel.space {
                        self.custom = false;
                        self.radial = false;
                        self.index = match self.panel.space {
                            Space::Masking => 8,
                            Space::Crop => 10,
                            Space::Remove => 11,
                            Space::Library => 12,
                            _ => 0,
                        };
                        self.focus = 0
                    }
                }
            }
        }
        self.panel.tick();
        if !self.panel.linked() {
            self.stop_inputs()
        }
        if self.client.is_some()
            && !self.panel.online
            && self.panel.note.starts_with("Response timed out")
        {
            self.disconnect(&self.panel.note.clone())
        }
        if self.panel.linked()
            && !self.panel.busy()
            && let Some(edit) = self.queued.take()
        {
            if edit.current(focused) {
                self.panel.edit(&edit.key, edit.value)
            } else {
                self.panel.note = "Delayed adjustment discarded. Check the current value.".into()
            }
        }
    }
    fn flush(&mut self) {
        if let Some(msg) = self.panel.take_request()
            && !self.client.as_ref().is_some_and(|c| c.send(msg))
        {
            self.disconnect("Connection interrupted. Verify your last edit in Lightroom.")
        }
    }
    fn reading(&self, key: &str) -> Option<Reading> {
        if self.offline() {
            let mut r = practice(key);
            if let Some(v) = self.practice.get(key) {
                r.value = *v
            }
            Some(r)
        } else if self.panel.linked() {
            let mut r = self.panel.values.get(key).copied()?;
            if let Some(v) = self
                .queued
                .as_ref()
                .filter(|q| q.key == key)
                .and_then(|q| q.value)
                .or_else(|| self.panel.pending_edit(key))
            {
                r.value = v
            }
            Some(r)
        } else {
            None
        }
    }
    fn set(&mut self, key: &str, v: Option<f64>) {
        if self.offline() {
            self.practice
                .insert(key.into(), v.unwrap_or(practice(key).value));
            if PRESET_FIELDS.contains(&key) {
                self.included.insert(key.into());
            }
        } else if self.panel.linked() {
            if self.panel.busy() {
                // Only coalesce edits to one slider. A read or preset change
                // cannot silently establish a new baseline for a pending drag.
                if self.panel.pending_edit(key).is_some() {
                    self.queued = Some(DeferredEdit {
                        key: key.to_string(),
                        value: v,
                        at: Instant::now(),
                        external: self.outside,
                    });
                }
            } else {
                self.panel.edit(key, v)
            }
        }
    }
    fn nudge(&mut self, ticks: i32, shift: bool) {
        let Some(id) = self.ids().get(self.focus).cloned() else {
            return;
        };
        let (Some(p), Some(r)) = (param(&id), self.reading(&id)) else {
            return;
        };
        let step = if self.profile.coarse ^ shift {
            p.coarse
        } else {
            p.normal
        };
        let base = r.value;
        let v = (base + step * self.profile.step * f64::from(ticks)).clamp(r.minimum, r.maximum);
        self.set(&id, Some(v));
    }
    fn cycle(&mut self, delta: isize) {
        let n = self.ids().len();
        if n > 0 {
            self.focus = (self.focus as isize + delta).rem_euclid(n as isize) as usize
        }
    }
    fn focused_input(&mut self, ctx: &Context) {
        if ctx.wants_keyboard_input()
            || (self.page != Page::Edit && ctx.viewport_id() == ViewportId::ROOT)
            || !ctx.input(|i| i.focused)
        {
            self.scroll.focus(None);
            return;
        }
        let ids = self.ids();
        if ctx.viewport_id() == ViewportId::ROOT
            && ctx.input(|i| i.modifiers.is_none() && i.key_pressed(Key::Space))
            && !self.configure
            && self.menu_draft.is_none()
        {
            self.radial = !self.radial;
        }
        if self.radial || self.configure || self.menu_draft.is_some() {
            self.scroll.focus(None);
            return;
        }
        let (key, steps, shift) = ctx.input(|i| {
            if i.modifiers.ctrl || i.modifiers.alt || i.modifiers.command {
                return (None, 0, false);
            }
            let key = ids.iter().position(|k| {
                self.profile
                    .keys
                    .get(k)
                    .and_then(|s| Key::from_name(s))
                    .is_some_and(|key| i.key_down(key))
            });
            (
                key,
                i32::from(i.key_pressed(Key::ArrowRight))
                    - i32::from(i.key_pressed(Key::ArrowLeft)),
                i.modifiers.shift,
            )
        });
        if let Some(i) = key {
            self.focus = i;
        }
        if ctx.input(|i| i.modifiers.is_none() && i.key_pressed(Key::ArrowUp)) {
            self.cycle(-1)
        }
        if ctx.input(|i| i.modifiers.is_none() && i.key_pressed(Key::ArrowDown)) {
            self.cycle(1)
        }
        self.scroll.focus(key);
        let mut ticks = 0;
        if key.is_some() {
            ctx.input_mut(|input| {
                for event in &input.events {
                    if let egui::Event::MouseWheel { unit, delta, .. } = event {
                        let y = if shift && delta.y == 0. {
                            delta.x
                        } else {
                            delta.y
                        };
                        ticks += match unit {
                            MouseWheelUnit::Line => self.scroll.line(y, self.profile.paired_wheel),
                            MouseWheelUnit::Point => {
                                self.scroll.point(y, self.profile.trackpad_points)
                            }
                            MouseWheelUnit::Page => 0,
                        };
                    }
                }
                input.smooth_scroll_delta = Vec2::ZERO;
            });
        }
        let steps = steps + if self.profile.inverted { -ticks } else { ticks }.clamp(-10, 10);
        if steps != 0 {
            self.nudge(steps, shift);
            self.input_count += 1
        }
    }
    #[cfg(any(windows, target_os = "macos"))]
    fn external_input(&mut self) {
        let action = self.keys.as_ref().and_then(|k| k.poll());
        let events = self.midi.as_ref().map(|m| m.drain()).unwrap_or_default();
        let timely = self.last_frame.elapsed() < Duration::from_millis(300);
        let allow = self.panel.linked()
            && timely
            && (action.is_some() || !events.is_empty())
            && native::classic_frontmost();
        if allow && let Some(a) = action {
            match a {
                0 => self.nudge(-1, false),
                1 => self.nudge(1, false),
                2 => self.cycle(-1),
                _ => self.cycle(1),
            }
        }
        let mut sum = 0;
        for event in events {
            if let Some(d) = self.profile.ticks(&event) {
                self.midi_tests[usize::from(d > 0)] = true;
                sum += d;
                self.input_count += 1;
            }
        }
        if self.midi_live && allow && sum != 0 {
            self.nudge(sum.clamp(-10, 10), false)
        } else if !self.midi_live {
            self.midi_sample = (self.midi_sample + sum).clamp(-100, 100)
        }
    }
    fn capture(&mut self, ctx: &Context) {
        let Some(dir) = &self.shots else { return };
        let names = [
            "editor", "mixer", "keyboard", "export", "health", "settings", "light", "radial",
            "layout", "menus",
        ];
        self.frames += 1;
        if self.frames == 5 {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()))
        }
        if let Some(pic) = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let egui::Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        }) {
            std::fs::create_dir_all(dir).unwrap();
            let data: Vec<u8> = pic.pixels.iter().flat_map(|c| c.to_array()).collect();
            image::save_buffer(
                dir.join(format!("{}.png", names[self.shot])),
                &data,
                pic.width() as u32,
                pic.height() as u32,
                image::ColorType::Rgba8,
            )
            .unwrap();
            self.shot += 1;
            self.frames = 0;
            match self.shot {
                1 => self.index = 5,
                2 => self.page = Page::Keyboard,
                3 => self.page = Page::Export,
                4 => self.page = Page::Health,
                5 => self.page = Page::Settings,
                6 => {
                    self.page = Page::Edit;
                    self.index = 0;
                    ui::theme(ctx, true)
                }
                7 => {
                    self.radial = true;
                    ui::theme(ctx, false)
                }
                8 => {
                    self.radial = false;
                    self.draft = self.profile.slot(self.slot).to_vec();
                    self.draft_title = self.profile.titles[self.slot].clone();
                    self.configure = true
                }
                9 => {
                    self.configure = false;
                    self.menu_draft = Some((
                        Space::Develop,
                        huefletch::menus::default_ids(Space::Develop),
                    ));
                }
                _ => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }
        ctx.request_repaint();
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let child_active = self.floating
            && ctx.input(|i| {
                i.raw
                    .viewports
                    .get(&ui::palette_id())
                    .and_then(|v| v.focused)
                    == Some(true)
            });
        self.bridge(ctx.input(|i| i.focused) || child_active);
        if !child_active {
            self.focused_input(ctx);
        }
        #[cfg(any(windows, target_os = "macos"))]
        {
            self.outside = true;
            self.external_input();
            self.outside = false;
        }
        self.last_frame = Instant::now();
        self.draw(ctx);
        self.overlays(ctx);
        if self.floating {
            self.floating_panel(ctx)
        }
        self.flush();
        self.capture(ctx);
        ctx.request_repaint_after(Duration::from_millis(
            if self.client.is_some() || self.page == Page::Devices {
                16
            } else {
                300
            },
        ));
    }
}
