//! A separate, explicitly armed Play keys session. Only mapped intents leave
//! the target-specific callback. No raw keys or text enter the playback queue.
use super::*;
use huefletch::gestures::Action;

pub(super) struct Session {
    scope: Context,
    cancelled: bool,
    ready: Option<(Instant, Vec<Intent>)>,
    combo: Option<Tap>,
}
pub struct Player {
    started: Instant,
    attached: Option<(usize, os::Hook)>,
    library: bool,
}
pub(super) fn special(code: u16) -> Option<&'static str> {
    #[cfg(all(windows, not(test)))]
    let codes = [15, 1, 41, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 87, 88];
    #[cfg(any(test, not(windows)))]
    let codes = [
        48, 53, 50, 122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111,
    ];
    let names = [
        "Tab", "Escape", "Grave", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10",
        "F11", "F12",
    ];
    codes.iter().position(|n| *n == code).map(|i| names[i])
}
impl State {
    pub(super) fn perform(&mut self, event: Event) -> (bool, Option<Tap>) {
        let pass = (false, None);
        let session = self.session.as_mut().unwrap();
        if session.cancelled
            || self.heartbeat.elapsed() > TTL
            || !os::front(self.owner)
            || matches!(event, Event::Cancel)
        {
            session.cancelled = true;
            return pass;
        }
        let input = match event {
            Event::Key {
                code,
                down,
                shift,
                repeat,
            } => {
                if special(code) == Some("Escape") {
                    session.cancelled = true;
                    return pass;
                }
                let Some(base) = os::position(code)
                    .map(|k| k.to_string())
                    .or_else(|| special(code).map(str::to_owned))
                else {
                    if down {
                        session.cancelled = true
                    }
                    return pass;
                };
                if down {
                    let chord = if shift {
                        format!("Shift+{base}")
                    } else {
                        base.clone()
                    };
                    if !repeat
                        && (!os::allowed(self.owner)
                            || !os::front(self.owner)
                            || self.heartbeat.elapsed() > TTL)
                    {
                        session.cancelled = true;
                        return pass;
                    }
                    self.last_press = Instant::now();
                    if !repeat && !self.engine.engaged() {
                        let tap = Tap { code, shift };
                        if self.map.combo.as_ref() == Some(&chord) {
                            session.combo = Some(tap)
                        } else if self
                            .map
                            .slots
                            .values()
                            .any(|s| s.dial.as_ref().is_some_and(|d| d == &base || d == &chord))
                        {
                            self.tap = Some(tap)
                        }
                    }
                    Input::Down(chord, repeat)
                } else {
                    Input::Up(base)
                }
            }
            Event::Arrow { right, down, shift } => {
                let key = if right { "ArrowRight" } else { "ArrowLeft" };
                if down {
                    Input::Down(
                        if shift {
                            format!("Shift+{key}")
                        } else {
                            key.into()
                        },
                        false,
                    )
                } else {
                    Input::Up(key.into())
                }
            }
            Event::Scroll {
                amount,
                continuous,
                shift,
                momentum,
            } => {
                if !self.engine.needs_scroll() {
                    return pass;
                }
                Input::Wheel {
                    amount,
                    continuous,
                    shift,
                    momentum,
                }
            }
            Event::Cancel => return pass,
        };
        let down = matches!(input, Input::Down(_, false));
        let out = self.engine.handle(
            &self.map,
            session.scope,
            input,
            self.started.elapsed().as_secs_f64(),
            || false,
        );
        let replay = if !self.engine.engaged() {
            self.tap.take().or_else(|| session.combo.take())
        } else {
            None
        };
        let intents: Vec<_> = out
            .intents
            .into_iter()
            .filter(|intent| {
                matches!(
                    intent,
                    Intent::Action(Action::Command(_)) | Intent::Adjust(..) | Intent::Reveal(_)
                )
            })
            .collect();
        if !intents.is_empty() && session.ready.is_none() {
            session.ready = Some((Instant::now(), intents));
        }
        match out.decision {
            Decision::Consume => (true, None),
            Decision::Replay(_) => (!down, replay),
            Decision::Pass => {
                if down {
                    session.cancelled = true
                }
                pass
            }
        }
    }
}
impl Player {
    pub fn new(library: bool) -> Result<Self, String> {
        os::permission()?;
        Ok(Self {
            started: Instant::now(),
            attached: None,
            library,
        })
    }
    pub fn attached(&self) -> bool {
        self.attached.is_some()
    }
    pub fn poll(&mut self, profile: &Profile, running: bool) -> Result<Vec<Intent>, String> {
        let Some(owner) = os::classic() else {
            if self.attached.is_none() && self.started.elapsed() < Duration::from_secs(12) {
                return Ok(vec![]);
            }
            return Err("Classic lost focus or activation timed out.".into());
        };
        if self.attached.is_none() {
            if !os::allowed(owner) || !os::front(owner) {
                return Err("Select the photo canvas before enabling Classic keys.".into());
            }
            let mut state = State::new(owner, profile, &[]);
            state.map = profile.performance(if self.library { "library" } else { "develop" });
            state.map.reference = None;
            state.map.palette = None;
            state.map.pause = None;
            state.session = Some(Session {
                scope: if self.library {
                    Context::Library
                } else {
                    Context::Develop
                },
                cancelled: false,
                ready: None,
                combo: None,
            });
            let hook = os::Hook::new(owner)?;
            STATE.with(|s| *s.borrow_mut() = Some(state));
            self.attached = Some((owner, hook));
        }
        if !self
            .attached
            .as_ref()
            .is_some_and(|(id, h)| *id == owner && h.enabled())
        {
            return Err("Classic window changed or listener stopped.".into());
        }
        let ready = STATE
            .with(|s| {
                let mut guard = s.try_borrow_mut().ok()?;
                let state = guard.as_mut()?;
                let session = state.session.as_mut()?;
                if session.cancelled || state.heartbeat.elapsed() > TTL {
                    return None;
                }
                state.heartbeat = Instant::now();
                if state
                    .tap
                    .or(session.combo)
                    .is_some_and(|t| os::released(t.code, state.last_press.elapsed()))
                {
                    state.engine.cancel();
                    state.tap = None;
                    session.combo = None;
                }
                Some(session.ready.take())
            })
            .ok_or("Playback stopped after a focus or input change.")?;
        if (running || ready.is_some())
            && (!os::allowed(owner) || !os::front(owner) || os::classic() != Some(owner))
        {
            return Err("Check the active Classic window before resuming.".into());
        }
        if let Some((at, intents)) = ready {
            if at.elapsed() > TTL {
                return Err("Expired keyboard input discarded.".into());
            }
            return Ok(intents);
        }
        Ok(vec![])
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        if self.attached.take().is_some() {
            let _ = STATE.try_with(|s| {
                if let Ok(mut state) = s.try_borrow_mut() {
                    *state = None
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(code: u16, down: bool) -> bool {
        dispatch(Event::Key {
            code,
            down,
            shift: false,
            repeat: false,
        })
    }
    #[test]
    fn foreground_keys_stop_on_focus_changes() {
        let p = Profile::default();
        let mut player = Player::new(false).unwrap();
        assert!(!player.attached());
        assert!(player.poll(&p, false).unwrap().is_empty());
        assert!(player.attached());
        assert!(key(48, true));
        assert!(key(0, true));
        assert!(key(0, false));
        assert!(key(48, false));
        assert_eq!(
            player.poll(&p, false).unwrap(),
            vec![Intent::Action(Action::Command("Combo+A".into()))]
        );
        os::CANVAS.set(false);
        assert!(player.poll(&p, true).is_err());
        assert!(!key(12, true));
        os::CANVAS.set(true);
        assert!(player.poll(&p, false).is_err());
    }
    #[test]
    fn steps_never_replay_and_stale_input_is_discarded() {
        let mut p = Profile::default();
        p.bind(huefletch::controls::Binding::Increase, "Exposure", "G");
        let mut player = Player::new(false).unwrap();
        player.poll(&p, false).unwrap();
        assert!(key(5, true));
        assert!(key(5, false));
        assert_eq!(
            player.poll(&p, false).unwrap(),
            vec![Intent::Adjust("develop/Exposure".into(), 0.05)]
        );
        assert!(os::REPLAY.take().is_none());
        assert!(key(5, true));
        os::OWNER.set(8);
        assert!(player.poll(&p, false).is_err());
        os::OWNER.set(7);
    }
}
