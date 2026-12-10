// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::FormatError;
use crate::game::{ActionDef, GameDef, InputKind};
use crate::keys::KeyId;
use crate::model::{BindKey, BindingSet};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

const SECTION: &str = "[/Script/Engine.InputSettings]";

#[derive(Debug, Clone, Copy, PartialEq)]
enum List {
    Action,
    Axis,
}

impl List {
    fn prefix(self) -> &'static str {
        match self {
            List::Action => "ActionMappings",
            List::Axis => "AxisMappings",
        }
    }
}

/// One `ActionMappings=` or `AxisMappings=` line of the input section.
struct Mapping {
    list: List,
    /// The line without its line ending, and with it.
    line: Range<usize>,
    full: Range<usize>,
    name: String,
    key: String,
    key_span: Range<usize>,
    /// Action: no modifier set. Axis: a scale of exactly ±1.
    plain: bool,
    /// Axis: `+` for a scale of 1, `-` for -1.
    sign: Option<char>,
}

/// Lossless UE4 `Input.ini`: the original text is kept and edits splice byte ranges.
#[derive(Debug, Clone)]
pub struct UeIni {
    text: String,
}

fn parse_mapping(content: &str, at: usize, full: Range<usize>) -> Option<Mapping> {
    // `+ActionMappings=`/`-ActionMappings=` (array add/remove) aren't recognised: HLL doesn't write them.
    let (list, rest) = [List::Action, List::Axis].into_iter().find_map(|l| {
        content
            .strip_prefix(l.prefix())
            .and_then(|r| r.strip_prefix("=("))
            .map(|r| (l, r))
    })?;
    let inner = rest.strip_suffix(')')?;
    let mut off = at + content.len() - rest.len();
    let (mut name, mut key, mut key_span, mut mods, mut scale) =
        (None, None, None, Vec::new(), None);
    for field in inner.split(',') {
        let (k, v) = field.split_once('=')?;
        match k {
            "ActionName" | "AxisName" => name = Some(v.trim_matches('"').to_string()),
            "Key" => {
                key = Some(v.to_string());
                let s = off + k.len() + 1;
                key_span = Some(s..s + v.len());
            }
            "Scale" => scale = v.parse::<f64>().ok(),
            _ => mods.push(v == "False"),
        }
        off += field.len() + 1;
    }
    let sign = match scale {
        Some(1.0) => Some('+'),
        Some(-1.0) => Some('-'),
        _ => None,
    };
    Some(Mapping {
        list,
        line: at..at + content.len(),
        full,
        name: name?,
        key: key?,
        key_span: key_span?,
        plain: match list {
            List::Action => mods.len() == 4 && mods.iter().all(|&f| f),
            List::Axis => sign.is_some(),
        },
        sign,
    })
}

fn list_of(a: &ActionDef) -> List {
    if a.input_kind == InputKind::AxisHalf {
        List::Axis
    } else {
        List::Action
    }
}

/// The game's own shape for a new line.
fn new_line(a: &ActionDef, key: &str) -> String {
    match list_of(a) {
        List::Action => format!(
            "ActionMappings=(ActionName=\"{}\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key={key})",
            a.internal
        ),
        List::Axis => {
            let name = &a.internal[..a.internal.len() - 1];
            let scale = if a.internal.ends_with('-') { "-1" } else { "1" };
            format!("AxisMappings=(AxisName=\"{name}\",Scale={scale}.000000,Key={key})")
        }
    }
}

impl UeIni {
    pub fn parse(text: String) -> Result<UeIni, FormatError> {
        // An empty file, or one without the input section, is fine: both lists are missing.
        Ok(UeIni { text })
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    fn nl(&self) -> &'static str {
        // A file without line breaks yet (empty) gets the Windows ending the game writes.
        if self.text.contains("\r\n") || !self.text.contains('\n') {
            "\r\n"
        } else {
            "\n"
        }
    }

    /// The input section's header line (without its ending) and its mapping lines, in file order.
    fn scan(&self) -> (Option<Range<usize>>, Vec<Mapping>) {
        let (mut header, mut maps, mut inside, mut at) = (None, vec![], false, 0);
        for raw in self.text.split_inclusive('\n') {
            let content = raw.trim_end_matches('\n').trim_end_matches('\r');
            let trimmed = content.trim();
            if trimmed.starts_with('[') {
                inside = trimmed == SECTION && header.is_none();
                if inside {
                    header = Some(at..at + content.len());
                }
            } else if inside {
                maps.extend(parse_mapping(content, at, at..at + raw.len()));
            }
            at += raw.len();
        }
        (header, maps)
    }

