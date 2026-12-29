//! Translate only input from the focused editor. A second viewport has its own
//! keyboard focus. Neither viewport ever replays a tap into another process.
use super::*;
use huefletch::gestures::{self as g, Bindings, Decision, Engine, Input, Intent};

#[derive(Default)]
pub struct EditorInput {
    engine: Engine,
    owner: Option<ViewportId>,
    last_pos: Option<Pos2>,
    last_click: Option<(f64, Pos2)>,
    captured: [bool; 3],
    original: Option<Vec<egui::Event>>,
    scroll: ScrollSteps,
    speed: g::Speed,
}
impl EditorInput {
    pub fn clear(&mut self) {
        self.engine.cancel();
        self.scroll.focus(None);
        self.speed = g::Speed::default();
        self.last_pos = None;
        self.last_click = None;
        self.owner = None;
        self.original = None;
    }
    // Strip intercepted button presses before egui interprets a drag as a
    // slider edit or a click on another button. Still pass pointer motion.
    fn intercept(&mut self, raw: &mut RawInput, bindings: &Bindings, enabled: bool) {
        self.original = None;
        if !raw.focused {
            self.captured = [false; 3];
            return;
        }
        let mut held = self.engine.active().is_some() && self.owner == Some(ViewportId::ROOT);
        let mut changed = false;
        let original = raw.events.clone();
        raw.events.retain(|event| {
            if enabled&&bindings.combo.is_some()&&matches!(event,egui::Event::Key{key:Key::Tab,modifiers,..} if !reserved(*modifiers)){
                changed=true;return false
            }
            match event {
                egui::Event::Key {
                    key,
                    physical_key,
                    pressed,
                    modifiers,
                    repeat: false,
                } if !reserved(*modifiers) => {
                    let key=physical_key.unwrap_or(*key);
                    if bindings
                        .slots
                        .values()
                        .any(|s| s.dial.as_deref().map(|d|d.strip_prefix("Shift+").unwrap_or(d)) == Some(key.symbol_or_name()))
                    {
                        held = *pressed
                    }
                }
                egui::Event::PointerButton {
                    button, pressed, ..
                } if (*button as usize) < 3 => {
                    let flag = &mut self.captured[*button as usize];
                    if *pressed {
                        *flag = enabled && held
                    }
                    let intercept = *flag;
                    if !pressed {
                        *flag = false
                    }
                    if intercept {
                        changed = true;
                        return false;
                    }
                }
                _ => {}
            }
            true
        });
        if changed {
            self.original = Some(original);
        }
    }

