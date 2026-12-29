//! A user-armed Import listener. The only possible output is one of the
//! four Lightroom Import keys. It never enters the Develop command queue.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Choice {
    Include,
    Exclude,
    Toggle,
    Next,
}

pub(super) fn large_enough(window: (f64, f64), catalog: (f64, f64)) -> bool {
    let (w, h) = window;
    let (cw, ch) = catalog;
    [w, h, cw, ch].iter().all(|v| v.is_finite() && *v > 0.) && w >= 0.9 * cw && h >= 0.8 * ch
}
pub(super) struct Pending {
    target: os::ImportTarget,
    pressed: Option<u16>,
    ready: Option<(Instant, Choice)>,
    cancelled: bool,
}
impl State {
    pub(super) fn cull(&mut self, event: Event) -> bool {
        let pending = self.import.as_mut().expect("Import state");
        if pending.cancelled || self.heartbeat.elapsed() > TTL || !os::front(self.owner) {
            pending.cancelled = true;
            return false;
        }
        let Event::Key {
            code,
            down,
            shift,
            repeat,
        } = event
        else {
            if !matches!(event, Event::Scroll { .. }) {
                pending.cancelled = true;
            }
            return false;
        };
        if !down {
            if pending.pressed == Some(code) {
                pending.pressed = None;
                return true;
            }
            return false;
        }
        if pending.pressed == Some(code) {
            return true;
        }
        if pending.pressed.is_some() || repeat || shift || pending.ready.is_some() {
            pending.cancelled = true;
            return false;
        }
        let name = os::position(code)
            .map(|c| c.to_string())
            .or_else(|| play::special(code).map(str::to_owned));
        let Some(index) = name.and_then(|name| {
            self.map
                .import
                .iter()
                .position(|chord| chord.as_ref() == Some(&name))
        }) else {
            pending.cancelled = true;
            return false;
        };
        if !os::same_import(self.owner, &pending.target) || self.heartbeat.elapsed() > TTL {
            pending.cancelled = true;
            return false;
        }
        pending.pressed = Some(code);
        pending.ready = Some((
            Instant::now(),
            [Choice::Include, Choice::Exclude, Choice::Toggle][index],
        ));
        true
    }
}
pub struct Import {
    start: Instant,
    hook: Option<(usize, os::Hook)>,
    advance: bool,
    last_check: Instant,
}
impl Import {
    pub fn arm(profile: &Profile) -> Result<Self, String> {
        let s = &profile.shortcuts;
        if !s.valid()
            || !s.import.iter().any(|k| !k.is_empty())
            || s.import.iter().any(|k| k.contains('+'))
            || s.classic.language != "en"
        {
            return Err(
                "Choose English Classic and assign unmodified Import keys in System keys.".into(),
            );
        }
        os::permission()?;
        Ok(Self {
            start: Instant::now(),
            hook: None,
            advance: s.advance,
            last_check: Instant::now(),
        })
    }
    pub fn active(&self) -> bool {
        self.hook.is_some()
    }
    pub fn poll(&mut self, profile: &Profile) -> Result<Option<&'static str>, String> {
        if self.hook.is_none() {
            if self.start.elapsed() > Duration::from_secs(12) {
                return Err(
                    "No supported Import window found. Check the keyboard layout and focus.".into(),
                );
            }
            let Some(owner) = os::classic() else {
                return Ok(None);
            };
            let Some(target) = os::import_target(owner) else {
                return Ok(None);
            };
            let mut state = State::new(owner, profile, &[]);
            state.map.import = profile
                .shortcuts
                .import
                .clone()
                .map(|k| huefletch::shortcuts::optional(&k));
            state.import = Some(Pending {
                target,
                ready: None,
                pressed: None,
                cancelled: false,
            });
            let hook = os::Hook::new(owner)?;
            STATE.with(|s| *s.borrow_mut() = Some(state));
            self.hook = Some((owner, hook));
            return Ok(Some("Import keys active. Escape stops."));
        }
        let (owner, hook) = self.hook.as_ref().unwrap();
        let owner = *owner;
        if !hook.enabled() || os::classic() != Some(owner) {
            return Err("Import window lost focus.".into());
        }
        let verify = self.last_check.elapsed() > Duration::from_millis(250);
        if verify {
            self.last_check = Instant::now();
        }
        STATE.with(|s| {
            let mut guard = s
                .try_borrow_mut()
                .map_err(|_| "Import listener unavailable.")?;
            let state = guard.as_mut().ok_or("Listener stopped.")?;
            let session = state.import.as_mut().ok_or("Wrong window.")?;
            if session.cancelled || state.heartbeat.elapsed() > TTL {
                return Err("Import keys stopped.".into());
            }
            state.heartbeat = Instant::now();
            let Some((at, choice)) = session.ready.take() else {
                if verify && !os::same_import(owner, &session.target) {
                    return Err("Import window changed.".into());
                }
                return Ok(None);
            };
            let send =
                |choice| at.elapsed() <= TTL && os::send_import(owner, &session.target, choice, at);
            if !send(choice) {
                return Err("Import action cancelled. Check the selection.".into());
            }
            if self.advance && choice != Choice::Toggle && !send(Choice::Next) {
                return Err("Could not advance. Verify the last selection.".into());
            }
            Ok(Some(match choice {
                Choice::Include => "Sent Include",
                Choice::Exclude => "Sent Exclude",
                Choice::Toggle => "Sent Toggle",
                Choice::Next => "Sent Next",
            }))
        })
    }
}
impl Drop for Import {
    fn drop(&mut self) {
        if self.hook.take().is_some() {
            let _ = STATE.try_with(|s| {
                if let Ok(mut g) = s.try_borrow_mut() {
                    *g = None;
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(down: bool) -> bool {
        dispatch(Event::Key {
            code: 12,
            down,
            shift: false,
            repeat: false,
        })
    }
    #[test]
    fn positive_identity_and_size_required() {
        assert!(large_enough((900., 640.), (1000., 800.)));
        for window in [(899., 640.), (900., 639.), (f64::NAN, 800.)] {
            assert!(!large_enough(window, (1000., 800.)))
        }
        let mut p = Profile::default();
        assert!(Import::arm(&p).is_err());
        p.shortcuts.import[0] = "Q".into();
        p.shortcuts.advance = true;
        let mut player = Import::arm(&p).unwrap();
        player.poll(&p).unwrap();
        assert!(!player.active());
        os::IMPORT.set(1);
        player.poll(&p).unwrap();
        assert!(player.active());
        assert!(key(true) && key(true) && key(false));
        assert_eq!(player.poll(&p).unwrap(), Some("Sent Include"));
        assert_eq!(os::SENT.take(), vec![Choice::Include, Choice::Next]);
        assert!(key(true));
        os::IMPORT.set(2);
        assert!(player.poll(&p).is_err());
        assert!(os::SENT.take().is_empty());
        os::IMPORT.set(0);
    }
}
