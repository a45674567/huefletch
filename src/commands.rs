//! Portable keyboard assignments. Imported text never becomes a wire request
//! without matching the same command and argument rules as a manual assignment.
use crate::{
    controls::{Binding, CATALOG, Profile, param, valid_key},
    gestures::{Action, Bindings, Slot},
    studio::{COMMANDS, DATA},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub argument: Option<String>,
    #[serde(default)]
    pub delay: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub scope: String,
    pub chord: String,
    pub title: String,
    pub steps: Vec<Step>,
}
const SIMPLE: &[&str] = &[
    "autoTone",
    "autoWhiteBalance",
    "resetAll",
    "undo",
    "redo",
    "nextPhoto",
    "previousPhoto",
    "flagPick",
    "flagReject",
    "flagRemove",
    "zoomToggle",
    "showClipping",
    "invertMask",
    "toggleMaskOverlay",
    "copySettings",
    "pasteSettings",
];
const OPTIONS: &[(&str, &[&str])] = &[
    ("rating", &["0", "1", "2", "3", "4", "5"]),
    (
        "colorLabel",
        &["red", "yellow", "green", "blue", "purple", "none"],
    ),
    (
        "selectTool",
        &["loupe", "crop", "dust", "redeye", "masking", "upright"],
    ),
    (
        "switchModule",
        &[
            "library",
            "develop",
            "map",
            "book",
            "slideshow",
            "print",
            "web",
        ],
    ),
];
pub fn choices() -> Vec<Step> {
    let mut v = vec![];
    for name in SIMPLE.iter().chain(COMMANDS.iter()) {
        v.push(Step::new(name, None))
    }
    for (name, args) in OPTIONS {
        v.extend(args.iter().map(|arg| Step::new(name, Some(arg))));
    }
    for name in [
        "createMask",
        "addToMask",
        "subtractFromMask",
        "intersectWithMask",
    ] {
        v.extend(DATA.tools.iter().map(|arg| Step::new(name, Some(arg))))
    }
    v
}
impl Step {
    pub fn new(name: &str, arg: Option<&str>) -> Self {
        Self {
            name: name.into(),
            argument: arg.map(String::from),
            delay: 0.,
        }
    }
    pub fn valid(&self) -> bool {
        let name = self.name.as_str();
        (0.0..=10.).contains(&self.delay)
            && match self.argument.as_deref() {
                None => SIMPLE.contains(&name) || COMMANDS.contains(&name),
                Some(arg) => match name {
                    "applyPreset" => {
                        (1..=64).contains(&arg.len())
                            && arg.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
                    }
                    "revealPanel" => param(arg).is_some(),
                    "createMask" | "addToMask" | "subtractFromMask" | "intersectWithMask" => {
                        DATA.tools.iter().any(|x| x == arg)
                    }
                    _ => OPTIONS
                        .iter()
                        .any(|(n, options)| *n == name && options.contains(&arg)),
                },
            }
    }
    pub fn label(&self) -> String {
        let mut s = self.name.clone();
        if let Some(a) = &self.argument {
            s.push(' ');
            s.push_str(a)
        }
        if self.delay > 0. {
            s += &format!("  (+{} s)", self.delay)
        }
        s
    }
    fn request(&self) -> Option<Value> {
        if !self.valid() {
            return None;
        }
        let mut m = json!({"kind":"command","name":self.name});
        if let Some(a) = &self.argument {
            m["argument"] = json!(a)
        }
        Some(m)
    }
}
impl Command {
    pub fn includes(&self, scope: &str) -> bool {
        self.scope == "any" || self.scope == scope
    }
    pub fn valid(&self) -> bool {
        matches!(self.scope.as_str(), "any" | "develop" | "library")
            && valid_key(&self.chord)
            && !self.title.trim().is_empty()
            && self.title.chars().count() <= 80
            && !self.title.chars().any(char::is_control)
            && (1..=50).contains(&self.steps.len())
            && self.steps.iter().all(Step::valid)
    }
    pub fn description(&self) -> String {
        self.steps
            .iter()
            .map(Step::label)
            .collect::<Vec<_>>()
            .join("  →  ")
    }
}
pub fn defaults() -> Vec<Command> {
    [
        ("Combo+A", "Auto tone", "autoTone"),
        ("Combo+W", "Auto white balance", "autoWhiteBalance"),
        ("Combo+R", "Reset all", "resetAll"),
    ]
    .into_iter()
    .map(|(chord, title, name)| Command {
        scope: "develop".into(),
        title: title.into(),
        chord: chord.into(),
        steps: vec![Step::new(name, None)],
    })
    .collect()
}
pub fn scope_of(id: &str) -> &'static str {
    if id.starts_with("library/") {
        "library"
    } else {
        "develop"
    }
}
pub fn parameter(id: &str) -> Option<&'static crate::controls::Param> {
    let scope = scope_of(id);
    let key = id.strip_prefix("library/").unwrap_or(id);
    CATALOG.iter().find(|p| p.scope == scope && p.id == key)
}
pub fn parameter_key(p: &crate::controls::Param) -> String {
    if p.scope == "library" {
        format!("library/{}", p.id)
    } else {
        p.id.clone()
    }
}
impl Profile {
    pub fn commands_valid(&self) -> bool {
        let mut occupied = BTreeSet::new();
        for (id, key) in self.decrease.iter().chain(&self.increase) {
            occupied.insert((scope_of(id), key));
        }
        self.commands.iter().map(|c| c.steps.len()).sum::<usize>() <= 200
            && self.commands.iter().all(|c| {
                c.valid()
                    && ["develop", "library"]
                        .into_iter()
                        .filter(|s| c.includes(s))
                        .all(|s| occupied.insert((s, &c.chord)))
            })
    }
    pub fn performance(&self, scope: &str) -> Bindings {
        let mut b = Bindings::editor(self, &[]);
        let s = &self.shortcuts;
        b.combo = crate::shortcuts::optional(&s.combo);
        b.pin = s.pin;
        b.navigate = s.navigate;
        b.reveal = s.reveal;
        b.import = s.import.clone().map(|v| crate::shortcuts::optional(&v));
        b.advance = s.advance;
        // Pre-existing profiles may already have a command on a new default key.
        // Preserve their command rather than shadow it with a new overlay.
        let free = |key: &str| {
            !self
                .commands
                .iter()
                .any(|c| c.includes(scope) && c.chord == key)
                && !self
                    .keys
                    .iter()
                    .chain(&self.increase)
                    .chain(&self.decrease)
                    .any(|(id, v)| scope_of(id) == scope && v == key)
        };
        b.reference = crate::shortcuts::optional(&s.reference).filter(|v| free(v));
        b.palette = crate::shortcuts::optional(&s.palette).filter(|v| free(v));
        b.pause = crate::shortcuts::optional(&s.pause).filter(|v| free(v));
        b.follow_mask = false;
        for id in self
            .keys
            .keys()
            .chain(self.decrease.keys())
            .chain(self.increase.keys())
        {
            if scope_of(id) != scope {
                continue;
            }
            let target = if scope == "library" {
                id.clone()
            } else {
                format!("develop/{id}")
            };
            b.slots.insert(
                target,
                Slot {
                    dial: self.keys.get(id).cloned(),
                    down: self.decrease.get(id).cloned(),
                    up: self.increase.get(id).cloned(),
                    normal: self.steps.get(id).map(|v| v[0]),
                    coarse: self.steps.get(id).map(|v| v[1]),
                },
            );
        }
        for c in self.commands.iter().filter(|c| c.includes(scope)) {
            b.actions.insert(
                (scope.into(), c.chord.clone()),
                Action::Command(c.chord.clone()),
            );
        }
        b
    }
    pub fn conflict(&self, kind: Binding, id: &str, key: &str) -> bool {
        kind != Binding::Dial
            && self
                .commands
                .iter()
                .any(|c| c.chord == key && c.includes(scope_of(id)))
    }
}
#[derive(Debug, Clone, PartialEq)]
pub enum Operation {
    Action(Step),
    Adjust(String, f64),
    Reset(String),
}
impl Operation {
    pub fn label(&self) -> String {
        match self {
            Self::Action(step) => step.label(),
            Self::Adjust(k, d) => format!("{k}   {d:+.4}"),
            Self::Reset(k) => format!("Reset {k}"),
        }
    }
    pub(crate) fn request(&self, scope: &str) -> Option<Value> {
        let key = match self {
            Self::Action(step) => return step.request(),
            Self::Adjust(k, _) | Self::Reset(k) => k,
        };
        let (s, id) = key.split_once('/')?;
        let p = CATALOG
            .iter()
            .find(|p| p.scope == s && p.id == id && s == scope)?;
        match self {
            Self::Adjust(_, d) if d.is_finite() && d.abs() <= p.max_delta && *d != 0. => {
                Some(json!({"kind":"adjust","parameter":id,"scope":s,"delta":d}))
            }
            Self::Reset(_) if s == "develop" => {
                Some(json!({"kind":"reset","parameter":id,"scope":s}))
            }
            _ => None,
        }
    }
}
