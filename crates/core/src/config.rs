//! The config file. A small TOML subset is parsed here; there is no TOML dependency.
use crate::{
    contract::Level,
    film::tidy,
    model::{Header, Intent, Rect},
    registry::{did_you_mean, Registry},
};
use serde::de::DeserializeOwned;
use serde_json::{Map, Number, Value};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub struct Config {
    /// a profile the user named; never guessed
    pub profile: Option<Profile>,
    /// how loud the film should be, by the name of a published recommendation; never guessed
    pub loudness: Option<Loudness>,
    /// name to x, y, w, h as shares of the frame; wins over the profile and the header
    pub safe: BTreeMap<String, Rect>,
    /// name to x, y, w, h as shares of the frame: parts of the picture that the checks on tiles leave out
    pub ignore: BTreeMap<String, Rect>,
    /// name to a part of the frame that is shown somewhere else on its own
    pub crop: BTreeMap<String, Crop>,
    /// name to x, y, w, h as shares of the frame: what a player draws over, such as its buttons
    pub player: BTreeMap<String, Rect>,
    pub checks: BTreeMap<String, CheckConfig>,
    pub waive: Vec<Waive>,
    pub intent: Intent,
}
/// A second crop: a rectangle in shares of the frame, or the largest one of a ratio in the middle of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Crop {
    Box(Rect),
    /// width over height
    Ratio(f64),
}
impl Crop {
    /// "4:5": width to height.
    fn ratio(s: &str) -> Option<Crop> {
        let (w, h) = s.split_once(':')?;
        let n = |v: &str| v.trim().parse::<f64>().ok().filter(|v| *v > 0.0 && *v < 1e6);
        Some(Crop::Ratio(n(w)? / n(h)?))
    }
    /// The rectangle in pixels of a frame of this size.
    pub fn rect(self, [w, h]: [f64; 2]) -> Rect {
        match self {
            Crop::Box(r) => [r[0] * w, r[1] * h, r[2] * w, r[3] * h],
            Crop::Ratio(k) => {
                let (cw, ch) = (w.min(h * k), h.min(w / k));
                [(w - cw) / 2.0, (h - ch) / 2.0, cw, ch]
            }
        }
    }
}
#[derive(Debug, Clone, Default)]
pub struct CheckConfig {
    pub off: bool,
    /// can only lower the grade
    pub level: Option<Level>,
    pub params: BTreeMap<String, f64>,
    /// line of the table in the config file, and of each parameter; empty when made by code
    pub line: usize,
    pub param_lines: BTreeMap<String, usize>,
}
#[derive(Debug, Clone, Default)]
pub struct Waive {
    pub check: String,
    pub of: Option<String>,
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub reason: String,
    pub line: usize,
}
#[derive(Debug, Clone)]
pub struct Profile {
    pub name: &'static str,
    /// width over height
    pub ratio: f64,
    /// the text safe rectangle, x, y, w, h as shares
    pub safe: Rect,
    pub source: &'static str,
}

pub const PROFILES: [Profile; 3] = [
    Profile {
        name: "vertical",
        ratio: 9.0 / 16.0,
        safe: [0.06, 0.14, 0.88, 0.51],
        source:
            "our choice, to stay clear of the buttons of full-screen vertical feeds: top 14, bottom 35, sides 6 percent",
    },
    Profile {
        name: "square",
        ratio: 1.0,
        safe: [0.05, 0.05, 0.90, 0.90],
        source: "the 5 percent margin of the wide profile, applied to a square (choice)",
    },
    Profile {
        name: "wide",
        ratio: 16.0 / 9.0,
        safe: [0.05, 0.05, 0.90, 0.90],
        source: "our choice: 5 percent on each side",
    },
];

impl Profile {
    pub fn named(name: &str) -> Result<Profile, String> {
        PROFILES.iter().find(|p| p.name == name).cloned().ok_or_else(|| {
            let known = PROFILES.map(|p| p.name);
            format!("there is no profile \"{name}\"{}. Known: {}", did_you_mean(name, &known), known.join(", "))
        })
    }
}

