//! Relative adjustments. The on-screen practice pad and future platform
//! adapters supply normalized coordinates with a top-left origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lane {
    Normal,
    Precision,
    Select,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Motion {
    Adjust(i32),
    Select(i32),
}

#[derive(Default)]
pub struct Pad {
    pub visible: bool,
    drag: Option<Drag>,
}
struct Drag {
    aspect: f32,
    start: [f32; 2],
    prev: [f32; 2],
    lane: Option<Lane>,
    locked: bool,
    remainder: f32,
}
fn valid([x, y]: [f32; 2]) -> bool {
    (0.0..=1.).contains(&x) && (0.0..=1.).contains(&y)
}
impl Pad {
    pub fn cancel(&mut self) {
        self.drag = None;
    }
    pub fn active(&self) -> Option<Lane> {
        self.drag.as_ref().filter(|s| s.locked)?.lane
    }
    /// Coordinates are normalized per axis. Supply width / height in the
    /// same physical units so a 45-degree stroke stays ambiguous.
    pub fn begin(&mut self, pos: [f32; 2], aspect: f32) {
        self.cancel();
        let [x, y] = pos;
        if !aspect.is_finite()
            || aspect <= 0.
            || !valid(pos)
            || x < 0.1
            || (x > 0.9 && !(0.1..=0.9).contains(&y))
        {
            return;
        }
        let lane = if y < 0.1 {
            Some(Lane::Precision)
        } else if y > 0.9 {
            Some(Lane::Normal)
        } else if x > 0.9 {
            Some(Lane::Select)
        } else {
            None
        };
        self.drag = Some(Drag {
            aspect,
            start: pos,
            prev: pos,
            lane,
            locked: false,
            remainder: 0.,
        });
    }
    pub fn sample(&mut self, pos: [f32; 2]) -> Option<Motion> {
        if !valid(pos) {
            self.cancel();
            return None;
        }
        let d = self.drag.as_mut()?;
        let [x, y] = pos;
        let [sx, sy] = d.start;
        if (sy < 0.1 && y > 0.18) || (sy > 0.9 && y < 0.82) || (sx > 0.9 && x < 0.82) {
            self.cancel();
            return None;
        }
        if !d.locked {
            let dx = (x - sx).abs();
            let dy = (y - sy).abs();
            if dx.max(dy) < 0.015 {
                return None;
            }
            let physical_dx = dx * d.aspect;
            let candidate = if physical_dx >= dy * 1.5 {
                Lane::Normal
            } else if dy >= physical_dx * 1.5 {
                Lane::Select
            } else {
                if dx.max(dy) > 0.06 {
                    self.cancel()
                }
                return None;
            };
            if let Some(lane) = d.lane {
                if (lane == Lane::Select) != (candidate == Lane::Select) {
                    self.cancel();
                    return None;
                }
            } else {
                d.lane = Some(candidate)
            }
            d.locked = true;
        }
        let lane = d.lane?;
        let delta = if lane == Lane::Select {
            y - d.prev[1]
        } else {
            x - d.prev[0]
        };
        d.prev = pos;
        if d.remainder * delta < 0. {
            d.remainder = 0.
        }
        d.remainder += delta;
        let stride = match lane {
            Lane::Normal => 0.03,
            Lane::Precision => 0.09,
            Lane::Select => 0.12,
        };
        let steps = (d.remainder / stride).trunc() as i32;
        d.remainder -= steps as f32 * stride;
        match (steps, lane) {
            (0, _) => None,
            (_, Lane::Select) => Some(Motion::Select(steps)),
            _ => Some(Motion::Adjust(steps)),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_drag_never_selects_and_edits() {
        let mut p = Pad::default();
        p.begin([0.5, 0.5], 1.);
        assert_eq!(p.sample([0.51, 0.505]), None);
        assert_eq!(p.sample([0.565, 0.505]), Some(Motion::Adjust(2)));
        assert_eq!(p.sample([0.565, 0.85]), None);
        p.cancel();
        assert_eq!(p.sample([0.9, 0.85]), None);
        p.begin([0.5, 0.5], 1.);
        assert_eq!(p.sample([0.51, 0.25]), Some(Motion::Select(-2)));
        assert_eq!(p.sample([0.9, 0.25]), None);
    }
    #[test]
    fn direction_uses_display_distance_and_steps_use_fractional_travel() {
        let mut p = Pad::default();
        for aspect in [0.5, 1., 2.85] {
            p.begin([0.5, 0.5], aspect);
            assert_eq!(p.sample([0.5 + 0.15 / aspect, 0.65]), None);
            assert_eq!(p.sample([0.5, 0.8]), None);
            assert_eq!(p.active(), None);
        }
        p.begin([0.5, 0.5], 3.);
        assert_eq!(p.sample([0.57, 0.60]), Some(Motion::Adjust(2)));
        p.begin([0.5, 0.5], f32::NAN);
        assert_eq!(p.sample([0.7, 0.5]), None);
    }
    #[test]
    fn lanes_and_drift() {
        let mut p = Pad::default();
        for (start, end, want) in [
            ([0.4, 0.05], [0.59, 0.05], Some(Motion::Adjust(2))),
            ([0.4, 0.95], [0.59, 0.95], Some(Motion::Adjust(6))),
            ([0.95, 0.4], [0.95, 0.65], Some(Motion::Select(2))),
            ([0.95, 0.02], [0.95, 0.65], None),
            ([0.4, 0.05], [0.6, 0.21], None),
            ([0.4, 0.5], [0.6, 0.7], None),
            ([0.4, 0.5], [f32::NAN, 0.5], None),
        ] {
            p.begin(start, 1.);
            assert_eq!(p.sample(end), want);
        }
    }
    #[test]
    fn fractional_motion_reverses_without_a_catch_up_jump() {
        let mut p = Pad::default();
        p.begin([0.5, 0.5], 1.);
        assert_eq!(p.sample([0.52, 0.5]), None);
        assert_eq!(p.sample([0.535, 0.5]), Some(Motion::Adjust(1)));
        assert_eq!(p.sample([0.504, 0.5]), Some(Motion::Adjust(-1)));
    }
}
