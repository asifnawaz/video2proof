//! The film format, version 1. One JSON object per line. See docs/FORMAT.md.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub type Mat4 = [f64; 16]; // column-major, column vectors
pub type V3 = [f64; 3];
pub type Rect = [f64; 4]; // x, y, w, h in frame pixels, y down

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
// nearly every line is a sample, the largest one, so a box would only add an allocation to each
#[allow(clippy::large_enum_variant)]
pub enum Line {
    Header(Header),
    Mesh(Mesh),
    Material(Material),
    Node(NodeDef),
    Rig(Rig),
    Ground(Ground),
    Intent(Intent),
    Sound(Sound),
    Sample(Sample),
    End(End),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sampling {
    Frames,
    Sparse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipZ {
    NegOneOne,
    ZeroOne,
    Reversed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Header {
    pub format: u32,
    pub size: [f64; 2],
    pub fps: f64,
    pub duration: f64,
    pub sampling: Sampling,
    /// Omitted nodes, rigs and lights keep their last state when true. Draw operations are always complete.
    #[serde(default, skip_serializing_if = "is_false")]
    pub delta: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cuts: Vec<f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub safe: BTreeMap<String, Rect>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fonts: Vec<Font>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<[f64; 4]>,
    #[serde(default = "one")]
    pub metres_per_unit: f64,
    #[serde(default = "up_y")]
    pub up: V3,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip_z: Option<ClipZ>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth_bits: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recorder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext: Option<Value>,
}
fn one() -> f64 {
    1.0
}
fn up_y() -> V3 {
    [0.0, 1.0, 0.0]
}
fn yes() -> bool {
    true
}
fn is_false(b: &bool) -> bool {
    !*b
}
fn is_true(b: &bool) -> bool {
    *b
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Font {
    pub family: String,
    /// true: texts are drawn with it. false: it is not there, and texts are drawn with another font. Absent: nobody can say
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loaded: Option<bool>,
}

// ---------- 2D ----------
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpKind {
    Fill,
    Stroke,
    Text,
    Image,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Paint {
    /// r, g, b in 0..255 and a in 0..1, sRGB, straight alpha
    Solid([f64; 4]),
    Linear {
        linear: [f64; 4],
        stops: Vec<(f64, [f64; 4])>,
    },
    /// every channel lies between these two colours; for images, patterns, shaders
    Range {
        range: [[f64; 4]; 2],
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Op {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub kind: OpKind,
    #[serde(rename = "box")]
    pub bbox: Rect,
    /// flattened rings in frame pixels; absent means the box itself is the shape
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rings: Option<Vec<Vec<[f64; 2]>>>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub evenodd: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    /// absent means unknown: checks that need it answer UNSURE
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paint: Option<Paint>,
    #[serde(default = "one")]
    pub alpha: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blend: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<Rect>,
    /// a clip or filter that the recorder could not express
    #[serde(default, skip_serializing_if = "is_false")]
    pub inexact: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<TextInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextInfo {
    pub string: String,
    pub px: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<f64>,
    /// outline, shadow or halo drawn with the text
    #[serde(default, skip_serializing_if = "is_false")]
    pub halo: bool,
}

// ---------- 3D ----------
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mesh {
    pub id: String,
    pub positions: Vec<V3>,
    pub triangles: Vec<[u32; 3]>,
    /// largest distance, in units, between this mesh and the surface that is drawn; 0 when it is the drawn mesh
    #[serde(default)]
    pub error: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub id: String,
    /// true when the material shows black with no light (standard, physical, lambert, phong, principled)
    pub lit: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[f64; 4]>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub emissive: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub transparent: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub double_sided: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub depth_offset: bool,
    /// false: drawn without a depth test, so it can show through what is in front of it
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub depth_test: bool,
    /// false: it leaves no depth behind, so what is drawn later can show through it
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub depth_write: bool,
    /// parts of the surface may be missing: an alpha test, dithered alpha, a clipping plane, a stencil
    #[serde(default, skip_serializing_if = "is_false")]
    pub holes: bool,
    /// it brings light of its own to its surface: a baked light map, or an environment map set on the material
    #[serde(default, skip_serializing_if = "is_false")]
    pub own_light: bool,
    /// a shader of the user's own: shape, holes and light may differ from what is written here
    #[serde(default, skip_serializing_if = "is_false")]
    pub inexact: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub textures: Vec<Texture>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext: Option<Value>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Texture {
    pub slot: String,
    pub name: String,
    pub loaded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Solid {
    #[default]
    No,
    Box,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeDef {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// local axis-aligned bounds: min, max. They must contain all that is drawn for the node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<[V3; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesh: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    /// box: the local bounds are a filled solid that nothing may enter
    #[serde(default)]
    pub solid: Solid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rig {
    pub id: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub rigid: bool,
    pub joints: Vec<Joint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext: Option<Value>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Joint {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<usize>,
    /// rest transform in the parent joint's space
    pub rest: Mat4,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<Limit>,
}
/// Rotation away from rest: twist about the axis lies in twist_deg, and the swing off the axis is at most swing_deg.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limit {
    pub axis: V3,
    pub twist_deg: [f64; 2],
    pub swing_deg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ground {
    pub id: String,
    pub point: V3,
    pub normal: V3,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    pub id: String,
    /// world to camera; the camera looks along its own -Z with +Y up
    pub view: Mat4,
    pub proj: Mat4,
    pub near: f64,
    pub far: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lens: Option<Lens>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lens {
    pub focus: f64,
    pub focal_mm: f64,
    pub f_number: f64,
    pub sensor_height_mm: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeState {
    pub world: Mat4,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default = "one")]
    pub opacity: f64,
    /// replaces the bounds of the node line at this instant (skinned or morphed meshes)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<[V3; 2]>,
    /// true when the mesh line no longer has the drawn shape (skinned or morphed meshes)
    #[serde(default, skip_serializing_if = "is_false")]
    pub deformed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LightKind {
    Ambient,
    Directional,
    Point,
    Spot,
    Area,
    Environment,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Light {
    pub id: String,
    pub kind: LightKind,
    pub intensity: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[f64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world: Option<Mat4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<f64>,
}

// ---------- pixels ----------
/// Per-cell mean relative luminance of the decoded frame, row by row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pixels {
    pub cols: usize,
    pub rows: usize,
    pub lum: Vec<f64>,
    /// share of pixels at code 255 and at code 0
    pub white: f64,
    pub black: f64,
    /// mean absolute 8-bit luma difference from the previous decoded frame; absent on the first
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<f64>,
    /// how many frames long this one picture stands, for a gap in a video: the next sample comes that many frames later.
    /// Absent is 1. Only for a sample that holds nothing else, in a film with sampling frames
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frames: Option<u32>,
    /// a finer grid, for checks of what moves; absent when the recorder does not write one
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tiles: Option<Tiles>,
}
/// Mean 8-bit luma of small tiles that are close to square, row by row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tiles {
    pub cols: usize,
    pub rows: usize,
    /// in tenths of a level: 0 to 2550
    pub luma: Vec<u16>,
}
impl Pixels {
    pub fn stands(&self) -> usize {
        self.frames.map_or(1, |n| n as usize)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sample {
    pub t: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ops: Option<Vec<Op>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<Camera>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nodes: Option<BTreeMap<String, NodeState>>,
    /// world matrix of every joint, in the order of the rig line
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rigs: Option<BTreeMap<String, Vec<Mat4>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lights: Option<Vec<Light>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixels: Option<Pixels>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext: Option<Value>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct End {
    pub samples: usize,
}

// ---------- sound ----------
/// What was measured in the sound of a video. It has a clock of its own: step k begins k steps after `start`, whatever the
/// frame rate is. All levels are hundredths of a decibel, and -12000 is silence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sound {
    /// samples a second
    pub rate: u32,
    pub channels: u32,
    /// seconds of the film at which the first sample is heard; below 0 when it comes before the first picture
    #[serde(default)]
    pub start: f64,
    /// seconds
    pub duration: f64,
    /// every 5 ms: the mean power of all channels, without a constant offset
    pub level: Vec<i32>,
    /// every 5 ms: how far one sample stood out of the line between its two neighbours, at most; a step of full scale is 0
    pub edge: Vec<i32>,
    /// every 100 ms: the K-weighted power of BS.1770, in LUFS. Empty when nobody knows where the channels belong
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loud: Vec<i32>,
    /// every 100 ms: the largest value of the wave, also between the samples, in dBTP
    pub peak: Vec<i32>,
    /// [step of 100 ms, samples]: the longest run of two samples or more at or over full scale that begins there
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub full: Vec<[u32; 2]>,
    /// true: this is a part of a longer sound, which had begun before it, or goes on after it
    #[serde(default, skip_serializing_if = "is_false")]
    pub begun: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub goes_on: bool,
}
impl Sound {
    /// when the last sample ends, in seconds of the film
    pub fn end(&self) -> f64 {
        self.start + self.duration
    }
}

// ---------- intent ----------
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Intent {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub subjects: Vec<Subject>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub contacts: Vec<Contact>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub apart: Vec<Pair>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub inside: Vec<Pair>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub axes: Vec<Axis>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<Level>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub spins: Vec<Spin>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dark: Vec<Dark>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cues: Vec<Cue>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub humans: Vec<Human>,
}
impl Human {
    /// The joints that were named by hand: the part, and the name.
    pub fn named(&self) -> Vec<(&'static str, &str)> {
        let all = [
            ("hips", &self.hips),
            ("chest", &self.chest),
            ("left_upper_arm", &self.left_upper_arm),
            ("left_lower_arm", &self.left_lower_arm),
            ("left_hand", &self.left_hand),
            ("left_upper_leg", &self.left_upper_leg),
            ("left_lower_leg", &self.left_lower_leg),
            ("left_foot", &self.left_foot),
            ("left_toes", &self.left_toes),
            ("right_upper_arm", &self.right_upper_arm),
            ("right_lower_arm", &self.right_lower_arm),
            ("right_hand", &self.right_hand),
            ("right_upper_leg", &self.right_upper_leg),
            ("right_lower_leg", &self.right_lower_leg),
            ("right_foot", &self.right_foot),
            ("right_toes", &self.right_toes),
        ];
        all.into_iter().filter_map(|(part, name)| Some((part, name.as_deref()?))).collect()
    }
}
/// This rig has the body of a person. Its joints are found by their names; one that is not found can be named here.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Human {
    pub rig: String,
    /// height of the level ground it stands on; without it the only ground of the film counts
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hips: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_upper_arm: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_lower_arm: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_hand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_upper_leg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_lower_leg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_foot: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_toes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_upper_arm: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_lower_arm: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_hand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_upper_leg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_lower_leg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_foot: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_toes: Option<String>,
}
/// Something is seen at this time, and its sound begins with it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cue {
    pub at: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// seconds that the sound may come before and after the picture, in place of the limits of the check
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub early: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub late: Option<f64>,
}
/// A time in which the scene is meant to be without light.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dark {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Framing {
    #[default]
    Any,
    Whole,
}
/// Reference: "op:ID", "node:ID", "joint:RIG/NAME" or "ground:ID".
pub type Ref = String;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Subject {
    pub of: Ref,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    /// absent: the subject may leave the frame
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<Framing>,
    /// smallest height on screen, as a share of the frame height
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_height: Option<f64>,
    /// smallest visible share of its silhouette
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_visible: Option<f64>,
    /// must be in focus
    #[serde(default, skip_serializing_if = "is_false")]
    pub sharp: bool,
    /// must not be see-through
    #[serde(default, skip_serializing_if = "is_false")]
    pub opaque: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contact {
    pub a: Ref,
    pub on: Ref,
    pub from: f64,
    pub to: f64,
    /// distance from the reference point to the sole, in units: a joint sits above the floor it stands on
    #[serde(default)]
    pub offset: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slide: Option<f64>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pair {
    pub a: Ref,
    pub b: Ref,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tol: Option<f64>,
}
/// The line of action between two subjects. Cuts listed in crosses may change side.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Axis {
    pub a: Ref,
    pub b: Ref,
    pub from: f64,
    pub to: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub crosses: Vec<f64>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    pub max_roll_deg: f64,
}
/// A turning shape that looks the same after 1/fold of a turn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spin {
    pub of: Ref,
    pub fold: u32,
    pub turns_per_second: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
}
