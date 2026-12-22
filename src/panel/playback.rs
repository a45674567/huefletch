//! One foreground performance at a time. The caller checks window focus
//! before every tick. No timer or worker can advance a stopped sequence.
use super::*;
use crate::commands::Operation;
#[derive(Default)]
pub struct Playback {
    scope: Option<Space>,
    pending: Option<(u64, Duration)>,
    queue: VecDeque<Operation>,
    ready: Option<Instant>,
}
impl Playback {
    pub fn live(&self) -> bool {
        self.scope.is_some()
    }
    pub fn running(&self) -> bool {
        self.pending.is_some() || !self.queue.is_empty()
    }
    pub fn stop(&mut self) {
        *self = Self::default()
    }
    pub fn arm(&mut self, p: &mut Panel, scope: Space) {
        if p.online
            && !p.busy()
            && scope == p.space
            && matches!(scope, Space::Develop | Space::Library)
        {
            p.unlink("Keyboard live. Escape stops playback.");
            self.stop();
            self.scope = Some(scope);
        }
    }
    pub fn start(&mut self, p: &mut Panel, ops: Vec<Operation>) -> bool {
        if !self.live() || self.running() || p.busy() || !(1..=50).contains(&ops.len()) {
            return false;
        }
        let scope = p.space.name().to_ascii_lowercase();
        if ops.iter().any(|o| o.request(&scope).is_none()) {
            p.note = "Unsupported action or step outside the Lightroom range".into();
            self.stop();
            return false;
        }
        self.queue = ops.into();
        self.tick(p, Instant::now());
        self.live()
    }
    pub fn tick(&mut self, p: &mut Panel, now: Instant) {
        let Some(scope) = self.scope else { return };
        if !p.online || scope != p.space || p.ticket.is_some() {
            self.stop();
            return;
        }
        if let Some((id, delay)) = self.pending {
            if p.pending.as_ref().is_some_and(|r| r.id == id) {
                return;
            }
            if p.key_ack.take() != Some(id) {
                self.stop();
                return;
            }
            self.pending = None;
            if self.queue.is_empty() {
                return;
            }
            self.ready = Some(now + delay);
        }
        if p.busy() {
            self.stop();
            return;
        }
        if let Some(t) = self.ready {
            if t > now {
                return;
            }
            if now.duration_since(t) > Duration::from_millis(500) {
                self.stop();
                p.note = "Delayed macro stopped. Review the last step.".into();
                return;
            }
        }
        if let Some(op) = self.queue.pop_front() {
            let Some(m) = op.request(&scope.name().to_ascii_lowercase()) else {
                self.stop();
                return;
            };
            let delay = if let Operation::Action(s) = &op {
                s.delay
            } else {
                0.
            };
            self.ready = None;
            p.note = format!("Sending {}", op.label());
            p.issue(Kind::Keyboard, m);
            self.pending = Some((p.id, Duration::from_secs_f64(delay)));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::Step;
    fn session() -> (Panel, Playback, Instant) {
        let mut p = Panel {
            space: Space::Library,
            online: true,
            ..Default::default()
        };
        let mut b = Playback::default();
        b.arm(&mut p, Space::Library);
        let mut s = Step::new("rating", Some("5"));
        s.delay = 0.5;
        assert!(b.start(
            &mut p,
            vec![
                Operation::Action(s),
                Operation::Action(Step::new("nextPhoto", None))
            ]
        ));
        assert_eq!(p.take_request().unwrap()["argument"], "5");
        (p, b, Instant::now())
    }
    fn ack(p: &mut Panel, ok: bool) {
        p.receive(json!({"kind":"ack","version":5,"id":p.id,"accepted":ok}))
    }
    #[test]
    fn delay_begins_after_matching_ack() {
        let (mut p, mut b, t) = session();
        b.tick(&mut p, t);
        assert!(p.take_request().is_none());
        ack(&mut p, true);
        b.tick(&mut p, t);
        b.tick(&mut p, t + Duration::from_millis(499));
        assert!(p.take_request().is_none());
        b.tick(&mut p, t + Duration::from_millis(500));
        assert_eq!(p.take_request().unwrap()["name"], "nextPhoto");
        ack(&mut p, true);
        b.tick(&mut p, t + Duration::from_secs(1));
        assert!(!b.running());
        assert!(b.live());
    }
    #[test]
    fn no_followup_after_cancellation_rejection_workspace_change_or_sleep() {
        for n in 0..5 {
            let (mut p, mut b, t) = session();
            if n == 0 {
                b.stop()
            }
            ack(&mut p, n != 1);
            b.tick(&mut p, t);
            if n == 2 {
                p.space = Space::Develop
            }
            if n == 3 {
                p.disconnected("Closed")
            }
            b.tick(
                &mut p,
                t + Duration::from_millis(if n == 4 { 1600 } else { 500 }),
            );
            assert!(!b.live());
            assert!(p.take_request().is_none());
        }
    }
}