/// What a published document says about the loudness of a finished film.
#[derive(Debug, Clone)]
pub struct Loudness {
    pub name: &'static str,
    /// LUFS
    pub target: f64,
    /// the limits in LUFS, where the document gives them
    pub low: Option<f64>,
    pub high: Option<f64>,
    /// dBTP
    pub peak: f64,
    pub source: &'static str,
}

/// Only what a document says that was read. A service that publishes no number for uploaded films has no entry here.
pub const LOUDNESS: [Loudness; 4] = [
    Loudness {
        name: "ebu-r128",
        target: -23.0,
        low: Some(-24.0),
        high: Some(-22.0),
        peak: -1.0,
        source: "EBU R 128-2023, items h and m: -23.0 LUFS, 1 LU either way where the target cannot be met in practice, and at most -1 dBTP",
    },
    Loudness {
        name: "aes-td1008",
        target: -18.0,
        low: None,
        high: Some(-16.0),
        peak: -1.0,
        source: "AES TD1008 (2021), table 1, assorted content: -18 LUFS and an upper tolerance of 2 LU, no lower one; at most -1 dBTP",
    },
    Loudness {
        name: "apple-podcasts",
        target: -16.0,
        low: Some(-17.0),
        high: Some(-15.0),
        peak: -1.0,
        source: "Apple Podcasts for Creators, audio requirements (read in December 2026): around -16 LKFS, 1 dB either way, and at most -1 dB true peak",
    },
    Loudness {
        name: "spotify",
        target: -14.0,
        low: None,
        high: None,
        peak: -1.0,
        source: "Spotify for Artists, loudness normalization (read in December 2026): target -14 LUFS, without a tolerance, and below -1 dBTP",
    },
];

impl Loudness {
    pub fn named(name: &str) -> Result<Loudness, String> {
        LOUDNESS.iter().find(|p| p.name == name).cloned().ok_or_else(|| {
            let known: Vec<&str> = LOUDNESS.iter().map(|p| p.name).collect();
            format!(
                "there is no loudness profile \"{name}\"{}. Known: {}. For another target write [check.\"sound.loud\"] target = ... in {}",
                did_you_mean(name, &known),
                known.join(", "),
                crate::CONFIG_FILE
            )
        })
    }
}

type Fault = (usize, String);

