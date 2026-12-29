//! Optional held slider keys in Classic. Hooks belong to the window thread.
//! The callback keeps one assigned physical position and coalesces a bounded
//! slider change. No typed text, event objects or app references cross frames.
#[cfg(all(target_os = "macos", not(test)))]
#[path = "dials/macos.rs"]
mod os;
#[cfg(all(windows, not(test)))]
#[path = "dials/windows.rs"]
mod os;
use huefletch::{
    controls::{Profile, param},
    gestures::{Bindings, Context, Decision, Engine, Input, Intent},
};
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

#[cfg(any(test, windows))]
const REPEAT_LIMIT: Duration = Duration::from_secs(2);
const TTL: Duration = Duration::from_millis(150);
#[derive(Clone, Copy)]
enum Event {
    Key {
        code: u16,
        down: bool,
        shift: bool,
        repeat: bool,
    },
    Arrow {
        right: bool,
        down: bool,
        shift: bool,
    },
    Scroll {
        amount: f32,
        continuous: bool,
        shift: bool,
        momentum: bool,
    },
    Cancel,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tap {
    code: u16,
    shift: bool,
}
struct Motion {
    at: Instant,
    slot: usize,
    delta: f64,
}
#[path = "culling.rs"]
mod culling;
#[path = "play.rs"]
mod play;
#[cfg(any(target_os = "macos", windows))]
pub use culling::Import;
#[cfg(any(target_os = "macos", windows))]
pub use play::Player;
struct State {
    session: Option<play::Session>,
    import: Option<culling::Pending>,
    owner: usize,
    started: Instant,
    last_press: Instant,
    heartbeat: Instant,
    engine: Engine,
    map: Bindings,
    targets: Vec<String>,
    tap: Option<Tap>,
    pending: Option<Motion>,
}
thread_local! {static STATE:RefCell<Option<State>>=const{RefCell::new(None)};}
impl State {
    fn new(owner: usize, profile: &Profile, ids: &[String]) -> Self {
        let mut map = Bindings::editor(profile, ids);
        map.combo = None;
        for slot in map.slots.values_mut() {
            slot.down = None;
            slot.up = None
        }
        let now = Instant::now();
        Self {
            session: None,
            import: None,
            owner,
            started: now,
            last_press: now,
            heartbeat: now,
            engine: Engine::default(),
            map,
            targets: ids.iter().map(|id| format!("develop/{id}")).collect(),
            tap: None,
            pending: None,
        }
    }
    fn cancel(&mut self) {
        self.tap = None;
        self.engine.cancel();
        self.pending = None;
    }
    fn handle(&mut self, event: Event) -> (bool, Option<Tap>) {
        if self.import.is_some() {
            return (self.cull(event), None);
        }
        if self.session.is_some() {
            return self.perform(event);
        }
        let pass = (false, None);
        if self.heartbeat.elapsed() > TTL
            || matches!(event, Event::Cancel)
            || !os::front(self.owner)
        {
            self.cancel();
            return pass;
        }
        let input = match event {
            Event::Cancel => return pass,
            Event::Key {
                code,
                down,
                shift,
                repeat,
            } => {
                if let Some(t) = self.tap {
                    if t.code != code {
                        if !down {
                            return pass;
                        }
                        // Rollover belongs to Classic. Let the new press through.
                        let replay = !self.engine.held().is_empty();
                        self.tap = None;
                        self.engine.cancel();
                        return (false, replay.then_some(t));
                    }
                    if down {
                        self.last_press = Instant::now();
                        return (true, None);
                    }
                    Input::Up(os::position(code).unwrap_or(' ').to_string())
                } else {
                    if !down || repeat {
                        return pass;
                    }
                    let Some(c) = os::position(code) else {
                        return pass;
                    };
                    let base = c.to_string();
                    let chord = if shift {
                        format!("Shift+{c}")
                    } else {
                        base.clone()
                    };
                    if !self
                        .map
                        .slots
                        .values()
                        .any(|s| s.dial.as_ref().is_some_and(|d| d == &base || d == &chord))
                    {
                        return pass;
                    }
                    if !os::allowed(self.owner)
                        || self.heartbeat.elapsed() > TTL
                        || !os::front(self.owner)
                    {
                        self.cancel();
                        return pass;
                    }
                    self.last_press = Instant::now();
                    self.tap = Some(Tap { code, shift });
                    Input::Down(chord, false)
                }
            }
            Event::Arrow { right, down, shift } => {
                let name = if right { "ArrowRight" } else { "ArrowLeft" };
                if down {
                    if self.tap.is_none() {
                        return pass;
                    }
                    Input::Down(
                        if shift {
                            format!("Shift+{name}")
                        } else {
                            name.to_owned()
                        },
                        false,
                    )
                } else {
                    Input::Up(name.to_owned())
                }
            }
            Event::Scroll {
                amount,
                continuous,
                shift,
                momentum,
            } => {
                if !self.engine.needs_scroll() || !amount.is_finite() {
                    return pass;
                }
                Input::Wheel {
                    amount,
                    continuous,
                    shift,
                    momentum,
                }
            }
        };
        let result = self.engine.handle(
            &self.map,
            Context::Develop,
            input,
            self.started.elapsed().as_secs_f64(),
            || false,
        );
        for intent in result.intents {
            if let Intent::Adjust(id, delta) = intent
                && let Some(slot) = self.targets.iter().position(|k| k == &id)
                && delta.is_finite()
                && delta != 0.
            {
                if let Some(m) = &mut self.pending
                    && m.slot == slot
                    && m.at.elapsed() <= TTL
                {
                    m.delta += delta;
                } else {
                    self.pending = Some(Motion {
                        slot,
                        delta,
                        at: Instant::now(),
                    });
                }
            }
        }
        let released = if self.engine.active().is_none() {
            self.tap.take()
        } else {
            None
        };
        match result.decision {
            Decision::Replay(_) => (true, released),
            Decision::Consume => (true, None),
            Decision::Pass => pass,
        }
    }
    fn drain(&mut self, profile: &Profile, ids: &[String]) -> Option<(usize, f64)> {
        let expired = self.heartbeat.elapsed() > TTL;
        self.heartbeat = Instant::now();
        if expired || !os::front(self.owner) {
            self.cancel();
            return None;
        }
        // If a key-up was lost, stop interpreting the next wheel as a dial.
        if self
            .tap
            .is_some_and(|t| os::released(t.code, self.last_press.elapsed()))
        {
            self.engine.cancel();
            self.tap = None
        }
        self.map.travel = profile.trackpad_points;
        self.map.inverted = profile.inverted;
        self.map.coarse = profile.coarse;
        self.map.accelerate = profile.accelerate;
        self.map.paired = profile.paired_wheel;
        for (target, slot) in &mut self.map.slots {
            let step = profile.steps.get(target.strip_prefix("develop/")?);
            slot.normal = step.map(|s| s[0]);
            slot.coarse = step.map(|s| s[1]);
        }
        let m = self.pending.take()?;
        if m.at.elapsed() > TTL
            || !os::allowed(self.owner)
            || !os::front(self.owner)
            || m.at.elapsed() > TTL
        {
            self.cancel();
            return None;
        }
        let [a, b] = profile.increments(param(ids.get(m.slot)?)?);
        let limit = a.max(b) * 10.;
        (m.delta != 0.).then_some((m.slot, m.delta.clamp(-limit, limit)))
    }
}
#[cfg(all(windows, not(test)))]
fn current() -> bool {
    STATE
        .try_with(|c| {
            c.try_borrow()
                .is_ok_and(|s| s.as_ref().is_some_and(|s| os::front(s.owner)))
        })
        .unwrap_or(false)
}
fn dispatch(event: Event) -> bool {
    // AX may pump a nested run loop. Let nested input pass through.
    let result = STATE
        .try_with(|cell| {
            let mut lock = cell.try_borrow_mut().ok()?;
            let state = lock.as_mut()?;
            Some((state.owner, state.handle(event)))
        })
        .ok()
        .flatten();
    let Some((owner, (consume, replay))) = result else {
        return false;
    };
    if let Some(tap) = replay
        && os::front(owner)
        && os::allowed(owner)
        && os::front(owner)
    {
        os::replay(owner, tap);
    }
    consume
}
pub struct Dials {
    hook: Option<(usize, os::Hook)>,
    ids: Vec<String>,
    keys: Vec<Option<String>>,
}
impl Dials {
    pub fn new(profile: &Profile, ids: Vec<String>) -> Result<Self, String> {
        let keys: Vec<_> = ids
            .iter()
            .map(|id| profile.dial_key(id).map(str::to_owned))
            .collect();
        if keys.iter().all(Option::is_none) {
            return Err("Assign a Hold key to a slider on this panel first.".into());
        }
        os::permission()?;
        Ok(Self {
            hook: None,
            ids,
            keys,
        })
    }
    pub fn safe_to_send(&self) -> bool {
        self.hook.as_ref().is_some_and(|(owner, hook)| {
            hook.enabled() && os::front(*owner) && os::allowed(*owner) && os::front(*owner)
        })
    }
    pub fn listening(&self) -> bool {
        self.hook.is_some()
    }
    fn detach(&mut self) {
        if self.hook.take().is_some() {
            let _ = STATE.try_with(|cell| {
                if let Ok(mut s) = cell.try_borrow_mut() {
                    *s = None
                }
            });
        }
    }
    pub fn poll(
        &mut self,
        profile: &Profile,
        ids: &[String],
    ) -> Result<Option<(usize, f64)>, String> {
        if self.ids != ids
            || self
                .keys
                .iter()
                .zip(ids)
                .any(|(k, id)| k.as_deref() != profile.dial_key(id))
        {
            self.detach();
            return Err("Panel bindings changed. Enable held keys again.".into());
        }
        let owner = os::classic();
        if let Some((previous, hook)) = &self.hook {
            if Some(*previous) != owner {
                self.detach();
            } else if !hook.enabled() {
                self.detach();
                return Err("Held keys stopped by the system. Check permissions.".into());
            }
        }
        let Some(owner) = owner else { return Ok(None) };
        if self.hook.is_none() {
            let hook = os::Hook::new(owner)?;
            STATE.with(|s| *s.borrow_mut() = Some(State::new(owner, profile, ids)));
            self.hook = Some((owner, hook));
        }
        Ok(STATE.with(|s| s.try_borrow_mut().ok()?.as_mut()?.drain(profile, ids)))
    }
}
impl Drop for Dials {
    fn drop(&mut self) {
        self.detach()
    }
}

// Unit tests use the same fake foreground and clock guards on every OS.
// Packaging also builds the real adapter for each supported host.
#[cfg(test)]
mod os {
    use super::Tap;
    pub use huefletch::migrate::mac_position as position;
    use std::cell::Cell;
    thread_local! {
       pub static IMPORT:Cell<usize>=const{Cell::new(0)};
       pub static SENT:Cell<Vec<super::culling::Choice>>=const{Cell::new(Vec::new())};
       pub static OWNER:Cell<usize>=const{Cell::new(7)};
       pub static CANVAS:Cell<bool>=const{Cell::new(true)};
       pub static PRESSED:Cell<bool>=const{Cell::new(true)};
       pub static REPLAY:Cell<Option<Tap>>=const{Cell::new(None)};
       pub static ENABLED:Cell<bool>=const{Cell::new(true)};
    }
    pub type ImportTarget = usize;
    pub fn import_target(owner: usize) -> Option<usize> {
        (front(owner) && IMPORT.get() > 0).then(|| IMPORT.get())
    }
    pub fn same_import(owner: usize, target: &usize) -> bool {
        import_target(owner) == Some(*target)
    }
    pub fn send_import(
        owner: usize,
        target: &usize,
        choice: super::culling::Choice,
        _: std::time::Instant,
    ) -> bool {
        if !same_import(owner, target) {
            return false;
        }
        let mut sent = SENT.take();
        sent.push(choice);
        SENT.set(sent);
        true
    }
    pub fn permission() -> Result<(), String> {
        Ok(())
    }
    pub fn classic() -> Option<usize> {
        Some(OWNER.get()).filter(|k| *k != 0)
    }
    pub fn front(owner: usize) -> bool {
        classic() == Some(owner)
    }
    pub fn allowed(_: usize) -> bool {
        CANVAS.get()
    }
    pub fn released(_: u16, elapsed: std::time::Duration) -> bool {
        !PRESSED.get() || elapsed > super::REPEAT_LIMIT
    }
    pub fn replay(_: usize, tap: Tap) {
        REPLAY.set(Some(tap))
    }
    pub struct Hook;
    impl Hook {
        pub fn new(_: usize) -> Result<Self, String> {
            Ok(Self)
        }
        pub fn enabled(&self) -> bool {
            ENABLED.get()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn key(code: u16, down: bool) -> Event {
        Event::Key {
            code,
            down,
            shift: false,
            repeat: false,
        }
    }
    fn wheel(amount: f32) -> Event {
        Event::Scroll {
            amount,
            continuous: false,
            shift: false,
            momentum: false,
        }
    }
    fn start() -> (Dials, Profile, Vec<String>) {
        let p = Profile::default();
        let ids = vec!["Exposure".to_string(), "Contrast".into()];
        let mut d = Dials::new(&p, ids.clone()).unwrap();
        assert_eq!(d.poll(&p, &ids), Ok(None));
        assert!(d.listening());
        (d, p, ids)
    }
    #[test]
    fn delayed_edits_verify_the_original_owner_and_text_focus() {
        let (d, _, _) = start();
        assert!(d.safe_to_send());
        os::CANVAS.set(false);
        assert!(!d.safe_to_send());
        os::CANVAS.set(true);
        os::OWNER.set(42);
        assert!(!d.safe_to_send());
    }
    #[test]
    fn trackpad_travel_shift_mappings_and_rollover() {
        let mut p = Profile::default();
        let ids = vec!["Exposure".into(), "Contrast".into()];
        p.assign("Contrast", "Shift+Q");
        let mut d = Dials::new(&p, ids.clone()).unwrap();
        d.poll(&p, &ids).unwrap();
        assert!(dispatch(Event::Key {
            code: 12,
            down: true,
            shift: true,
            repeat: false
        }));
        for expected in [None, Some((1, 1.))] {
            assert!(dispatch(Event::Scroll {
                amount: 6.,
                continuous: true,
                shift: false,
                momentum: false
            }));
            assert_eq!(d.poll(&p, &ids).unwrap(), expected);
        }
        assert!(dispatch(key(12, false)));
        assert!(dispatch(Event::Scroll {
            amount: 20.,
            continuous: true,
            shift: false,
            momentum: true
        }));
        assert_eq!(d.poll(&p, &ids).unwrap(), None);
        assert_eq!(os::REPLAY.take(), None);
        assert!(dispatch(key(12, true)));
        assert!(!dispatch(key(13, true)));
        assert_eq!(
            os::REPLAY.take(),
            Some(Tap {
                code: 12,
                shift: false
            })
        );
        assert!(!dispatch(key(12, false)));
        assert_eq!(os::REPLAY.take(), None)
    }
    #[test]
    fn taps_only_return_to_the_original_canvas() {
        let (mut d, p, ids) = start();
        assert!(!dispatch(key(0, true))); // Highlights is not linked.
        assert!(!dispatch(Event::Key {
            code: 12,
            down: true,
            shift: false,
            repeat: true
        }));
        os::CANVAS.set(false);
        assert!(!dispatch(key(12, true)));
        assert!(!dispatch(key(12, false)));
        os::CANVAS.set(true);
        assert!(dispatch(key(12, true)));
        assert!(dispatch(key(12, false)));
        assert_eq!(
            os::REPLAY.take(),
            Some(Tap {
                code: 12,
                shift: false
            })
        );
        assert!(dispatch(key(12, true)));
        os::CANVAS.set(false);
        assert!(dispatch(key(12, false)));
        assert_eq!(os::REPLAY.take(), None);
        os::CANVAS.set(true);
        assert!(dispatch(key(12, true)));
        os::OWNER.set(0);
        assert!(!dispatch(key(12, false)));
        assert_eq!(d.poll(&p, &ids), Ok(None));
        assert!(!d.listening());
        os::OWNER.set(9);
        d.poll(&p, &ids).unwrap();
        assert!(d.listening());
        assert!(!dispatch(key(12, false)));
        assert_eq!(os::REPLAY.take(), None);
    }
    #[test]
    fn holds_follow_panel_steps_and_never_also_replay() {
        let (mut d, mut p, ids) = start();
        assert!(dispatch(key(12, true)));
        assert!(dispatch(wheel(1.)));
        assert!(dispatch(wheel(1.)));
        assert_eq!(d.poll(&p, &ids), Ok(Some((0, 0.1))));
        assert!(dispatch(key(12, false)));
        assert_eq!(os::REPLAY.take(), None);
        p.steps.insert("Contrast".into(), [2., 8.]);
        d.poll(&p, &ids).unwrap();
        assert!(dispatch(key(13, true)));
        for down in [true, false] {
            assert!(dispatch(Event::Arrow {
                right: false,
                down,
                shift: true
            }))
        }
        assert_eq!(d.poll(&p, &ids), Ok(Some((1, -8.))));
        assert!(dispatch(key(13, false)));
        assert_eq!(os::REPLAY.take(), None);
        assert!(!dispatch(wheel(1.)));
        drop(d);
        assert!(!dispatch(key(12, true)))
    }
    #[test]
    fn stale_focus_cancel_reentry_and_missing_releases() {
        let (mut d, p, ids) = start();
        STATE.with(|cell| {
            let _lock = cell.borrow_mut();
            assert!(!dispatch(key(12, true)));
        });
        for mode in 0..4 {
            assert!(dispatch(key(12, true)));
            assert!(dispatch(wheel(1.)));
            match mode {
                0 => {
                    dispatch(Event::Cancel);
                }
                1 => os::CANVAS.set(false),
                2 => STATE.with(|s| {
                    s.borrow_mut().as_mut().unwrap().heartbeat =
                        Instant::now() - Duration::from_secs(1)
                }),
                _ => os::OWNER.set(0),
            }
            assert_eq!(d.poll(&p, &ids), Ok(None));
            os::CANVAS.set(true);
            os::OWNER.set(7);
            d.poll(&p, &ids).unwrap();
            assert!(!dispatch(wheel(2.)));
            assert!(!dispatch(key(12, false)));
            assert_eq!(os::REPLAY.take(), None);
        }
        assert!(dispatch(key(12, true)));
        STATE.with(|s| {
            s.borrow_mut().as_mut().unwrap().last_press = Instant::now() - Duration::from_secs(3)
        });
        assert_eq!(d.poll(&p, &ids), Ok(None));
        assert!(!dispatch(wheel(1.)));
        assert!(dispatch(key(12, true)));
        os::PRESSED.set(false);
        assert_eq!(d.poll(&p, &ids), Ok(None));
        assert!(!dispatch(wheel(1.)));
        assert_eq!(os::REPLAY.take(), None);
        os::ENABLED.set(false);
        assert!(d.poll(&p, &ids).is_err());
        assert!(!d.listening())
    }
    #[test]
    fn mappings_change_disarms_and_rearming_requires_a_dial() {
        let (mut d, mut p, ids) = start();
        assert!(dispatch(key(12, true)));
        assert!(dispatch(wheel(3.)));
        p.assign("Exposure", "Z");
        assert!(d.poll(&p, &ids).is_err());
        assert!(!dispatch(key(12, false)));
        assert!(Dials::new(&p, vec![]).is_err())
    }
}
