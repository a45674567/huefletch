#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod controller;
#[cfg(all(test, not(any(windows, target_os = "macos"))))]
#[path = "native/dials.rs"]
mod dial_tests;
mod editor_input;
mod host;
#[cfg(any(windows, target_os = "macos"))]
mod native;
mod session;
mod ui;
mod updates;
#[cfg(all(test, not(any(windows, target_os = "macos"))))]
#[path = "native/wheel.rs"]
mod wheel_tests;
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
    Setups,
    Studio,
    Guide,
}
struct DeferredEdit {
    key: String,
    value: Option<f64>,
    at: Instant,
    external: bool,
    midi: bool,
    owner: ViewportId,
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
    pad: huefletch::pad::Pad,
    draft_title: String,
    menu_draft: Option<(Space, [String; 8])>,
    floating: bool,
    origin: ViewportId,
    setups: ui::SetupBrowser,
    studio: ui::studio::State,
    keyboard: ui::keyboard::Keyboard,
    radial: bool,
    configure: bool,
    draft: Vec<String>,
    focus: usize,
    input: editor_input::EditorInput,
    client: Option<Client>,
    panel: Panel,
    profile: Profile,
    practice: BTreeMap<String, f64>,
    included: BTreeSet<String>,
    name: String,
    import_path: String,
    info: String,
    token_path: String,
    last_ping: Instant,
    adapter_status: String,
    readout: Option<(String, Instant, bool)>,
    adapter_folder: String,
    confirm_install: bool,
    backups: Vec<storage::Backup>,
    restore: Option<usize>,
    always_on_top: bool,
    shots: Option<PathBuf>,
    shot: usize,
    frames: u32,
    last_frame: Instant,
    wall_frame: std::time::SystemTime,
    queued: Option<DeferredEdit>,
    outside: bool,
    #[cfg(any(windows, target_os = "macos"))]
    keys: Option<native::Keys>,
    #[cfg(any(windows, target_os = "macos"))]
    wheel: Option<native::Wheel>,
    #[cfg(any(windows, target_os = "macos"))]
    dials: Option<native::Dials>,
    controller: controller::Controller,
    safe_mode: bool,
    updates: updates::Updates,
    live_session: Option<session::Session>,
    test_input: bool,
    test_result: String,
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
        let interrupted = shots.is_none() && session::Session::interrupted();
        let mut safe_mode = interrupted || std::env::args_os().any(|a| a == "--safe-mode");
        if safe_mode {
            info = "Safe mode. Review Settings to resume after an interrupted session.".into()
        }
        let profile = if shots.is_some() || safe_mode {
            Profile::default()
        } else {
            storage::profile().unwrap_or_else(|e| {
                if e.kind() != std::io::ErrorKind::NotFound {
                    safe_mode = true;
                    info = format!(
                        "Safe mode. Profile could not be loaded. {e} Open Settings for recovery."
                    )
                }
                Profile::default()
            })
        };
        ui::fonts(&cc.egui_ctx);
        ui::theme(&cc.egui_ctx, profile.light);
        Self {
            page: Page::Edit,
            pad: Default::default(),
            draft_title: String::new(),
            menu_draft: None,
            floating: false,
            origin: ViewportId::ROOT,
            setups: Default::default(),
            studio: ui::studio::State::new(shots.is_some() || safe_mode),
            radial: false,
            configure: false,
            draft: Vec::new(),
            focus: 0,
            keyboard: Default::default(),
            input: editor_input::EditorInput::default(),
            client: None,
            panel: Panel::default(),
            controller: controller::Controller::new(&profile),
            safe_mode,
            updates: updates::Updates::new(safe_mode || shots.is_some()),
            live_session: None,
            test_input: false,
            test_result: String::new(),
            profile,
            practice: BTreeMap::new(),
            included: BTreeSet::new(),
            name: "My preset".into(),
            import_path: String::new(),
            info,
            token_path: String::new(),
            last_ping: Instant::now(),
            adapter_status: String::new(),
            readout: None,
            adapter_folder: std::env::current_exe()
                .and_then(|exe| huefletch::adapter::location(&exe))
                .ok()
                .filter(|path| path.is_dir())
                .and_then(|path| path.into_os_string().into_string().ok())
                .unwrap_or_default(),
            confirm_install: false,
            backups: Vec::new(),
            restore: None,
            always_on_top: false,
            shots,
            shot: 0,
            frames: 0,
            last_frame: Instant::now(),
            wall_frame: std::time::SystemTime::now(),
            queued: None,
            outside: false,
            #[cfg(any(windows, target_os = "macos"))]
            keys: None,
            #[cfg(any(windows, target_os = "macos"))]
            wheel: None,
            #[cfg(any(windows, target_os = "macos"))]
            dials: None,
            input_count: 0,
        }
    }
    fn layout(&self) -> (Space, Vec<String>, Option<&'static str>) {
        if self.profile.view.custom && self.profile.view.index == 0 {
            return (
                Space::Develop,
                self.profile.slot(self.profile.view.slot).to_vec(),
                None,
            );
        }
        layout(
            self.profile.view.index,
            self.profile.view.color,
            self.profile.view.grade,
        )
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
            self.wheel = None;
            self.dials = None;
        }
        if self.controller.session.live() {
            self.controller
                .pause("Selection unlinked. Check the dial again.");
        }
    }
    fn unlink(&mut self) {
        self.pad.cancel();
        self.keyboard.stop();
        self.studio.clear();
        self.readout = None;
        self.radial = false;
        self.input.clear();
        self.stop_inputs();
        self.panel.unlink("Selection unlinked");
        if let Some(client) = &self.client {
            client.cancel_pending();
        }
    }
    fn select_slot(&mut self, i: usize) {
        self.unlink();
        self.profile.view.slot = i;
        self.profile.view.index = 0;
        self.profile.view.custom = true;
        self.focus = 0;
        self.page = Page::Edit;
    }
    fn choose(&mut self, index: usize) {
        if self.page == Page::Studio {
            self.leave_studio();
        }
        if self.profile.view.index != index || self.profile.view.custom {
            self.profile.view.custom = false;
            self.unlink();
            self.focus = 0;
            self.profile.view.index = index;
        }
        self.page = Page::Edit;
    }
    fn connect(&mut self) {
        self.pad = Default::default();
        self.restore = None;
        self.confirm_install = false;
        self.unlink();
        self.info.clear();
        if self.safe_mode {
            self.info = "Resume normal mode in Settings before connecting.".into();
            return;
        }
        let token = if self.token_path.trim().is_empty() {
            storage::token()
        } else {
            storage::session_token(&PathBuf::from(self.token_path.trim()))
        };
        match token {
            Ok(token) => {
                match session::Session::begin() {
                    Ok(session) => self.live_session = Some(session),
                    Err(e) => {
                        self.info = format!("Connection unavailable. {e}");
                        return;
                    }
                }
                self.test_input = false;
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
        self.keyboard.stop();
        self.studio.clear();
        self.input.clear();
        self.client = None;
        self.live_session = None;
        self.readout = None;
        self.radial = false;
        self.stop_inputs();
        self.panel.disconnected(reason);
        self.info = reason.into()
    }
    fn bridge(&mut self) {
        while let Some(event) = self.client.as_ref().and_then(|c| c.poll()) {
            match event {
                BridgeEvent::Connected => self.panel.connected(),
                BridgeEvent::Closed(reason) => {
                    self.disconnect(&reason);
                    break;
                }
                BridgeEvent::Message(m) => {
                    let old = self.panel.space;
                    let old_tool = self.panel.tool().to_owned();
                    self.panel.receive(m);
                    if self.panel.space != old || self.panel.tool() != old_tool {
                        self.input.clear();
                        self.stop_inputs();
                        self.readout = None;
                        self.radial = false;
                        self.keyboard.stop();
                        self.studio.clear();
                    }
                    if self.panel.space != old && self.layout().0 != self.panel.space {
                        self.profile.view.custom = false;
                        self.radial = false;
                        self.profile.view.index = match self.panel.space {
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
        if self.page == Page::Health
            && self.panel.online
            && !self.panel.busy()
            && !self.panel.linked()
            && self.last_ping.elapsed() >= Duration::from_secs(10)
        {
            self.last_ping = Instant::now();
            self.panel.ping()
        }
        if !self.panel.linked() {
            self.stop_inputs()
        }
        if self.client.is_some()
            && !self.panel.online
            && self.panel.note.starts_with("Response timed out")
        {
            self.disconnect(&self.panel.note.clone())
        }
    }
    fn dispatch_queued(&mut self, ctx: &Context) {
        if self.queued.as_ref().is_some_and(|edit| {
            edit.midi
                && (!self.controller.allowed() || edit.at.elapsed() > Duration::from_millis(150))
        }) {
            self.queued = None;
            self.panel.note = "Stale MIDI adjustment discarded. Check the value in Classic.".into();
        }
        // Discard on the first frame outside the originating window, even
        // while waiting for an acknowledgement. Refocusing must not replay it.
        if self
            .queued
            .as_ref()
            .is_some_and(|e| !e.current(Self::window_focused(ctx, e.owner)))
        {
            self.queued = None;
            self.panel.note = "Delayed adjustment discarded. Check the current value.".into()
        }
        if self.panel.linked()
            && !self.panel.busy()
            && let Some(edit) = self.queued.take()
        {
            #[cfg(any(windows, target_os = "macos"))]
            if edit.external
                && let Some(d) = &self.dials
                && (!d.safe_to_send() || edit.at.elapsed() > Duration::from_millis(150))
            {
                self.panel.note =
                    "Delayed adjustment cancelled. Check the selection and keyboard focus.".into();
                return;
            }
            self.panel.edit(&edit.key, edit.value)
        }
    }
    fn flush(&mut self) {
        if !self.keyboard.playing() {
            self.panel.cancel_keyboard();
        }
        if !self.panel.busy()
            && let Some(client) = &self.client
        {
            client.cancel_pending();
        }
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
        if self.profile.shortcuts.hud
            && (self.offline() || self.panel.linked())
            && self.shots.is_none()
        {
            self.readout = Some((key.into(), Instant::now(), self.outside));
        }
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
                        midi: false,
                        owner: self.origin,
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
        let step = self.profile.increments(p)[usize::from(self.profile.coarse ^ shift)];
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
    #[cfg(any(windows, target_os = "macos"))]
    fn external_input(&mut self) {
        let action = self.keys.as_ref().and_then(|k| k.poll());

        let timely = self.last_frame.elapsed() < Duration::from_millis(300);
        let allow =
            self.panel.linked() && timely && action.is_some() && native::classic_frontmost();
        let ids = self.ids();
        if let Some(dials) = &mut self.dials {
            match dials.poll(&self.profile, &ids) {
                Ok(Some((i, delta))) if self.panel.linked() && timely => {
                    if let Some(id) = ids.get(i)
                        && let Some(r) = self.reading(id)
                    {
                        self.focus = i;
                        self.set(
                            id,
                            Some((r.value + delta * self.profile.step).clamp(r.minimum, r.maximum)),
                        );
                        self.input_count = self.input_count.saturating_add(1)
                    }
                }
                Err(error) => {
                    self.dials = None;
                    self.info = error
                }
                _ => {}
            }
        }
        if self.wheel.is_some() {
            let id = ids.get(self.focus).map(String::as_str).unwrap_or("");
            if let Some(delta) = self
                .wheel
                .as_mut()
                .and_then(|wheel| wheel.poll(id, &self.profile))
                && timely
                && self.panel.linked()
                && let Some(reading) = self.reading(id)
            {
                let next = (reading.value + delta * self.profile.step)
                    .clamp(reading.minimum, reading.maximum);
                self.set(id, Some(next));
                self.input_count = self.input_count.saturating_add(1);
            }
        }
        if allow && let Some(a) = action {
            match a {
                0 => self.nudge(-1, false),
                1 => self.nudge(1, false),
                2 => self.cycle(-1),
                _ => self.cycle(1),
            }
        }
    }
    fn capture(&mut self, ctx: &Context) {
        let Some(dir) = &self.shots else { return };
        let names = [
            "editor",
            "mixer",
            "keyboard",
            "export",
            "health",
            "settings",
            "light",
            "radial",
            "layout",
            "menus",
            "controllers",
            "setups",
            "studio",
            "recipes",
            "filters",
            "actions",
            "grading",
            "play-keys",
            "commands",
            "system",
            "workspace-keys",
            "color-mixer",
            "crop-pad",
            "classic-keys",
            "guide",
            "practice-pad",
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
                1 => self.profile.view.index = 5,
                2 => self.page = Page::Keyboard,
                3 => self.page = Page::Export,
                4 => self.page = Page::Health,
                5 => self.page = Page::Settings,
                6 => {
                    self.page = Page::Edit;
                    self.profile.view.index = 0;
                    ui::theme(ctx, true)
                }
                7 => {
                    self.radial = true;
                    ui::theme(ctx, false)
                }
                8 => {
                    self.radial = false;
                    self.draft = self.profile.slot(self.profile.view.slot).to_vec();
                    self.draft_title = self.profile.titles[self.profile.view.slot].clone();
                    self.configure = true
                }
                9 => {
                    self.configure = false;
                    self.menu_draft = Some((
                        Space::Develop,
                        huefletch::menus::default_ids(Space::Develop),
                    ));
                }
                10 => {
                    self.menu_draft = None;
                    self.page = Page::Devices;
                }
                11 => self.page = Page::Setups,
                12..=16 => {
                    self.page = Page::Studio;
                    self.studio.review(self.shot - 12);
                }
                17 | 18 => {
                    self.page = Page::Keyboard;
                    self.keyboard.tab = if self.shot == 17 { 2 } else { 1 };
                }
                19 | 20 => self.keyboard.tab = self.shot - 16,
                21 | 22 => {
                    self.page = Page::Studio;
                    self.studio.review(self.shot - 16);
                }
                23 => {
                    self.page = Page::Keyboard;
                    self.keyboard.tab = 5;
                }
                24 => self.page = Page::Guide,
                25 => {
                    self.choose(0);
                    self.pad.visible = true;
                }
                _ => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }
        ctx.request_repaint();
    }
}
// Monotonic clocks on some platforms omit suspend time.
fn interrupted_frame(elapsed: Duration, wall: Option<Duration>) -> bool {
    let timeout = Duration::from_secs(4);
    elapsed >= timeout || wall.is_none_or(|delta| delta >= timeout)
}
#[test]
fn detect_sleep_and_wall_clock_jumps() {
    let short = Duration::from_millis(16);
    let long = Duration::from_secs(5);
    assert!(!interrupted_frame(short, Some(short)));
    assert!(interrupted_frame(short, Some(long)));
    assert!(interrupted_frame(long, Some(short)));
    assert!(interrupted_frame(short, None));
}
impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut RawInput) {
        self.capture_buttons(ctx, raw)
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let child_active = ctx.input(|i| {
            i.raw
                .viewports
                .iter()
                .any(|(id, v)| *id != ViewportId::ROOT && v.focused == Some(true))
        });
        let wall_now = std::time::SystemTime::now();
        if !self.offline()
            && interrupted_frame(
                self.last_frame.elapsed(),
                wall_now.duration_since(self.wall_frame).ok(),
            )
        {
            self.disconnect(
                "Session paused after an interruption. Check your photo and reconnect.",
            );
        }
        self.wall_frame = wall_now;
        self.bridge();
        let focused = ctx.input(|i| i.focused);
        let moves = self.poll_midi(focused && !ctx.wants_keyboard_input());
        self.dispatch_queued(ctx);
        if !child_active {
            self.focused_input(ctx, None);
        }
        #[cfg(any(windows, target_os = "macos"))]
        {
            self.outside = true;
            self.external_input();
            self.outside = false;
        }
        self.apply_midi(&moves);
        self.last_frame = Instant::now();
        if self.page != Page::Health {
            self.test_input = false
        }
        if let Some(msg) = self.updates.poll() {
            self.info = msg
        }
        self.app_shortcuts(ctx);
        self.draw(ctx);
        if self.page != Page::Edit {
            self.pad.cancel();
        }
        self.play_keys(ctx, focused && !child_active);
        self.overlays(ctx);
        self.draw_readout(ctx);
        if self.floating {
            self.floating_panel(ctx)
        }
        self.detached_panels(ctx);
        self.flush();
        self.capture(ctx);
        ctx.request_repaint_after(Duration::from_millis(
            if self.client.is_some() || self.controller.active() || self.page == Page::Devices {
                16
            } else {
                300
            },
        ));
    }
}