impl Config {
    /// The error holds the 1-based line and what to change.
    pub fn parse(toml: &str) -> Result<Config, Fault> {
        let mut c = Config::default();
        let mut seen = std::collections::BTreeSet::new();
        for t in tables(toml)? {
            let path: Vec<&str> = t.path.iter().map(|s| s.as_str()).collect();
            if !t.array && !t.path.is_empty() && !seen.insert(t.path.clone()) {
                return Err((t.line, format!("[{}] is written twice. Join the two", t.path.join("."))));
            }
            match (path.as_slice(), t.array) {
                ([], _) => {
                    for (k, (v, n)) in &t.keys {
                        match (k.as_str(), v) {
                            ("profile", Value::String(s)) => c.profile = Some(Profile::named(s).map_err(|m| (*n, m))?),
                            ("loudness", Value::String(s)) => {
                                c.loudness = Some(Loudness::named(s).map_err(|m| (*n, m))?)
                            }
                            ("profile" | "loudness", _) => return Err((*n, format!("{k} is a name in quotes"))),
                            _ => {
                                let hint = did_you_mean(k, &["profile", "loudness"]);
                                return Err((
                                    *n,
                                    format!("unknown key \"{k}\"{hint}. Before the first table only profile and loudness are known"),
                                ));
                            }
                        }
                    }
                }
                ([table @ ("safe" | "ignore" | "player" | "crop")], false) => {
                    for (k, (v, n)) in &t.keys {
                        if let ("crop", Value::String(s)) = (*table, v) {
                            let r = Crop::ratio(s).ok_or_else(|| {
                                (*n, format!("crop.{k} is a ratio such as \"4:5\", or [x, y, width, height] in shares of the frame"))
                            })?;
                            c.crop.insert(k.clone(), r);
                            continue;
                        }
                        let r: Rect = serde_json::from_value(v.clone()).map_err(|_| {
                            (*n, format!("{table}.{k} is [x, y, width, height], four shares of the frame"))
                        })?;
                        let inside = |a: f64, w: f64| a >= 0.0 && w > 0.0 && a + w <= 1.0 + 1e-9;
                        if !(inside(r[0], r[2]) && inside(r[1], r[3])) {
                            return Err((*n, format!("{table}.{k} must lie inside the frame. The numbers are shares from 0 to 1, not pixels")));
                        }
                        match *table {
                            "safe" => c.safe.insert(k.clone(), r),
                            "ignore" => c.ignore.insert(k.clone(), r),
                            "player" => c.player.insert(k.clone(), r),
                            _ => c.crop.insert(k.clone(), Crop::Box(r)).map(|_| r),
                        };
                    }
                }
                (["check", id], false) => {
                    let mut cc = CheckConfig { line: t.line, ..Default::default() };
                    for (k, (v, n)) in &t.keys {
                        match (k.as_str(), v) {
                            ("off", Value::Bool(b)) => cc.off = *b,
                            ("level", Value::String(s)) if s == "info" => cc.level = Some(Level::Info),
                            ("level", Value::String(s)) if s == "fail" => cc.level = Some(Level::Fail),
                            ("off", _) => return Err((*n, "off is true or false".into())),
                            ("level", _) => {
                                return Err((
                                    *n,
                                    "level is \"info\" or \"fail\". It can lower a grade, never raise it".into(),
                                ))
                            }
                            (_, Value::Number(x)) => {
                                cc.params.insert(k.clone(), x.as_f64().expect("finite"));
                                cc.param_lines.insert(k.clone(), *n);
                            }
                            _ => return Err((*n, format!("{k} must be a number"))),
                        }
                    }
                    c.checks.insert(id.to_string(), cc);
                }
                (["check"], _) => {
                    return Err((t.line, "write the check in quotes: [check.\"text.safe\"]".into()));
                }
                (["check", a, b], false) => {
                    return Err((t.line, format!("a check id needs quotes: [check.\"{a}.{b}\"]")));
                }
                (["waive"], true) => c.waive.push(waive(&t)?),
                (["subject"], true) => c.intent.subjects.push(typed(&t)?),
                (["contact"], true) => c.intent.contacts.push(typed(&t)?),
                (["apart"], true) => c.intent.apart.push(typed(&t)?),
                (["inside"], true) => c.intent.inside.push(typed(&t)?),
                (["axis"], true) => c.intent.axes.push(typed(&t)?),
                (["spin"], true) => c.intent.spins.push(typed(&t)?),
                (["dark"], true) => c.intent.dark.push(typed(&t)?),
                (["human"], true) => c.intent.humans.push(typed(&t)?),
                (["cue"], true) => c.intent.cues.push(typed(&t)?),
                (["level"], false) => c.intent.level = Some(typed(&t)?),
                ([name], array) => {
                    let lists =
                        ["waive", "subject", "contact", "apart", "inside", "axis", "spin", "dark", "cue", "human"];
                    let plain = ["safe", "ignore", "crop", "player", "check", "level"];
                    return Err((
                        t.line,
                        if !array && lists.contains(name) {
                            format!("{name} is a list: write [[{name}]]")
                        } else if array && plain.contains(name) {
                            format!("{name} is one table: write [{name}]")
                        } else {
                            format!(
                                "unknown table \"{name}\"{}",
                                did_you_mean(name, &[&lists[..], &plain[..]].concat())
                            )
                        },
                    ));
                }
                _ => return Err((t.line, format!("unknown table \"{}\"", t.path.join(".")))),
            }
        }
        Ok(c)
    }

    /// Every check id and parameter must exist: a misspelt limit must not be ignored.
    pub fn validate(&self, all: &Registry) -> Result<(), Fault> {
        for (id, cc) in &self.checks {
            let law = all.law(id).map_err(|m| (cc.line, m))?;
            for k in cc.params.keys() {
                if !law.params.iter().any(|p| p.name == k) {
                    let mut known: Vec<&str> = law.params.iter().map(|p| p.name).collect();
                    known.extend(["off", "level"]);
                    let line = cc.param_lines.get(k).copied().unwrap_or(cc.line);
                    return Err((
                        line,
                        format!(
                            "{id} has no parameter \"{k}\"{}. It knows: {}",
                            did_you_mean(k, &known),
                            known.join(", ")
                        ),
                    ));
                }
            }
        }
        for w in &self.waive {
            all.law(&w.check).map_err(|m| (w.line, m))?;
        }
        Ok(())
    }