    /// The defined action a line belongs to and its key (`None` for `Key=None`), if the line
    /// is ours: a plain line of a defined action on a key the definition knows.
    fn slot<'g>(g: &'g GameDef, m: &Mapping) -> Option<(usize, &'g ActionDef, Option<KeyId>)> {
        if !m.plain {
            return None;
        }
        let cmd = match m.sign {
            Some(s) if m.list == List::Axis => format!("{}{s}", m.name),
            _ => m.name.clone(),
        };
        let (i, a) = g
            .actions
            .iter()
            .enumerate()
            .find(|(_, a)| a.internal == cmd && list_of(a) == m.list)?;
        if m.key == "None" {
            return Some((i, a, None));
        }
        match g.key_from_engine(&m.key) {
            BindKey::Known(k) => Some((i, a, Some(k))),
            BindKey::Raw(_) => None,
        }
    }

    pub fn read(&self, g: &GameDef) -> BindingSet {
        let mut b = BindingSet::default();
        for m in self.scan().1 {
            if let Some((_, a, Some(k))) = Self::slot(g, &m) {
                b.insert(&a.context, BindKey::Known(k), a.internal.clone());
            }
        }
        b
    }

    /// The first key holding two defined actions in one context, as a message for the player:
    /// `read` keeps only one of them, so a write would unbind the other.
    pub fn clash(&self, g: &GameDef) -> Option<String> {
        let mut seen: BTreeMap<(&str, KeyId), &ActionDef> = BTreeMap::new();
        for m in self.scan().1 {
            let Some((_, a, Some(k))) = Self::slot(g, &m) else {
                continue;
            };
            match seen.insert((&a.context, k), a) {
                Some(prev) if prev.internal != a.internal => {
                    let ctx = g
                        .context_info
                        .iter()
                        .find(|c| c.id == a.context)
                        .map_or(a.context.as_str(), |c| c.label.as_str());
                    return Some(format!(
                        "{} has {} and {} both on {} ({}), and the app can't keep both. Move one of them in the game's key menu, then try again.",
                        g.name, prev.label, a.label, m.key, ctx
                    ));
                }
                _ => {}
            }
        }
        None
    }

    /// Every owned line with a key, as (context, key, command), in file order. Unlike `read`,
    /// two lines on one slot both show.
    #[cfg(test)]
    pub(crate) fn owned_lines(&self, g: &GameDef) -> Vec<(String, KeyId, String)> {
        self.scan()
            .1
            .iter()
            .filter_map(|m| match Self::slot(g, m)? {
                (_, a, Some(k)) => Some((a.context.clone(), k, a.internal.clone())),
                _ => None,
            })
            .collect()
    }

    /// Where new lines of `list` go: after its last line, else after the other list's last
    /// line, else after the section header.
    fn insert_at(header: &Range<usize>, maps: &[Mapping], list: List) -> usize {
        let last = |l: List| maps.iter().rev().find(|m| m.list == l).map(|m| m.line.end);
        last(list)
            .or_else(|| maps.last().map(|m| m.line.end))
            .unwrap_or(header.end)
    }

    /// Applies (start → (end, replacement)) edits; edits at one position never overlap.
    fn splice(&mut self, edits: BTreeMap<usize, (usize, String)>) {
        for (start, (end, s)) in edits.into_iter().rev() {
            self.text.replace_range(start..end, &s);
        }
    }

    pub fn write(&mut self, g: &GameDef, desired: &BindingSet) -> Result<(), FormatError> {
        let mut want: BTreeMap<usize, BTreeSet<KeyId>> = BTreeMap::new();
        for ((_, key), cmd) in desired.iter() {
            let i = g
                .actions
                .iter()
                .position(|a| a.internal == *cmd)
                .ok_or_else(|| FormatError::InvalidValue(format!("unknown action {cmd}")))?;
            match key {
                BindKey::Known(k) if g.engine_name(key).is_some() => {
                    want.entry(i).or_default().insert(k.clone());
                }
                _ => {
                    return Err(FormatError::InvalidValue(format!(
                        "{cmd}: the file can't name key {key:?}"
                    )))
                }
            }
        }
        let (header, maps) = self.scan();
        let mut slots: BTreeMap<usize, Vec<(&Mapping, Option<KeyId>)>> = BTreeMap::new();
        for m in &maps {
            if let Some((i, _, k)) = Self::slot(g, m) {
                slots.entry(i).or_default().push((m, k));
            }
        }
        let (mut edits, mut appends) = (BTreeMap::new(), [String::new(), String::new()]);
        let none = BTreeSet::new();
        for (i, a) in g.actions.iter().enumerate() {
            let lines = slots.get(&i).map(Vec::as_slice).unwrap_or_default();
            let want_i = want.get(&i).unwrap_or(&none);
            let have: BTreeSet<KeyId> = lines.iter().filter_map(|(_, k)| k.clone()).collect();
            if have == *want_i {
                continue;
            }
            // Lines whose key stays keep it; the others take the new keys, then `None`.
            let (mut placed, mut free) = (BTreeSet::new(), vec![]);
            for (m, k) in lines {
                match k {
                    Some(k) if want_i.contains(k) && placed.insert(k.clone()) => {}
                    _ => free.push(*m),
                }
            }
            let mut new = want_i.difference(&placed).map(|k| {
                g.engine_name(&BindKey::Known(k.clone()))
                    .unwrap_or_default()
            });
            for m in free {
                let name = new.next().unwrap_or_else(|| "None".into());
                if m.key != name {
                    edits.insert(m.key_span.start, (m.key_span.end, name));
                }
            }
            for name in new {
                appends[list_of(a) as usize] += &format!("{}{}", self.nl(), new_line(a, &name));
            }
        }
        for list in [List::Action, List::Axis] {
            let s = std::mem::take(&mut appends[list as usize]);
            if !s.is_empty() {
                let header = header.as_ref().ok_or(FormatError::NoBindingsBlock)?;
                let at = Self::insert_at(header, &maps, list);
                edits.entry(at).or_insert((at, String::new())).1 += &s;
            }
        }
        self.splice(edits);
        Ok(())
    }

    /// The text without the lines this app owns (bindings and the empty slots of defined
    /// actions), for checking that a write left everything else alone.
    pub fn outside_bindings(&self, g: &GameDef) -> String {
        let mut out = String::new();
        let mut at = 0;
        for m in self.scan().1 {
            if Self::slot(g, &m).is_some() {
                out += &self.text[at..m.full.start];
                if m.full == m.line {
                    // The file's last line, without an ending: an append would give it one, so
                    // the ending before it counts as part of it.
                    out.truncate(out.trim_end_matches('\n').trim_end_matches('\r').len());
                }
                at = m.full.end;
            }
        }
        out + &self.text[at..]
    }

    /// The lists with no line in the file (the game then uses its own copy of them).
    pub fn missing(&self) -> Vec<String> {
        let maps = self.scan().1;
        [List::Action, List::Axis]
            .into_iter()
            .filter(|l| !maps.iter().any(|m| m.list == *l))
            .map(|l| l.prefix().to_string())
            .collect()
    }

    /// Copies every line of each missing list from `defaults`, in its file order, adding the
    /// input section at the end of the file when it has none.
    pub fn fill_missing(&mut self, defaults: &UeIni) {
        if self.scan().0.is_none() {
            let nl = self.nl();
            if !self.text.is_empty() && !self.text.ends_with('\n') {
                self.text += nl;
            }
            self.text += SECTION;
            self.text += nl;
        }
        let (header, maps) = self.scan();
        let Some(header) = header else { return };
        let mut edits = BTreeMap::new();
        let from = defaults.scan().1;
        for list in [List::Action, List::Axis] {
            if maps.iter().any(|m| m.list == list) {
                continue;
            }
            let at = Self::insert_at(&header, &maps, list);
            let s = edits.entry(at).or_insert((at, String::new()));
            for m in from.iter().filter(|m| m.list == list) {
                s.1 += self.nl();
                s.1 += &defaults.text[m.line.clone()];
            }
        }
        self.splice(edits);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::formats::fx;

    const DEF: &str = r#"
id = "test"
name = "Test"
engine = "ue4"
accounts = "none"
installed = ""
files = []
defaults = []
format = "ue4_ini"
key_semantics = "positional"
supports_chords = false
modifier_sided = true
contexts = ["infantry", "vehicle"]
context_info = [{ id = "infantry", label = "On foot" }, { id = "vehicle", label = "Driving" }]
actions = [
  { id = "jump", internal = "Jump", label = "Jump", short = "Jump", category = "movement", context = "infantry", input_kind = "button" },
  { id = "reload", internal = "Reload", label = "Reload", short = "Reload", category = "combat", context = "infantry", input_kind = "button" },
  { id = "lean_left", internal = "LeanLeft", label = "Lean left", short = "LeanL", category = "movement", context = "infantry", input_kind = "button" },
  { id = "fwd", internal = "MoveForward+", label = "Forward", short = "Fwd", category = "movement", context = "infantry", input_kind = "axis_half" },
  { id = "back", internal = "MoveForward-", label = "Back", short = "Back", category = "movement", context = "infantry", input_kind = "axis_half" },
  { id = "accel", internal = "Accelerate+", label = "Accelerate", short = "Accel", category = "movement", context = "vehicle", input_kind = "axis_half" },
]
[aliases]
SpaceBar = "Space"
R = "KeyR"
U = "KeyU"
Q = "KeyQ"
I = "KeyI"
W = "KeyW"
S = "KeyS"
O = "KeyO"
P = "KeyP"
K = "KeyK"
"#;

    pub(crate) fn g() -> GameDef {
        GameDef::from_toml(DEF).unwrap()
    }
    fn k(s: &str) -> BindKey {
        BindKey::Known(KeyId::parse(s).unwrap())
    }
    fn ini(name: &str) -> UeIni {
        UeIni::parse(fx(name)).unwrap()
    }
    /// Keys of a command, sorted.
    fn keys_of(b: &BindingSet, cmd: &str) -> Vec<BindKey> {
        b.iter()
            .filter(|(_, c)| *c == cmd)
            .map(|((_, k), _)| k.clone())
            .collect()
    }
    /// `desired` with `cmd`'s keys replaced by `keys`.
    fn rebind(b: &BindingSet, ctx: &str, cmd: &str, keys: &[&str]) -> BindingSet {
        let mut d = b.clone();
        d.0.retain(|_, c| c != cmd);
        for key in keys {
            d.insert(ctx, k(key), cmd.into());
        }
        d
    }
    fn differing_lines<'a>(a: &'a str, b: &'a str) -> Vec<(&'a str, &'a str)> {
        a.split_inclusive('\n')
            .zip(b.split_inclusive('\n'))
            .filter(|(x, y)| x != y)
            .collect()
    }

    #[test]
    fn clash_names_both_actions_the_key_and_the_context() {
        assert_eq!(ini("hll_defaults.ini").clash(&g()), None);
        let u = UeIni::parse(fx("hll_defaults.ini").replace(
            "ActionName=\"Jump\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=SpaceBar",
            "ActionName=\"Jump\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=R",
        ))
        .unwrap();
        assert_eq!(
            u.clash(&g()).as_deref(),
            Some("Test has Jump and Reload both on R (On foot), and the app can't keep both. Move one of them in the game's key menu, then try again.")
        );
    }

    #[test]
    fn roundtrip_is_byte_identical() {
        for f in ["hll_defaults.ini", "hll_right_hand.ini", "hll_no_axes.ini"] {
            assert_eq!(ini(f).text(), fx(f), "{f}");
        }
    }

    #[test]
    fn empty_file_is_filled_with_the_defaults() {
        let defaults = ini("hll_defaults.ini");
        let mut u = UeIni::parse(String::new()).unwrap();
        assert_eq!(u.missing(), vec!["ActionMappings", "AxisMappings"]);
        assert!(u.read(&g()).0.is_empty());
        u.fill_missing(&defaults);
        assert!(u.missing().is_empty());
        assert_eq!(u.read(&g()), defaults.read(&g()));
        assert!(u
            .text()
            .starts_with("[/Script/Engine.InputSettings]\r\nActionMappings="));
        let d = rebind(&u.read(&g()), "infantry", "Reload", &["KeyU"]);
        u.write(&g(), &d).unwrap();
        assert_eq!(u.read(&g()), d);
    }

    #[test]
    fn other_sections_kept_and_input_section_appended() {
        let other = "[Other]\r\nx=1\r\n";
        let mut u = UeIni::parse(other.into()).unwrap();
        assert_eq!(u.missing().len(), 2);
        u.fill_missing(&ini("hll_defaults.ini"));
        let rest = u.text().strip_prefix(other).unwrap();
        assert!(rest.starts_with("[/Script/Engine.InputSettings]\r\nActionMappings="));
        assert!(rest.ends_with(")\r\n") && !rest.contains("[Other]"));
        assert_eq!(u.read(&g()), ini("hll_defaults.ini").read(&g()));
        // No final line ending: one is added before the section.
        let mut u = UeIni::parse("[Other]\r\nx=1".into()).unwrap();
        u.fill_missing(&ini("hll_defaults.ini"));
        assert!(u
            .text()
            .starts_with("[Other]\r\nx=1\r\n[/Script/Engine.InputSettings]\r\n"));
    }

    #[test]
    fn append_after_unterminated_last_line_keeps_outside() {
        let s = "[/Script/Engine.InputSettings]\r\n";
        let jump = "ActionMappings=(ActionName=\"Jump\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=SpaceBar)";
        let pad = "ActionMappings=(ActionName=\"Jump\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=Gamepad_FaceButton_Bottom)";
        // The last line foreign, then owned, neither ending in a newline.
        for text in [format!("{s}{jump}\r\n{pad}"), format!("{s}{pad}\r\n{jump}")] {
            let mut u = UeIni::parse(text.clone()).unwrap();
            let outside = u.outside_bindings(&g());
            let d = rebind(&u.read(&g()), "infantry", "Jump", &["Space", "KeyK"]);
            u.write(&g(), &d).unwrap();
            assert_eq!(u.read(&g()), d);
            assert!(u.text().starts_with(&text), "{}", u.text());
            assert_eq!(u.outside_bindings(&g()), outside, "{text}");
        }
    }

    #[test]
    fn reads_actions_and_axis_halves() {
        let b = ini("hll_defaults.ini").read(&g());
        assert_eq!(b.get("infantry", &k("Space")).unwrap(), "Jump");
        assert_eq!(b.get("infantry", &k("KeyW")).unwrap(), "MoveForward+");
        assert_eq!(b.get("infantry", &k("KeyS")).unwrap(), "MoveForward-");
        assert_eq!(b.get("vehicle", &k("KeyW")).unwrap(), "Accelerate+");
        assert_eq!(keys_of(&b, "Reload"), vec![k("KeyR")]);
    }

    #[test]
    fn none_lines_are_slots() {
        let (d, r) = (ini("hll_defaults.ini"), ini("hll_right_hand.ini"));
        assert_eq!(keys_of(&d.read(&g()), "LeanLeft"), vec![k("KeyQ")]);
        assert_eq!(keys_of(&r.read(&g()), "LeanLeft"), vec![k("KeyI")]);
    }

    #[test]
    fn unchanged_write_is_identity() {
        for f in ["hll_defaults.ini", "hll_right_hand.ini"] {
            let mut u = ini(f);
            let b = u.read(&g());
            u.write(&g(), &b).unwrap();
            assert_eq!(u.text(), fx(f), "{f}");
        }
    }

    #[test]
    fn moved_key_changes_line_in_place() {
        let mut u = ini("hll_defaults.ini");
        let d = rebind(&u.read(&g()), "infantry", "Reload", &["KeyU"]);
        u.write(&g(), &d).unwrap();
        let orig = fx("hll_defaults.ini");
        let diff = differing_lines(&orig, u.text());
        assert_eq!(
            diff,
            vec![(
                "ActionMappings=(ActionName=\"Reload\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=R)\r\n",
                "ActionMappings=(ActionName=\"Reload\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=U)\r\n"
            )]
        );
        assert_eq!(u.text().len(), orig.len());
        assert_eq!(u.read(&g()), d);
    }

    #[test]
    fn cleared_key_becomes_none() {
        let mut u = ini("hll_defaults.ini");
        let d = rebind(&u.read(&g()), "infantry", "LeanLeft", &[]);
        u.write(&g(), &d).unwrap();
        let orig = fx("hll_defaults.ini");
        assert_eq!(u.text().lines().count(), orig.lines().count());
        let diff = differing_lines(&orig, u.text());
        assert_eq!(diff.len(), 1);
        assert!(diff[0].0.contains("\"LeanLeft\"") && diff[0].0.ends_with("Key=Q)\r\n"));
        assert!(diff[0].1.contains("\"LeanLeft\"") && diff[0].1.ends_with("Key=None)\r\n"));
        assert!(keys_of(&u.read(&g()), "LeanLeft").is_empty());
    }

    #[test]
    fn added_key_reuses_none_then_appends() {
        let mut u = ini("hll_defaults.ini");
        let b = u.read(&g());
        let d = rebind(&b, "infantry", "LeanLeft", &["KeyK", "KeyP", "KeyQ"]);
        u.write(&g(), &d).unwrap();
        let orig = fx("hll_defaults.ini");
        // Q stays, K fills the None slot, P gets a new line after the last ActionMappings line.
        assert_eq!(u.text().lines().count(), orig.lines().count() + 1);
        assert!(u.text().contains(
            "ActionMappings=(ActionName=\"LeanLeft\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=K)\r\n\
             ActionMappings=(ActionName=\"LeanLeft\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=Q)\r\n"
        ));
        let p = "ActionMappings=(ActionName=\"LeanLeft\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=P)\r\nAxisMappings=";
        assert!(u.text().contains(p));
        assert_eq!(u.read(&g()), d);
        // An axis half with no key gets a line at the end of AxisMappings.
        let mut u = ini("hll_defaults.ini");
        let d = rebind(&b, "infantry", "MoveForward-", &["KeyS", "KeyK"]);
        u.write(&g(), &d).unwrap();
        assert!(u
            .text()
            .contains("AxisMappings=(AxisName=\"MoveForward\",Scale=-1.000000,Key=K)\r\n\r\n"));
        assert_eq!(u.read(&g()), d);
    }

    #[test]
    fn foreign_lines_survive() {
        let mut u = ini("hll_defaults.ini");
        let outside = u.outside_bindings(&g());
        let b = u.read(&g());
        let mut d = rebind(&b, "infantry", "Reload", &["KeyU"]);
        d = rebind(&d, "infantry", "Jump", &["KeyO"]);
        d = rebind(&d, "infantry", "MoveForward+", &["KeyI"]);
        d = rebind(&d, "vehicle", "Accelerate+", &["KeyP", "KeyK"]);
        d = rebind(&d, "infantry", "LeanLeft", &[]);
        u.write(&g(), &d).unwrap();
        assert_eq!(u.read(&g()), d);
        let orig = fx("hll_defaults.ini");
        let foreign: Vec<&str> = orig
            .split_inclusive('\n')
            .filter(|l| {
                [
                    "Gamepad_",
                    "MouseX",
                    "MouseY",
                    "Admin_",
                    "MoveUp",
                    "bShift=True",
                ]
                .iter()
                .any(|s| l.contains(s))
            })
            .collect();
        assert!(foreign.len() > 50, "{}", foreign.len());
        let now: Vec<&str> = u.text().split_inclusive('\n').collect();
        for l in foreign {
            assert!(now.contains(&l), "lost {l}");
        }
        assert_eq!(u.outside_bindings(&g()), outside);
    }

    #[test]
    fn missing_axes_reported_and_filled() {
        let defaults = ini("hll_defaults.ini");
        assert!(defaults.missing().is_empty());
        let mut u = ini("hll_no_axes.ini");
        assert_eq!(u.missing(), vec!["AxisMappings".to_string()]);
        u.fill_missing(&defaults);
        assert!(u.missing().is_empty());
        let full = fx("hll_defaults.ini");
        let axes: Vec<&str> = full
            .split_inclusive('\n')
            .filter(|l| l.starts_with("AxisMappings="))
            .collect();
        assert_eq!(axes.len(), 77);
        assert!(u.text().contains(&axes.concat()));
        assert_eq!(u.text(), full);

        let filled = u.text().to_string();
        let d = rebind(&u.read(&g()), "infantry", "MoveForward+", &["KeyO"]);
        u.write(&g(), &d).unwrap();
        assert_eq!(
            differing_lines(&filled, u.text()),
            vec![(
                "AxisMappings=(AxisName=\"MoveForward\",Scale=1.000000,Key=W)\r\n",
                "AxisMappings=(AxisName=\"MoveForward\",Scale=1.000000,Key=O)\r\n"
            )]
        );
    }

    #[test]
    fn crlf_and_lf_both_work() {
        let lf = fx("hll_defaults.ini").replace("\r\n", "\n");
        let mut u = UeIni::parse(lf.clone()).unwrap();
        assert_eq!(u.text(), lf);
        let d = rebind(
            &u.read(&g()),
            "infantry",
            "LeanLeft",
            &["KeyK", "KeyP", "KeyQ"],
        );
        u.write(&g(), &d).unwrap();
        assert!(!u.text().contains('\r'));
        assert_eq!(u.read(&g()), d);
    }
}
