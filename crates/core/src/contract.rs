//! The check contract. See docs/DESIGN.md, section 4.
use crate::{config::Config, film::Film, model::Rect};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Level {
    Info,
    Fail,
}

/// What a finding rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    /// a recorded instant shows the fault; true whatever happens between samples
    Sample,
    /// follows from the straight or slerp path between two samples (section 3); INFO at most when sampling is sparse
    Between,
    /// a plain fact in the recording, such as a font that did not load
    Record,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Need {
    Ops,
    Pixels,
    Camera,
    Nodes,
    Meshes,
    Rigs,
    Lights,
    Materials,
    Intent,
    Safe,
    Crop,
    Player,
    Sound,
}
impl Need {
    /// the end of the sentence "needs ..."
    pub fn words(self) -> &'static str {
        match self {
            Need::Ops => "2D operations (ops)",
            Need::Pixels => "decoded pixels (pixels)",
            Need::Camera => "a camera",
            Need::Nodes => "nodes in the samples",
            Need::Meshes => "a node with a mesh",
            Need::Rigs => "a rig",
            Need::Lights => "recorded lights",
            Need::Materials => "a node with a material",
            Need::Sound => "the sound of a video (sound)",
            Need::Intent => concat!("declared intent, in the film or in ", crate::name!(), ".toml"),
            Need::Crop => concat!("a second crop: [crop] in ", crate::name!(), ".toml"),
            Need::Player => concat!("the parts that a player draws over: [player] in ", crate::name!(), ".toml"),
            Need::Safe => {
                concat!("a safe rectangle: --profile, [safe] in ", crate::name!(), ".toml, or safe in the header")
            }
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Param {
    pub name: &'static str,
    pub default: f64,
    pub unit: &'static str,
    pub source: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Law {
    pub id: &'static str,
    pub title: &'static str,
    /// one sentence, true or false of a film
    pub law: &'static str,
    /// the highest level the check may report
    pub grade: Level,
    pub needs: &'static [Need],
    pub params: &'static [Param],
    /// why a finding cannot be wrong, and the error bound
    pub proof: &'static str,
    /// what the check does not see
    pub limits: &'static str,
    pub fix: &'static str,
}

/// A time as it is written in a report: to the millionth of a second, since films give their times no finer.
pub fn seconds<S: serde::Serializer>(t: &f64, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_f64(tidy(*t, 6))
}
/// A measured value as it is written in a report: nine digits, so that 0.1 + 0.2 is 0.3.
pub fn digits<S: serde::Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
    let before = if *v == 0.0 || !v.is_finite() { 0 } else { v.abs().log10().floor() as i32 + 1 };
    s.serialize_f64(tidy(*v, 9 - before))
}
/// v with this many places behind the point. The number is read back from its text, so it is the nearest one to that.
fn tidy(v: f64, places: i32) -> f64 {
    if !v.is_finite() || !(0..=300).contains(&places) {
        return v;
    }
    let r = format!("{v:.0$}", places as usize).parse().unwrap_or(v);
    if r == 0.0 {
        0.0
    } else {
        r
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Seen {
    pub id: String,
    #[serde(serialize_with = "seconds")]
    pub t: f64,
    #[serde(rename = "box", skip_serializing_if = "Option::is_none")]
    pub bbox: Option<Rect>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub check: &'static str,
    pub level: Level,
    #[serde(serialize_with = "seconds")]
    pub from: f64,
    #[serde(serialize_with = "seconds")]
    pub to: f64,
    /// line of the recording that shows it, 1-based
    pub line: usize,
    pub seen: Vec<Seen>,
    #[serde(serialize_with = "digits")]
    pub measured: f64,
    #[serde(serialize_with = "digits")]
    pub limit: f64,
    pub unit: &'static str,
    /// largest possible error of measured, same unit
    #[serde(serialize_with = "digits")]
    pub bound: f64,
    pub basis: Basis,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waived: Option<String>,
}

pub struct Cx<'a> {
    pub film: &'a Film,
    pub cfg: &'a Config,
}
impl<'a> Cx<'a> {
    /// value set in the config file under [check."ID"], else the default of the law
    pub fn param(&self, law: &'static Law, name: &str) -> f64 {
        self.cfg
            .param(law.id, name)
            .unwrap_or_else(|| law.params.iter().find(|p| p.name == name).expect("undeclared parameter").default)
    }
    /// true when the user wrote the value, so an INFO default may count as a stated limit
    pub fn stated(&self, law: &'static Law, name: &str) -> bool {
        self.cfg.param(law.id, name).is_some()
    }
}

/// What one check produced. A check calls tested() once per thing it decided, so that a pass on nothing is never printed as PASS.
#[derive(Debug, Default)]
pub struct Out {
    pub findings: Vec<Finding>,
    pub tested: usize,
    pub unsure: Vec<String>,
    pub skipped: Option<String>,
}
impl Out {
    pub fn tested(&mut self) {
        self.tested += 1
    }
    pub fn unsure(&mut self, why: impl Into<String>) {
        self.unsure.push(why.into())
    }
    pub fn skip(&mut self, why: impl Into<String>) {
        self.skipped = Some(why.into())
    }
    pub fn push(&mut self, f: Finding) {
        self.findings.push(f)
    }
}

pub trait Check: Send + Sync {
    fn law(&self) -> &'static Law;
    /// Called only when every Need is in the film. Must not panic on any film the reader accepted.
    fn run(&self, cx: &Cx, out: &mut Out);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Verdict {
    Pass,
    Fail,
    Info,
    Unsure,
    Skip,
}