    pub fn param(&self, check: &str, name: &str) -> Option<f64> {
        self.checks.get(check)?.params.get(name).copied()
    }

    /// the safe rectangle in pixels and where it came from; None when nobody declared one.
    /// The config file wins over a named profile, and a named profile over the header of the film.
    pub fn safe_rect(&self, name: &str, header: &Header) -> Option<(Rect, &'static str)> {
        let [w, h] = header.size;
        let px = |r: Rect| [r[0] * w, r[1] * h, r[2] * w, r[3] * h];
        if let Some(r) = self.safe.get(name) {
            return Some((px(*r), crate::CONFIG_FILE));
        }
        if let (Some(p), "text") = (&self.profile, name) {
            let from = match p.name {
                "vertical" => "the vertical profile",
                "square" => "the square profile",
                _ => "the wide profile",
            };
            return Some((px(p.safe), from));
        }
        header.safe.get(name).map(|r| (*r, "the film"))
    }
}

fn waive(t: &Table) -> Result<Waive, Fault> {
    let mut w = Waive { line: t.line, ..Default::default() };
    for (k, (v, n)) in &t.keys {
        match (k.as_str(), v) {
            ("check", Value::String(s)) => w.check = s.clone(),
            ("of", Value::String(s)) => w.of = Some(s.clone()),
            ("reason", Value::String(s)) => w.reason = s.trim().to_string(),
            ("from", Value::Number(x)) => w.from = x.as_f64(),
            ("to", Value::Number(x)) => w.to = x.as_f64(),
            ("check" | "of" | "reason", _) => return Err((*n, format!("{k} is a text in quotes"))),
            ("from" | "to", _) => return Err((*n, format!("{k} is a number of seconds"))),
            _ => {
                let hint = did_you_mean(k, &["check", "of", "from", "to", "reason"]);
                return Err((*n, format!("a waiver has no \"{k}\"{hint}. It knows check, of, from, to and reason")));
            }
        }
    }
    if w.check.is_empty() {
        return Err((t.line, "a waiver needs check = \"...\"".into()));
    }
    if w.reason.is_empty() {
        return Err((t.line, "a waiver needs a reason. It stays visible in every report".into()));
    }
    Ok(w)
}

/// The intent tables have the fields of docs/FORMAT.md, so the same types read them.
fn typed<T: DeserializeOwned>(t: &Table) -> Result<T, Fault> {
    let o: Map<String, Value> = t.keys.iter().map(|(k, v)| (k.clone(), v.0.clone())).collect();
    serde_json::from_value(Value::Object(o)).map_err(|e| {
        let m = tidy(&e.to_string());
        let line =
            t.keys.iter().find(|(k, _)| m.starts_with(&format!("unknown field `{k}`"))).map_or(t.line, |(_, v)| v.1);
        (line, format!("{}: {}", t.path.join("."), m.replace(" Your own data goes in \"ext\"", "")))
    })
}

// ---------- the TOML subset ----------
struct Table {
    path: Vec<String>,
    array: bool,
    line: usize,
    keys: BTreeMap<String, (Value, usize)>,
}

