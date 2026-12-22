//! Relative MIDI 1.0 control, independent of the window and MIDI driver.
//! A batch is decoded completely before any changes can reach an editor.
use crate::{controls::Profile, storage};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, io, path::PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Role {
    Dial,
    Previous,
    Next,
    Step,
}
impl Role {
    pub const ALL: [Self; 4] = [Self::Dial, Self::Previous, Self::Next, Self::Step];
    pub fn label(self) -> &'static str {
        [
            "Turn dial",
            "Previous slider",
            "Next slider",
            "Switch step size",
        ][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Control {
    pub channel: u8,
    pub number: u8,
    pub note: bool,
}
impl Control {
    pub fn cc(channel: u8, number: u8) -> Self {
        Self {
            channel,
            number,
            note: false,
        }
    }
    pub fn label(self) -> String {
        format!(
            "Ch {}   ·   {} {}",
            self.channel,
            if self.note { "Note" } else { "CC" },
            self.number
        )
    }
    pub fn parse(bytes: &[u8]) -> Option<(Self, u8)> {
        let &[status, number, value] = bytes else {
            return None;
        };
        let command = status & 0xf0;
        if !matches!(command, 0x80 | 0x90 | 0xb0) || number > 127 || value > 127 {
            return None;
        }
        let control = Self {
            channel: (status & 15) + 1,
            number,
            note: command != 0xb0,
        };
        Some((control, if command == 0x80 { 0 } else { value }))
    }
}

pub fn ticks(format: u8, value: u8) -> Option<i32> {
    if value > 127 {
        return None;
    }
    let x = i32::from(value);
    let delta = match format {
        0 if x >= 64 => x - 128,
        0 => x,
        1 => x - 64,
        2 if x >= 64 => 64 - x,
        2 => x,
        _ => return None,
    };
    (delta.abs() <= 8).then_some(delta)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    version: u8,
    pub format: u8,
    pub reverse: bool,
    controls: [Option<Control>; 4],
}
impl Mapping {
    pub fn from_profile(p: &Profile) -> Self {
        Self {
            version: 1,
            format: p.format,
            reverse: p.inverted,
            controls: [Some(Control::cc(p.channel, p.cc)), None, None, None],
        }
    }
    pub fn get(&self, role: Role) -> Option<Control> {
        self.controls[role as usize]
    }
    pub fn set(&mut self, role: Role, control: Option<Control>) -> Result<(), &'static str> {
        let mut next = self.clone();
        next.controls[role as usize] = control;
        if !next.valid() {
            return Err("Choose an unused control. The dial requires relative CC messages.");
        }
        *self = next;
        Ok(())
    }
    pub fn valid(&self) -> bool {
        let mut used = BTreeSet::new();
        self.version == 1
            && self.format < 3
            && !self.get(Role::Dial).is_some_and(|c| c.note)
            && self
                .controls
                .iter()
                .flatten()
                .all(|c| (1..=16).contains(&c.channel) && c.number < 128 && used.insert(c))
    }
    fn path(id: &str) -> io::Result<PathBuf> {
        if id.is_empty() {
            return Err(io::Error::other("MIDI input has no stable identifier"));
        }
        let hash = Sha256::digest(id.as_bytes());
        Ok(storage::home()?
            .join("controllers")
            .join(format!("{hash:x}.json")))
    }
    pub fn load(id: &str, profile: &Profile) -> io::Result<Self> {
        let path = Self::path(id)?;
        if !path.try_exists()? {
            return Ok(Self::from_profile(profile));
        }
        let meta = fs::symlink_metadata(&path)?;
        if meta.is_file() && meta.len() <= 4096 {
            let map: Self = serde_json::from_slice(&fs::read(path)?)?;
            if map.valid() {
                return Ok(map);
            }
        }
        Err(io::Error::other("Invalid MIDI mapping"))
    }
    pub fn save(&self, id: &str) -> io::Result<()> {
        if !self.valid() {
            return Err(io::Error::other("Invalid MIDI mapping"));
        }
        storage::atomic(&Self::path(id)?, &serde_json::to_vec_pretty(self)?, true)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    Turn(i32),
    Previous,
    Next,
    Step,
}
#[derive(Debug, Default)]
pub struct Practice {
    pub index: usize,
    pub coarse: bool,
    pub values: [i32; 3],
}
impl Practice {
    pub fn apply(&mut self, action: Move) {
        match action {
            Move::Turn(n) => {
                self.values[self.index] =
                    (self.values[self.index] + n * if self.coarse { 5 } else { 1 }).clamp(-100, 100)
            }
            Move::Previous => self.index = (self.index + 2) % 3,
            Move::Next => self.index = (self.index + 1) % 3,
            Move::Step => self.coarse = !self.coarse,
        }
    }
}

#[derive(Debug)]
pub struct Session {
    map: Mapping,
    hardware: bool,
    live: bool,
    learning: Option<Role>,
    pressed: BTreeSet<Control>,
    directions: [bool; 2],
    pub sample: Practice,
    pub last: String,
    pub note: String,
}
impl Session {
    pub fn new(map: Mapping, hardware: bool) -> Self {
        Self {
            map,
            hardware,
            live: false,
            learning: None,
            pressed: BTreeSet::new(),
            directions: [false; 2],
            sample: Practice::default(),
            last: String::new(),
            note: "Turn the dial in both directions to test it.".into(),
        }
    }
    pub fn map(&self) -> &Mapping {
        &self.map
    }
    pub fn live(&self) -> bool {
        self.live
    }
    pub fn learning(&self) -> Option<Role> {
        self.learning
    }
    pub fn directions(&self) -> [bool; 2] {
        self.directions
    }
    pub fn can_enable(&self) -> bool {
        self.hardware
            && !self.live
            && self.learning.is_none()
            && self.directions == [true, true]
            && self.map.valid()
            && self.map.get(Role::Dial).is_some()
    }
    pub fn enable(&mut self) -> bool {
        if !self.can_enable() {
            return false;
        }
        self.live = true;
        self.pressed.clear();
        self.note = "Live MIDI is on for the linked selection.".into();
        true
    }
    pub fn stop(&mut self, msg: &str) {
        self.live = false;
        self.learning = None;
        self.pressed.clear();
        self.directions = [false; 2];
        self.note = msg.into();
    }
    pub fn replace(&mut self, map: Mapping) {
        self.stop("Mapping changed. Check both dial directions again.");
        if map.valid() {
            self.map = map
        } else {
            self.note = "Invalid MIDI settings.".into()
        }
    }
    pub fn learn(&mut self, role: Role) {
        let cancel = self.learning == Some(role);
        self.stop("Learning canceled.");
        if !cancel {
            self.learning = Some(role);
            self.note = if role == Role::Dial {
                "Turn the encoder by one tick."
            } else {
                "Press and release an unused button."
            }
            .into()
        }
    }
    pub fn receive(&mut self, bytes: &[[u8; 3]], permitted: bool) -> Vec<Move> {
        if bytes.len() > 32 {
            self.stop("Input burst discarded. Test both directions again.");
            return vec![];
        }
        if self.live && !permitted {
            self.pressed.clear();
            return vec![];
        }
        let mut actions = Vec::new();
        for (index, raw) in bytes.iter().enumerate() {
            let Some((control, value)) = Control::parse(raw) else {
                continue;
            };
            self.last = format!("{}   ·   {}", control.label(), value);
            if let Some(role) = self.learning {
                if value == 0 {
                    continue;
                }
                if role == Role::Dial
                    && (control.note || !ticks(self.map.format, value).is_some_and(|n| n != 0))
                {
                    self.note = "Choose a relative CC encoder with the correct format.".into();
                    return vec![];
                }
                match self.map.set(role, Some(control)) {
                    Ok(()) => {
                        self.stop("Learned. Verify both directions in practice.");
                        if role != Role::Dial
                            && !bytes[index + 1..]
                                .iter()
                                .any(|b| Control::parse(b) == Some((control, 0)))
                        {
                            self.pressed.insert(control);
                        }
                    }
                    Err(e) => self.note = e.into(),
                }
                // Discard the rest of a learning batch. A release in that batch
                // must still re-arm the newly learned momentary button.
                return vec![];
            }
            let Some(role) = Role::ALL
                .into_iter()
                .find(|r| self.map.get(*r) == Some(control))
            else {
                continue;
            };
            if role == Role::Dial {
                let Some(n) = ticks(self.map.format, value) else {
                    self.stop("Check the encoder format. Use relative steps of 1–8 ticks.");
                    return vec![];
                };
                if n != 0 {
                    actions.push(Move::Turn(if self.map.reverse { -n } else { n }))
                }
            } else if value == 0 {
                self.pressed.remove(&control);
            } else if self.pressed.insert(control) {
                actions.push(match role {
                    Role::Previous => Move::Previous,
                    Role::Next => Move::Next,
                    _ => Move::Step,
                })
            }
        }
        if self.live {
            return actions;
        }
        for action in actions {
            self.sample.apply(action);
            if let Move::Turn(n) = action {
                self.directions[usize::from(n > 0)] = true;
                self.note = if self.directions == [true, true] {
                    "Both directions received. Check the values."
                } else {
                    "Now turn the dial the other way."
                }
                .into()
            }
        }
        vec![]
    }
}

/// Fold a burst in order. The bridge allows one slider write per request.
/// Never move a turn to the wrong slider when buttons and turns interleave.
#[derive(Debug, PartialEq)]
pub struct Plan {
    pub focus: usize,
    pub coarse: bool,
    pub adjustment: Option<(usize, [i32; 2])>,
}
impl Plan {
    pub fn build(actions: &[Move], count: usize, focus: usize, coarse: bool) -> Option<Self> {
        if focus >= count || actions.len() > 32 {
            return None;
        }
        let mut p = Self {
            focus,
            coarse,
            adjustment: None,
        };
        for action in actions {
            match *action {
                Move::Previous => p.focus = (p.focus + count - 1) % count,
                Move::Next => p.focus = (p.focus + 1) % count,
                Move::Step => p.coarse = !p.coarse,
                Move::Turn(n) => {
                    if !(-8..=8).contains(&n) {
                        return None;
                    }
                    let (i, ticks) = p.adjustment.get_or_insert((p.focus, [0; 2]));
                    if *i != p.focus {
                        return None;
                    }
                    ticks[usize::from(p.coarse)] += n;
                    if ticks[0].abs() + ticks[1].abs() > 10 {
                        return None;
                    }
                }
            }
        }
        Some(p)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn session(hardware: bool) -> Session {
        let mut map = Mapping::from_profile(&Profile::default());
        map.set(
            Role::Next,
            Some(Control {
                channel: 1,
                number: 36,
                note: true,
            }),
        )
        .unwrap();
        map.set(Role::Previous, Some(Control::cc(1, 37))).unwrap();
        map.set(
            Role::Step,
            Some(Control {
                channel: 1,
                number: 38,
                note: true,
            }),
        )
        .unwrap();
        Session::new(map, hardware)
    }
    const TICKS: [[u8; 3]; 2] = [[176, 16, 1], [176, 16, 127]];
    #[test]
    fn relative_formats_and_malformed_messages() {
        for (i, down, up) in [(0, 127, 1), (1, 63, 65), (2, 65, 1)] {
            assert_eq!(ticks(i, down), Some(-1));
            assert_eq!(ticks(i, up), Some(1));
        }
        for msg in [
            &[0x90, 36][..],
            &[0xb0, 129, 4],
            &[0x90, 1, 128],
            &[0, 1, 2],
            &[0xe0, 0, 127],
        ] {
            assert_eq!(Control::parse(msg), None)
        }
        assert_eq!(
            Control::parse(&[0x8f, 36, 100]),
            Some((
                Control {
                    channel: 16,
                    number: 36,
                    note: true
                },
                0
            ))
        );
    }
    #[test]
    fn practice_and_demo_never_edit() {
        for real in [false, true] {
            let mut s = session(real);
            assert!(!s.enable());
            assert!(s.receive(&TICKS, true).is_empty());
            assert_eq!(s.sample.values, [0; 3]);
            assert_eq!(s.enable(), real);
            assert!(s.receive(&TICKS, false).is_empty());
            assert_eq!(
                s.receive(&TICKS, true),
                if real {
                    vec![Move::Turn(1), Move::Turn(-1)]
                } else {
                    vec![]
                }
            );
        }
    }
    #[test]
    fn buttons_are_edge_triggered_and_channel_specific() {
        let mut s = session(true);
        s.receive(&TICKS, false);
        assert!(s.enable());
        let input = [
            [144, 36, 1],
            [144, 36, 1],
            [145, 36, 1],
            [144, 36, 0],
            [144, 36, 1],
            [128, 36, 127],
            [144, 36, 1],
            [176, 37, 127],
            [176, 37, 127],
            [176, 37, 0],
            [176, 37, 1],
            [144, 38, 127],
            [176, 16, 1],
        ];
        assert_eq!(
            s.receive(&input, true),
            [
                Move::Next,
                Move::Next,
                Move::Next,
                Move::Previous,
                Move::Previous,
                Move::Step,
                Move::Turn(1)
            ]
        );
    }
    #[test]
    fn learning_cancels_live_and_rejects_duplicates() {
        let mut s = session(true);
        s.receive(&TICKS, false);
        assert!(s.enable());
        s.learn(Role::Step);
        assert!(!s.live());
        assert!(!s.can_enable());
        let before = s.map.clone();
        assert!(s.receive(&[[176, 16, 1]], true).is_empty());
        assert_eq!(s.map, before);
        assert_eq!(s.learning, Some(Role::Step));
        assert!(s.receive(&[[144, 44, 1], [176, 16, 1]], true).is_empty());
        assert_eq!(s.learning, None);
        assert_eq!(s.map.get(Role::Step).unwrap().number, 44);
        assert_eq!(s.directions(), [false, false]);
        s.receive(&[[144, 44, 127]], true);
        assert!(!s.sample.coarse);
        s.receive(&[[128, 44, 0], [144, 44, 127]], true);
        assert!(s.sample.coarse);
        s.learn(Role::Dial);
        s.receive(&[[144, 64, 127]], false);
        assert!(s.learning.is_some());
        s.receive(&[[179, 9, 127]], false);
        assert_eq!(s.map.get(Role::Dial), Some(Control::cc(4, 9)));
    }
    #[test]
    fn invalid_value_or_burst_stops_live_before_dispatch() {
        for input in [vec![[176, 16, 1], [176, 16, 9]], vec![[176, 16, 1]; 33]] {
            let mut s = session(true);
            s.receive(&TICKS, false);
            assert!(s.enable());
            assert!(s.receive(&input, true).is_empty());
            assert!(!s.live());
            assert!(!s.can_enable());
        }
    }
    #[test]
    fn ordered_plan_preserves_step_and_target() {
        use Move::*;
        assert_eq!(
            Plan::build(&[Next, Turn(1), Step, Turn(-1), Next], 3, 0, false),
            Some(Plan {
                focus: 2,
                coarse: true,
                adjustment: Some((1, [1, -1]))
            })
        );
        assert!(Plan::build(&[Turn(1), Next, Turn(-1)], 3, 0, false).is_none());
        assert!(Plan::build(&[Turn(8), Turn(3)], 3, 1, false).is_none());
        assert!(Plan::build(&[Previous], 0, 0, false).is_none());
    }
    #[test]
    fn mapping_roundtrip_and_validation() {
        let mut m = session(true).map;
        assert_eq!(
            serde_json::from_slice::<Mapping>(&serde_json::to_vec(&m).unwrap()).unwrap(),
            m
        );
        assert!(m.set(Role::Next, Some(Control::cc(0, 17))).is_err());
        assert!(m.set(Role::Dial, m.get(Role::Next)).is_err());
        m.controls[1] = m.controls[2];
        assert!(!m.valid());
    }
}
