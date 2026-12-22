//! One bounded inbox per device. Enumeration and lifetime management stay
//! off the egui thread. The driver callback only forwards three-byte messages.
use super::*;
use huefletch::midi::{Control, Mapping, Plan, Session};
use midir::MidiInput;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, TryRecvError},
    },
    thread,
};
type Source = (String, String);
type Scan = Receiver<Result<Vec<Source>, String>>;
type Packet = (Instant, [u8; 3]);
fn sources() -> Result<Vec<Source>, String> {
    let input = MidiInput::new("Huefletch inputs").map_err(|e| e.to_string())?;
    Ok(input
        .ports()
        .iter()
        .filter_map(|port| input.port_name(port).ok().map(|name| (port.id(), name)))
        .collect())
}
struct Port {
    source: Source,
    rx: Receiver<Packet>,
    overflow: Arc<AtomicBool>,
    status: Receiver<Result<(), String>>,
    _stop: mpsc::Sender<()>,
    opened: bool,
}
impl Port {
    fn open(source: Source) -> Self {
        let (tx, rx) = mpsc::sync_channel(32);
        let overflow = Arc::new(AtomicBool::new(false));
        let flag = overflow.clone();
        let (stop, cancel) = mpsc::channel();
        let (status_tx, status) = mpsc::channel();
        let expected = source.clone();
        thread::spawn(move || {
            let run = || -> Result<(), String> {
                let input = MidiInput::new("Huefletch").map_err(|e| e.to_string())?;
                let port = input
                    .ports()
                    .into_iter()
                    .find(|p| {
                        p.id() == expected.0 && input.port_name(p).as_ref() == Ok(&expected.1)
                    })
                    .ok_or("MIDI input no longer available")?;
                let _connection = input
                    .connect(
                        &port,
                        "Huefletch controls",
                        move |_, bytes, _| {
                            if Control::parse(bytes).is_some()
                                && tx
                                    .try_send((Instant::now(), [bytes[0], bytes[1], bytes[2]]))
                                    .is_err()
                            {
                                flag.store(true, Ordering::Release)
                            }
                        },
                        (),
                    )
                    .map_err(|e| e.to_string())?;
                if status_tx.send(Ok(())).is_err() {
                    return Ok(());
                }
                while let Err(RecvTimeoutError::Timeout) =
                    cancel.recv_timeout(Duration::from_secs(1))
                {
                    if !sources()?.contains(&expected) {
                        return Err(
                            "MIDI device disconnected. Reconnect and practice again.".into()
                        );
                    }
                }
                Ok(())
            };
            if let Err(e) = run() {
                let _ = status_tx.send(Err(e));
            }
        });
        Self {
            source,
            rx,
            overflow,
            status,
            _stop: stop,
            opened: false,
        }
    }
    fn check(&mut self) -> Result<(), String> {
        loop {
            match self.status.try_recv() {
                Ok(Ok(())) => self.opened = true,
                Ok(Err(e)) => return Err(e),
                Err(TryRecvError::Disconnected) => return Err("MIDI service stopped.".into()),
                Err(TryRecvError::Empty) => return Ok(()),
            }
        }
    }
    fn drain(&self, cutoff: Instant) -> Option<Vec<[u8; 3]>> {
        let mut bytes = Vec::new();
        // Never partially apply an old or overflowing batch.
        for (at, packet) in self.rx.try_iter().take(33) {
            // A packet with the same clock tick as a focus change cannot
            // be proven to belong to the new target. Fail closed.
            if at <= cutoff {
                continue;
            }
            if at.elapsed() > Duration::from_millis(150) || bytes.len() >= 32 {
                return None;
            }
            bytes.push(packet)
        }
        if self.overflow.swap(false, Ordering::AcqRel) {
            return None;
        }
        Some(bytes)
    }
}
pub struct Controller {
    scan: Option<Scan>,
    port: Option<Port>,
    cutoff: Instant,
    permitted: bool,
    pub sources: Vec<Source>,
    pub session: Session,
    pub status: String,
}
impl Controller {
    pub fn new(profile: &Profile) -> Self {
        Self {
            scan: None,
            port: None,
            cutoff: Instant::now(),
            permitted: false,
            sources: Vec::new(),
            session: Session::new(Mapping::from_profile(profile), false),
            status: String::new(),
        }
    }
    pub fn allowed(&self) -> bool {
        self.session.live() && self.permitted
    }
    pub fn active(&self) -> bool {
        self.port.is_some() || self.scan.is_some()
    }
    pub fn scanning(&self) -> bool {
        self.scan.is_some()
    }
    pub fn selected(&self) -> Option<&str> {
        self.port.as_ref().map(|p| p.source.1.as_str())
    }
    pub fn refresh(&mut self) {
        if self.active() {
            return;
        }
        self.sources.clear();
        self.status = "Looking for MIDI inputs…".into();
        let (tx, rx) = mpsc::channel();
        self.scan = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(sources());
        });
    }
    pub fn connect(&mut self, source: Source, p: &Profile) {
        *self = Self::new(p);
        let map = match Mapping::load(&source.0, p) {
            Ok(m) => m,
            Err(e) => {
                self.status = e.to_string();
                return;
            }
        };
        self.session = Session::new(map, true);
        self.port = Some(Port::open(source));
        self.status = "Opening input…".into();
    }
    pub fn save(&mut self) {
        if let Some(port) = &self.port {
            self.status = match self.session.map().save(&port.source.0) {
                Ok(()) => "Mapping saved for this input.".into(),
                Err(e) => e.to_string(),
            }
        }
    }
    pub fn invalidate(&mut self) {
        self.cutoff = Instant::now();
        self.permitted = false;
    }
    pub fn pause(&mut self, reason: &str) {
        self.invalidate();
        self.session.stop(reason)
    }
    pub fn changed_profile(&mut self, p: &Profile) {
        if self.port.is_none() {
            *self = Self::new(p)
        } else {
            self.pause("Profile changed. Check the dial again.")
        }
    }
    fn poll(&mut self, p: &Profile, permitted: bool) -> Vec<huefletch::midi::Move> {
        if let Some(scan) = &self.scan {
            match scan.try_recv() {
                Ok(Ok(list)) => {
                    self.sources = list;
                    self.scan = None;
                    self.status = if self.sources.is_empty() {
                        "No MIDI inputs found."
                    } else {
                        "Choose an input."
                    }
                    .into()
                }
                Ok(Err(e)) => {
                    self.scan = None;
                    self.status = format!("MIDI input unavailable. {e}")
                }
                Err(TryRecvError::Disconnected) => {
                    self.scan = None;
                    self.status = "MIDI discovery stopped.".into()
                }
                _ => {}
            }
        }
        let Some(port) = &mut self.port else {
            return vec![];
        };
        let opening = !port.opened;
        if let Err(e) = port.check() {
            *self = Self::new(p);
            self.status = e;
            return vec![];
        }
        if !port.opened {
            return vec![];
        }
        if opening {
            self.cutoff = Instant::now();
            self.status.clear()
        }
        if self.session.live() && permitted != self.permitted {
            self.cutoff = Instant::now();
            self.permitted = permitted;
        }
        let Some(batch) = port.drain(self.cutoff) else {
            self.pause("Delayed or overflowing MIDI input discarded. Test the dial again.");
            return vec![];
        };
        let learning = self.session.learning();
        let actions = self.session.receive(&batch, permitted);
        if learning.is_some() && self.session.learning().is_none() {
            self.invalidate()
        }
        actions
    }
}
impl App {
    pub fn poll_midi(&mut self, focused: bool) -> Vec<huefletch::midi::Move> {
        if !self.controller.active() {
            return Vec::new();
        }
        #[cfg(any(windows, target_os = "macos"))]
        let front = self.controller.session.live() && native::classic_frontmost();
        #[cfg(not(any(windows, target_os = "macos")))]
        let front = focused && self.page == Page::Edit;
        #[cfg(any(windows, target_os = "macos"))]
        let _ = focused;
        let permitted = self.panel.linked()
            && front
            && !self.configure
            && !self.radial
            && self.menu_draft.is_none()
            && self.last_frame.elapsed() < Duration::from_millis(300);
        self.controller.poll(&self.profile, permitted)
    }
    pub fn apply_midi(&mut self, actions: &[huefletch::midi::Move]) {
        if actions.is_empty() || !self.controller.allowed() {
            return;
        }
        let ids = self.ids();
        let Some(plan) = Plan::build(actions, ids.len(), self.focus, self.profile.coarse) else {
            self.controller
                .pause("Fast changes discarded. Check the slider before continuing.");
            return;
        };
        if let Some((index, ticks)) = plan.adjustment {
            let key = &ids[index];
            if self.panel.busy() && self.panel.pending_edit(key).is_none() {
                self.controller
                    .pause("Lightroom is busy. Verify the last edit before continuing.");
                return;
            }
            let (Some(r), Some(p)) = (self.reading(key), param(key)) else {
                return;
            };
            let steps = self.profile.increments(p);
            let amount = (steps[0] * f64::from(ticks[0]) + steps[1] * f64::from(ticks[1]))
                * self.profile.step;
            self.outside = cfg!(any(windows, target_os = "macos"));
            self.set(key, Some((r.value + amount).clamp(r.minimum, r.maximum)));
            if let Some(edit) = self.queued.as_mut() {
                edit.midi = true
            }
            self.outside = false;
        }
        self.input_count = self.input_count.saturating_add(actions.len() as u32);
        self.profile.coarse = plan.coarse;
        self.focus = plan.focus;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use huefletch::midi::Move;
    #[test]
    fn callback_queue_respects_focus_cutoff_and_port_lifetime() {
        let p = Profile::default();
        let mut c = Controller::new(&p);
        let (tx, rx) = mpsc::sync_channel(32);
        let (status_tx, status) = mpsc::channel();
        let (stop, _) = mpsc::channel();
        let overflow = Arc::new(AtomicBool::new(false));
        c.port = Some(Port {
            source: ("test".into(), "input".into()),
            rx,
            overflow: overflow.clone(),
            status,
            _stop: stop,
            opened: false,
        });
        c.session = Session::new(Mapping::from_profile(&p), true);
        // Do not rely on the host clock advancing between calls.
        let send = |v, at| tx.send((at, [176, 16, v])).unwrap();
        let after = |c: &Controller| c.cutoff + Duration::from_millis(1);
        status_tx.send(Ok(())).unwrap();
        send(1, Instant::now());
        assert!(c.poll(&p, false).is_empty());
        assert_eq!(c.session.directions(), [false, false]);
        send(1, after(&c));
        send(127, after(&c));
        assert!(c.poll(&p, false).is_empty());
        assert!(c.session.enable());
        send(1, Instant::now());
        assert!(c.poll(&p, true).is_empty());
        send(127, c.cutoff);
        send(1, after(&c));
        assert_eq!(c.poll(&p, true), [Move::Turn(1)]);
        send(1, Instant::now());
        assert!(c.poll(&p, false).is_empty());
        assert!(!c.allowed());
        send(127, Instant::now());
        assert!(c.poll(&p, true).is_empty());
        send(1, Instant::now());
        overflow.store(true, Ordering::Release);
        assert!(c.poll(&p, true).is_empty());
        assert!(!c.session.live());
        send(1, after(&c));
        send(127, after(&c));
        c.poll(&p, false);
        assert!(c.session.enable());
        c.poll(&p, true);
        send(1, Instant::now());
        drop(status_tx);
        assert!(c.poll(&p, true).is_empty());
        assert!(!c.active());
        assert!(!c.allowed());
        assert!(tx.try_send((Instant::now(), [176, 16, 1])).is_err());
    }
    #[test]
    fn stale_batch_is_discarded_in_full() {
        let (tx, rx) = mpsc::sync_channel(32);
        let (_status_tx, status) = mpsc::channel();
        let (stop, _) = mpsc::channel();
        let port = Port {
            source: ("test".into(), "input".into()),
            rx,
            overflow: Arc::new(AtomicBool::new(false)),
            status,
            _stop: stop,
            opened: true,
        };
        let cutoff = Instant::now() - Duration::from_secs(2);
        tx.send((Instant::now() - Duration::from_secs(1), [176, 16, 127]))
            .unwrap();
        tx.send((Instant::now(), [176, 16, 1])).unwrap();
        assert!(port.drain(cutoff).is_none());
        assert!(port.drain(Instant::now()).unwrap().is_empty());
    }
}