/// Tables, arrays of tables, bare and quoted keys, basic strings, numbers, booleans, one-line arrays, comments.
fn tables(s: &str) -> Result<Vec<Table>, Fault> {
    let mut out = vec![Table { path: vec![], array: false, line: 1, keys: BTreeMap::new() }];
    for (i, text) in s.trim_start_matches('\u{feff}').lines().enumerate() {
        let n = i + 1;
        let mut p = Reader { s: text, at: 0 };
        let e = |m: String| (n, m);
        p.space();
        if p.done() {
            continue;
        }
        if p.eat("[") {
            let array = p.eat("[");
            let mut path = Vec::new();
            loop {
                p.space();
                path.push(p.key().map_err(e)?);
                p.space();
                if !p.eat(".") {
                    break;
                }
            }
            if !p.eat(if array { "]]" } else { "]" }) {
                return Err(e(format!("the table name must end with {}", if array { "]]" } else { "]" })));
            }
            p.end().map_err(e)?;
            out.push(Table { path, array, line: n, keys: BTreeMap::new() });
        } else {
            let k = p.key().map_err(e)?;
            p.space();
            if p.rest().starts_with('.') {
                return Err(e("a key with a dot needs quotes, or its own [table]".into()));
            }
            if !p.eat("=") {
                return Err(e(format!("expected {k} = value")));
            }
            p.space();
            let v = p.value().map_err(e)?;
            p.end().map_err(e)?;
            if out.last_mut().expect("root").keys.insert(k.clone(), (v, n)).is_some() {
                return Err(e(format!("{k} is written twice in this table")));
            }
        }
    }
    Ok(out)
}

struct Reader<'a> {
    s: &'a str,
    at: usize,
}
impl<'a> Reader<'a> {
    fn rest(&self) -> &'a str {
        &self.s[self.at..]
    }
    fn space(&mut self) {
        self.at += self.rest().len() - self.rest().trim_start_matches([' ', '\t']).len();
    }
    fn done(&self) -> bool {
        self.rest().is_empty() || self.rest().starts_with('#')
    }
    fn eat(&mut self, t: &str) -> bool {
        let y = self.rest().starts_with(t);
        if y {
            self.at += t.len()
        }
        y
    }
    fn end(&mut self) -> Result<(), String> {
        self.space();
        if self.done() {
            Ok(())
        } else {
            Err(format!("cannot read \"{}\" here. One entry goes on one line", self.rest()))
        }
    }
    fn take(&mut self, ok: impl Fn(char) -> bool) -> &'a str {
        let r = self.rest();
        let n = r.find(|c| !ok(c)).unwrap_or(r.len());
        self.at += n;
        &r[..n]
    }
    fn key(&mut self) -> Result<String, String> {
        if self.rest().starts_with('"') {
            return self.string();
        }
        match self.take(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            "" => Err(format!("expected a name, found \"{}\"", self.rest())),
            k => Ok(k.to_string()),
        }
    }
    fn string(&mut self) -> Result<String, String> {
        if self.rest().starts_with("\"\"\"") {
            return Err("texts over several lines are not supported".into());
        }
        self.at += 1;
        let mut o = String::new();
        let mut it = self.rest().char_indices();
        while let Some((i, c)) = it.next() {
            match c {
                '"' => {
                    self.at += i + 1;
                    return Ok(o);
                }
                '\\' => match it.next().map(|x| x.1) {
                    Some('n') => o.push('\n'),
                    Some('t') => o.push('\t'),
                    Some('r') => o.push('\r'),
                    Some('b') => o.push('\x08'),
                    Some('f') => o.push('\x0c'),
                    Some(q @ ('"' | '\\')) => o.push(q),
                    Some(u @ ('u' | 'U')) => {
                        let hex: String = it.by_ref().take(if u == 'u' { 4 } else { 8 }).map(|x| x.1).collect();
                        let c = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32);
                        o.push(c.ok_or_else(|| format!("{hex} is not the number of a character"))?);
                    }
                    x => {
                        return Err(format!(
                            "unknown escape \\{} in a text",
                            x.map_or(String::new(), |c| c.to_string())
                        ))
                    }
                },
                c => o.push(c),
            }
        }
        Err("the text has no closing quote".into())
    }
    fn value(&mut self) -> Result<Value, String> {
        let r = self.rest();
        if r.starts_with('"') {
            return Ok(Value::String(self.string()?));
        }
        if self.eat("[") {
            let mut v = Vec::new();
            loop {
                self.space();
                if self.eat("]") {
                    return Ok(Value::Array(v));
                }
                if self.done() {
                    return Err("an array must end on its own line with ]".into());
                }
                if self.rest().starts_with('[') {
                    return Err("arrays inside arrays are not used here".into());
                }
                v.push(self.value()?);
                self.space();
                if !self.eat(",") && !self.rest().starts_with(']') && !self.done() {
                    return Err("array entries need a comma between them".into());
                }
            }
        }
        if r.starts_with('\'') || r.starts_with('{') {
            return Err("use a text in \"double quotes\", a number, true, false or an [array]".into());
        }
        let w = self.take(|c| c.is_ascii_alphanumeric() || "+-._:".contains(c));
        match w {
            "true" => return Ok(Value::Bool(true)),
            "false" => return Ok(Value::Bool(false)),
            _ => {}
        }
        let bad = || format!("\"{}\" is not a value. Texts need quotes", if w.is_empty() { self.rest() } else { w });
        let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
        if w.char_indices()
            .any(|(i, c)| c == '_' && !(digit(w[..i].chars().next_back()) && digit(w[i + 1..].chars().next())))
        {
            return Err(bad());
        }
        let t = w.replace('_', "");
        let t = t.strip_prefix('+').unwrap_or(&t);
        if !t.bytes().all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b)) || t.starts_with('+') {
            return Err(bad());
        }
        if let Ok(i) = t.parse::<i64>() {
            return Ok(Value::Number(i.into()));
        }
        t.parse::<f64>().ok().and_then(Number::from_f64).map(Value::Number).ok_or_else(bad)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;

    const ALL: &str = r##"