    pub(crate) fn convert(
        &mut self,
        event: &egui::Event,
        modifiers: Modifiers,
        time: f64,
        mouse: bool,
        playing: bool,
    ) -> Option<Input> {
        match *event {
            egui::Event::Key {
                key,
                physical_key,
                pressed,
                repeat,
                modifiers,
            } => {
                let key = physical_key.unwrap_or(key);
                let name = match key {
                    Key::Backtick => "Grave",
                    Key::Minus => "-",
                    Key::ArrowLeft => "ArrowLeft",
                    Key::ArrowRight => "ArrowRight",
                    _ => key.symbol_or_name(),
                };
                if !pressed {
                    return Some(Input::Up(name.into()));
                }
                if reserved(modifiers) {
                    return None;
                }
                Some(Input::Down(
                    if modifiers.shift {
                        format!("Shift+{name}")
                    } else {
                        name.into()
                    },
                    repeat,
                ))
            }
            egui::Event::MouseWheel {
                unit,
                delta,
                modifiers,
            } if !reserved(modifiers) && unit != MouseWheelUnit::Page => {
                let amount = if modifiers.shift && delta.y == 0. {
                    delta.x
                } else {
                    delta.y
                };
                Some(Input::Wheel {
                    amount,
                    continuous: unit == MouseWheelUnit::Point,
                    momentum: false,
                    shift: modifiers.shift,
                })
            }
            egui::Event::PointerButton {
                button,
                pressed,
                pos,
                ..
            } if mouse => {
                let btn = match button {
                    PointerButton::Primary => g::Button::Left,
                    PointerButton::Middle => g::Button::Middle,
                    PointerButton::Secondary => g::Button::Right,
                    PointerButton::Extra1 => g::Button::Back,
                    PointerButton::Extra2 => g::Button::Forward,
                };
                self.last_pos = Some(pos);
                if !pressed {
                    return Some(Input::Release(btn));
                }
                let mut count = 1;
                if btn == g::Button::Left && (playing || self.engine.active().is_some()) {
                    if self.last_click.is_some_and(|(t, p)| {
                        (0.0..=0.35).contains(&(time - t)) && p.distance(pos) <= 5.
                    }) {
                        count = 2;
                        self.last_click = None
                    } else {
                        self.last_click = Some((time, pos))
                    }
                }
                Some(Input::Press(btn, count))
            }
            egui::Event::PointerMoved(pos) if mouse => {
                let delta = pos - self.last_pos.replace(pos)?;
                if reserved(modifiers) {
                    return None;
                }
                Some(Input::Move {
                    dx: delta.x.into(),
                    dy: delta.y.into(),
                    shift: modifiers.shift,
                })
            }
            _ => None,
        }
    }
}
fn reserved(m: Modifiers) -> bool {
    m.ctrl || m.alt || m.command
}
impl App {
    fn accepts_input(&self, ctx: &Context) -> bool {
        (self.offline() || self.panel.linked())
            && !ctx.wants_keyboard_input()
            && (self.page == Page::Edit || ctx.viewport_id() != ViewportId::ROOT)
            && !self.configure
            && self.menu_draft.is_none()
            && !self.radial
    }
    pub fn capture_buttons(&mut self, ctx: &Context, raw: &mut RawInput) {
        if raw.viewport_id != ViewportId::ROOT {
            return;
        }
        if self.page == Page::Keyboard && self.keyboard.tab == 2 {
            self.keyboard.capture(raw, &self.profile);
            return;
        }
        let enabled = self.accepts_input(ctx);
        let map = Bindings::editor(&self.profile, &self.ids());
        self.input.intercept(raw, &map, enabled)
    }
    pub fn focused_input(&mut self, ctx: &Context, row: Option<usize>) {
        let root = ctx.viewport_id() == ViewportId::ROOT;
        if root
            && self.page == Page::Edit
            && !self.configure
            && self.menu_draft.is_none()
            && !ctx.wants_keyboard_input()
            && ctx.input(|i| i.focused && i.modifiers.is_none() && i.key_pressed(Key::Space))
        {
            self.radial = !self.radial;
        }
        if !self.accepts_input(ctx) || !ctx.input(|i| i.focused) {
            self.input.clear();
            return;
        }
        if self.input.owner != Some(ctx.viewport_id()) {
            self.input.clear();
            self.input.owner = Some(ctx.viewport_id())
        }
        let ids = self.ids();
        let visible = if let Some(index) = row {
            let Some(one) = ids.get(index..=index) else {
                self.input.clear();
                return;
            };
            one
        } else {
            ids.as_slice()
        };
        let map = Bindings::editor(&self.profile, visible);
        let (events, modifiers, time) = ctx.input(|i| {
            (
                self.input
                    .original
                    .take()
                    .unwrap_or_else(|| i.events.clone()),
                i.modifiers,
                i.time,
            )
        });
        let mut scrolling = false;
        for event in events {
            if matches!(
                event,
                egui::Event::WindowFocused(false) | egui::Event::PointerGone
            ) {
                self.input.clear();
                continue;
            }
            let Some(input) = self.input.convert(&event, modifiers, time, root, false) else {
                continue;
            };
            let out = self
                .input
                .engine
                .handle(&map, g::Context::Develop, input, time, || false);
            if let Some(i) = self
                .input
                .engine
                .active()
                .and_then(|s| s.strip_prefix("develop/"))
                .and_then(|s| ids.iter().position(|id| id == s))
            {
                self.focus = i;
            }
            if out.decision == Decision::Consume {
                scrolling |= matches!(event, egui::Event::MouseWheel { .. });
            } else if let (
                Some(index),
                egui::Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                },
            ) = (row, &event)
            {
                // A one-row window has one unambiguous wheel target.
                self.input.scroll.focus(Some(index));
                let y = if modifiers.shift && delta.y == 0. {
                    delta.x
                } else {
                    delta.y
                };
                let ticks = if *unit == MouseWheelUnit::Point {
                    self.input.scroll.point(y, self.profile.trackpad_points)
                } else {
                    self.input.scroll.line(y, self.profile.paired_wheel)
                };
                let ticks = self.input.speed.scale(
                    ticks,
                    time,
                    self.profile.accelerate && !modifiers.shift,
                );
                if ticks != 0 {
                    self.focus = index;
                    self.nudge(
                        if self.profile.inverted { -ticks } else { ticks },
                        modifiers.shift,
                    );
                    self.input_count = self.input_count.saturating_add(1);
                }
                scrolling = true;
            } else if let egui::Event::Key {
                pressed: true,
                key,
                modifiers,
                ..
            } = event
                && !reserved(modifiers)
            {
                match key {
                    Key::ArrowUp if row.is_none() && !modifiers.shift => self.cycle(-1),
                    Key::ArrowDown if row.is_none() && !modifiers.shift => self.cycle(1),
                    Key::ArrowLeft | Key::ArrowRight
                        if map.arrows || self.input.engine.active().is_none() =>
                    {
                        if let Some(index) = row {
                            self.focus = index;
                        }
                        self.nudge(if key == Key::ArrowRight { 1 } else { -1 }, modifiers.shift);
                        self.input_count = self.input_count.saturating_add(1);
                    }
                    _ => {}
                }
            }
            for intent in out.intents {
                let (target, delta) = match intent {
                    Intent::Adjust(target, d) => (target, Some(d)),
                    Intent::Reset(target) => (target, None),
                    _ => continue,
                };
                let Some(id) = target.strip_prefix("develop/") else {
                    continue;
                };
                let Some(i) = ids.iter().position(|key| key == id) else {
                    continue;
                };
                let Some(reading) = self.reading(id) else {
                    continue;
                };
                self.focus = i;
                let value = delta.map(|v| {
                    (reading.value + v * self.profile.step).clamp(reading.minimum, reading.maximum)
                });
                self.set(id, value);
                self.input_count = self.input_count.saturating_add(1);
            }
        }
        if scrolling {
            ctx.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO)
        }
    }
}