profile = "vertical" # where it is shown

[safe]
text = [0.08, 0.14, 0.84, 0.51]   # shares
[ignore]
captions = [0, 0.9, 1, 0.1]

[check."text.contrast"]
min_ratio = 4.5
hold = 0.5
[check."cam.jerk"]
off = true
[check . "box.contact"]
level = "info"

[[subject]]
of = "node:hero"
frame = "whole"
min_height = 0.2
[[subject]]
of = "op:a # b\n\U000000e9"
[[contact]]
a = "joint:body/foot"
on = "ground:floor"
from = 0
to = 1_0.5
[[axis]]
a = "node:x"
b = "node:y"
from = 0
to = 9
crosses = [2, 3.5,]
[[spin]]
of = "node:wheel"
fold = 5
turns_per_second = -2e0
[level]
max_roll_deg = 1

[[waive]]
check = "text.overlap"
of = "op:title"
from = 2.0
to = 2.6
reason = "the words merge on purpose"
"##;

    #[test]
    fn the_whole_file() {
        let c = Config::parse(ALL).unwrap();
        assert_eq!(c.profile.as_ref().unwrap().name, "vertical");
        assert_eq!(c.param("text.contrast", "min_ratio"), Some(4.5));
        assert!(c.checks["cam.jerk"].off);
        assert_eq!((c.safe.len(), c.ignore["captions"]), (1, [0.0, 0.9, 1.0, 0.1]));
        assert_eq!(c.checks["box.contact"].level, Some(Level::Info));
        assert_eq!(c.intent.subjects.len(), 2);
        assert_eq!(c.intent.subjects[1].of, "op:a # b\n\u{e9}");
        assert_eq!(c.intent.contacts[0].to, 10.5);
        assert_eq!(c.intent.axes[0].crosses, [2.0, 3.5]);
        assert_eq!(c.intent.spins[0].fold, 5);
        assert_eq!(c.intent.level.as_ref().unwrap().max_roll_deg, 1.0);
        assert_eq!(ALL.lines().nth(c.waive[0].line - 1), Some("[[waive]]"));
        assert!(Config::parse("").is_ok());
    }

    #[test]
    fn mistakes_name_their_line() {
        for (text, line, word) in [
            ("profle = \"wide\"", 1, "profile"),
            ("profile = \"vertcal\"", 1, "vertical"),
            ("\n[safe]\ntext = [80, 100, 900, 900]", 3, "shares"),
            ("[ignore]\ncaptions = [0, 900, 1080, 180]", 2, "ignore.captions must lie inside"),
            ("[ignore]\ncaptions = 0.9", 2, "ignore.captions is [x, y"),
            ("[[ignore]]", 1, "write [ignore]"),
            ("[crop]\nfeed = \"4 by 5\"", 2, "4:5"),
            ("[crop]\nfeed = \"0:5\"", 2, "4:5"),
            ("[crop]\nfeed = 0.8", 2, "crop.feed"),
            ("[player]\nbuttons = [900, 0, 100, 400]", 2, "shares"),
            ("[player]\nbuttons = \"4:5\"", 2, "player.buttons"),
            ("[[player]]\nx = 1", 1, "[player]"),
            ("[check.text.safe]", 1, "[check.\"text.safe\"]"),
            ("[check.\"text.safe\"]\nhold = \"x\"", 2, "number"),
            ("[check.\"a.b\"]\n[check.\"a.b\"]", 2, "twice"),
            ("[subject]\nof = \"op:a\"", 1, "[[subject]]"),
            ("[[subject]]\nof = \"op:a\"\nmin_hight = 0.2", 3, "min_height"),
            ("[[subject]]\nframe = \"whole\"", 1, "of"),
            ("[[waive]]\ncheck = \"text.safe\"", 1, "reason"),
            ("[[waives]]", 1, "Did you mean \"waive\""),
            ("a = 1\na = 2", 2, "twice"),
            ("x = 'a'", 1, "double quotes"),
            ("x = [1,", 1, "]"),
            ("x = [1", 1, "]"),
            ("x = abc", 1, "quotes"),
            ("x = \"abc", 1, "closing"),
            ("x = 1 2", 1, "One entry"),
            ("x = 1__0", 1, "not a value"),
            ("x = nan", 1, "not a value"),
            ("[a", 1, "]"),
            ("= 3", 1, "name"),
        ] {
            let e = Config::parse(text).expect_err(text);
            assert_eq!(e.0, line, "{text}: {}", e.1);
            assert!(e.1.contains(word), "{text}: \"{}\" lacks {word}", e.1);
        }
    }

    #[test]
    fn a_crop_is_a_rectangle_or_a_ratio_in_the_middle() {
        let c = Config::parse(
            "[crop]\nfeed = \"4:5\"\npost = [0.1, 0.2, 0.5, 0.5]\nwide = \"16:9\"\n[player]\nbar = [0, 0.9, 1, 0.1]",
        )
        .unwrap();
        assert_eq!(c.crop["feed"].rect([1080.0, 1920.0]), [0.0, 285.0, 1080.0, 1350.0]);
        assert_eq!(c.crop["feed"].rect([1000.0, 500.0]), [300.0, 0.0, 400.0, 500.0]);
        assert_eq!(c.crop["post"].rect([100.0, 200.0]), [10.0, 40.0, 50.0, 100.0]);
        assert_eq!(c.crop["wide"].rect([1920.0, 1080.0]), [0.0, 0.0, 1920.0, 1080.0]);
        assert_eq!(c.player["bar"], [0.0, 0.9, 1.0, 0.1]);
    }
    #[test]
    fn who_wins_the_safe_rectangle() {
        let mut m = testkit::Make::sparse([200.0, 100.0], 10.0, 1.0);
        m.header.safe.insert("text".into(), [1.0, 2.0, 3.0, 4.0]);
        let h = &m.header;
        let mut c = Config::default();
        assert_eq!(c.safe_rect("text", h), Some(([1.0, 2.0, 3.0, 4.0], "the film")));
        assert_eq!(c.safe_rect("logo", h), None);
        c.profile = Some(Profile::named("wide").unwrap());
        assert_eq!(c.safe_rect("text", h).unwrap().1, "the wide profile");
        c.safe.insert("text".into(), [0.5, 0.5, 0.25, 0.5]);
        assert_eq!(c.safe_rect("text", h), Some(([100.0, 50.0, 50.0, 50.0], crate::CONFIG_FILE)));
    }

    #[test]
    fn broken_text_never_panics() {
        let mut r = testkit::Rng(3);
        let all: Vec<char> = ALL.chars().collect();
        for _ in 0..5000 {
            let mut c = all.clone();
            for _ in 0..1 + r.below(4) {
                let i = r.below(c.len());
                if r.below(2) == 0 {
                    c[i] = ['"', '\\', '[', ']', '=', '.', '_', '\u{e9}', '\n', '#', '-', 'e'][r.below(12)]
                } else {
                    c.remove(i);
                }
            }
            let _ = Config::parse(&c.into_iter().collect::<String>());
        }
    }
}
