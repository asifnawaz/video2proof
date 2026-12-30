# video2proof 0.1: design

video2proof checks videos made by code. It reads a recording of what was drawn, applies laws of geometry, colour and time, and reports each fault with seconds, boxes and names. It does not judge taste.

The format is in [FORMAT.md](FORMAT.md). This page fixes the contract, the design of the checks and the command line. What each check does today, with its exact limits, is in [CHECKS.md](CHECKS.md); that page is made from the program.

## 1. Rules that shape everything

1. **A FAIL is a theorem about the recording.** Each FAIL law has a sentence that is true or false, a proof note, an error bound, tests on a known-good and a known-bad film, and a property test against a brute-force reference. A check that lacks one of these is INFO.
2. **Three answers, not two.** When the inputs cannot settle a law, the answer is UNSURE with the reason. When inputs are missing it is SKIP. Neither is printed as PASS.
3. **Bounds must err toward silence.** Where a value is only known as a range, FAIL needs the whole range on the wrong side.
4. **Intent is declared, never guessed.** No detection of people, faces or "the main thing".
5. **A limit names its source.** It is a standard, a convention, a physical fact, or the user's own number. Our own choices are called choices.
6. **No network, no telemetry, no file opened because a film names it.** Dependencies: `serde` and `serde_json`.

## 2. Parts

| crate | does | depends on |
|---|---|---|
| `video2proof-core` | format types, reader, certified solver, 3D maths and projection, colour, contract, registry, config, runner, reports, test kit | serde, serde_json |
| `video2proof-2d` | checks on `ops` and `pixels`, tracks, 2D geometry | core |
| `video2proof-3d` | checks on the scene, 3D geometry, depth raster | core |
| `video2proof-record` | glTF, GLB and video to a film | core |
| `video2proof` | the command line program | all four |

Recorders that must run inside another program (canvas, three.js, Blender) are small scripts under `recorders/`. `cargo install video2proof` is all a user needs for the core.

## 3. Time: what is true between samples

**`frames` sampling.** The video shows sample k from `k / fps` to `(k + 1) / fps` and nothing else. A law about the picture is decided at the samples, exactly. A fault on n frames in a row lasts n / fps.

**`sparse` sampling.** Between samples video2proof uses this path:

- numbers, box edges, alpha and joint or node origins: straight line;
- rotation: slerp on the shorter arc, at constant angular speed;
- scale: straight line, from the split of the matrix into translation, rotation and scale. A matrix with shear has no such split: only its samples count;
- the camera: the inverse of `view`, as a pose; `proj` entry by entry;
- colour is not interpolated;
- nothing crosses a cut, a change of `visible`, or an operation without a partner in the next sample. Partners share an `id` and its ordinal among operations with that id, or, without id, kind, text and ordinal.

The true film may leave that path. If each coordinate has acceleration at most A, it leaves it by at most A h^2 / 8 over a gap h. The recorder seldom knows A, so video2proof does not claim to see between sparse samples: a fault that no sample shows is at most INFO. A fault that must last (a `hold`) needs at least two samples in a row that show it, and no sample inside the span that does not.

**One exception.** For solids and the camera path, the straight path between two neighbouring frames is itself what the law is about ("the camera did not pass through the wall"). With `frames` sampling such a finding may be FAIL with basis `between`.

### Certified intervals

The solver never estimates a slope from samples. The caller gives a proven Lipschitz constant L for f, and each cell of width w is settled by its midpoint: f(mid) > L w / 2 proves f > 0 on the whole cell, and f(mid) <= -L w / 2 proves f <= 0. Other cells are split, down to the tolerance; what remains is `open` and reported as UNSURE, never dropped. A 2 ms event in a 10 s span is found by proof (tested).

Constants for the paths above, over a gap h, with total turn theta, rotation speed w = theta / h, translation speed v = |dT| / h, and scale change speed e = max|dS| / h:

- a point p of a node, |p| <= r, largest scale s: `v + w s r + e r`
- the signed distance from the camera to a solid box with half size b and centre c in the node: `v_cam + v + w D + e (|c| + |b|)`, where D is the largest camera to node origin distance on the gap (a convex function, so the larger end value)
- a world point seen from the camera: `v_cam + w_cam D + L_point`
- a frustum side with unit normal n that does not change: the constant of the camera-space point. If `proj` changes in the gap, add `|dn| / h` times the largest distance

The signed distance to a box has slope 1, so these are sums of speeds. Functions that are linear on a gap use `all_positive_linear`, which is exact up to rounding.

**Rounding.** Checks use f64 and pass `noise`: 1e-9 times the largest coordinate in play, at least 1e-12. No FAIL is reported when the measured value beats the limit by less than `bound`.

## 4. The contract

The source is the contract. `contract.rs` is printed whole; of the other files only what a check or a recorder calls. A signature changes only through the core builder, who tells the others.

### contract.rs

```rust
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
            Need::Intent => "declared intent, in the film or in video2proof.toml",
            Need::Crop => "a second crop: [crop] in video2proof.toml",
            Need::Player => "the parts that a player draws over: [player] in video2proof.toml",
            Need::Safe => "a safe rectangle: --profile, [safe] in video2proof.toml, or safe in the header",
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

#[derive(Debug, Clone, Serialize)]
pub struct Seen {
    pub id: String,
    pub t: f64,
    #[serde(rename = "box", skip_serializing_if = "Option::is_none")]
    pub bbox: Option<Rect>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub check: &'static str,
    pub level: Level,
    pub from: f64,
    pub to: f64,
    /// line of the recording that shows it, 1-based
    pub line: usize,
    pub seen: Vec<Seen>,
    pub measured: f64,
    pub limit: f64,
    pub unit: &'static str,
    /// largest possible error of measured, same unit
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
    /// value set in video2proof.toml under [check."ID"], else the default of the law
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
```

### solve.rs, math.rs, color.rs

```rust
// solve.rs: certified intervals
pub struct Spans { pub yes: Vec<(f64, f64)>, pub open: Vec<(f64, f64)> }
pub fn positive_spans(f: &dyn Fn(f64) -> f64, lip: f64, a: f64, b: f64, tol_t: f64, tol_v: f64, noise: f64) -> Spans;
pub fn all_positive_linear(ends: &[(f64, f64)], a: f64, b: f64) -> Option<(f64, f64)>;
pub fn merge(v: Vec<(f64, f64)>, eps: f64) -> Vec<(f64, f64)>;
pub fn intersect(a: &[(f64, f64)], b: &[(f64, f64)]) -> Vec<(f64, f64)>;
pub fn complement(v: &[(f64, f64)], from: f64, to: f64) -> Vec<(f64, f64)>;
pub fn root(f: &dyn Fn(f64) -> f64, a: f64, b: f64, tol: f64) -> Option<f64>;

// math.rs: vectors (add sub scale dot cross len unit lerp), matrices (mul point dir inverse corners row), quaternions
pub fn noise(c: f64) -> f64;                       // the rounding allowance of section 3
pub struct Pose { pub t: V3, pub q: Quat, pub s: V3 }
impl Pose { fn split(m: &Mat4) -> Option<Pose>;    // None with shear or a flat axis
            fn of_camera(c: &Camera) -> Option<Pose>; fn matrix(&self) -> Mat4; fn apply(&self, p: V3) -> V3; }
pub struct Path { /* .. */ }                       // the path of section 3 between two poses
impl Path { fn new(a: Pose, b: Pose, h: f64) -> Path; fn at(&self, u: f64) -> Pose;
            fn v(&self) -> f64; fn w(&self) -> f64; fn e(&self) -> f64; fn point_speed(&self, r: f64) -> f64; }
pub fn box_distance(p: V3, half: V3) -> f64;       // signed, slope 1
pub struct Plane { pub n: V3, pub d: f64 }         // n . p + d >= 0 is the inner side
pub struct Projector { /* .. */ }
impl Projector { fn new(c: &Camera, clip_z: ClipZ, size: [f64; 2]) -> Projector; fn clip(&self, p: V3) -> [f64; 4];
                 fn pixel(&self, p: V3) -> Option<[f64; 2]>; fn planes(&self) -> [Plane; 6]; } // left right bottom top near far

// color.rs: WCAG luminance and contrast, compositing, and the same for colours known only as a range
pub fn luminance(c: Rgb) -> f64;  pub fn contrast(a: f64, b: f64) -> f64;  pub fn over(c: Rgb, a: f64, ground: Rgb) -> Rgb;
pub struct Range { pub lo: Rgb, pub hi: Rgb }      // ANY, exact, join, over, luminance
pub fn contrast_range(a: (f64, f64), b: (f64, f64)) -> (f64, f64);
pub fn paint_range(p: Option<&Paint>) -> (Range, (f64, f64));
```

### film.rs, config.rs, registry.rs, report.rs

```rust
pub struct Film { pub header: Header, pub meshes: BTreeMap<String, Mesh>, pub mesh_bounds: BTreeMap<String, [V3; 2]>,
    pub materials: BTreeMap<String, Material>, pub nodes: BTreeMap<String, NodeDef>, pub rigs: BTreeMap<String, Rig>,
    pub grounds: BTreeMap<String, Ground>, pub intent: Intent, pub op_ids: BTreeSet<String>,
    pub samples: Vec<Sample>,                      // complete: delta lines are filled in
    pub lines: Vec<usize> }                        // the 1-based line of each sample
impl Film {
    pub fn read(r: impl BufRead) -> Result<Film, FilmError>;
    pub fn parse(text: &str) -> Result<Film, FilmError>;
    pub fn from_lines(lines: Vec<Line>) -> Result<Film, FilmError>;
    pub fn hold(&self, i: usize) -> (f64, f64);    // how long sample i is on screen
    pub fn cut_after(&self, i: usize) -> bool;
    pub fn target<'a>(&'a self, r: &'a str) -> Result<Target<'a>, String>; // Op, Node, Joint { rig, joint }, Ground
    pub fn add_intent(&mut self, i: &Intent) -> Result<(), String>;        // joins the intent of video2proof.toml
    pub fn bounds(&self, sample: usize, id: &str) -> Option<[V3; 2]>;      // state, else node, else mesh
    pub fn within(&self, id: &str, root: &str) -> bool;
    pub fn family<'a>(&'a self, root: &'a str) -> impl Iterator<Item = &'a str> + 'a;
}
pub fn write_lines(w: &mut dyn Write, lines: &[Line]) -> std::io::Result<()>; // refuses numbers that are not finite

pub struct Config { pub profile: Option<Profile>, pub safe: BTreeMap<String, Rect>, pub ignore: BTreeMap<String, Rect>, pub checks: BTreeMap<String, CheckConfig>,
    pub waive: Vec<Waive>, pub intent: Intent }
impl Config {
    pub fn parse(toml: &str) -> Result<Config, (usize, String)>;
    pub fn validate(&self, all: &Registry) -> Result<(), (usize, String)>;  // unknown check ids and parameters
    pub fn param(&self, check: &str, name: &str) -> Option<f64>;
    pub fn safe_rect(&self, name: &str, header: &Header) -> Option<(Rect, &'static str)>; // video2proof.toml, then profile, then header
}

pub struct Registry { /* .. */ }                   // sorted by id; refuses double ids and laws with an empty part
impl Registry { pub fn new(checks: Vec<Box<dyn Check>>) -> Result<Registry, String>; pub fn checks(&self) -> &[Box<dyn Check>];
    pub fn laws(&self) -> impl Iterator<Item = &'static Law>; pub fn law(&self, id: &str) -> Result<&'static Law, String>;
    pub fn only(self, ids: &[&str]) -> Result<Registry, String>; }

pub fn run(film: &Film, cfg: &Config, checks: &[Box<dyn Check>]) -> Report;
pub fn text(r: &Report, colour: bool) -> String;
pub fn json(r: &Report) -> String;
pub fn sarif(r: &Report, checks: &[Box<dyn Check>], path: &str) -> String;
```

### testkit.rs

- `Rng(seed)` with `unit`, `range`, `below`, `point`.
- `one(check, film, cfg)` runs one check under the rules of the runner and joins the intent of `cfg`.
- `Make::frames(size, fps, duration, |k, t| sample)` and `Make::sparse(size, fps, duration)` build a film through the reader. `at`, `fill`, `words`, `subject`, `node`, `solid_box`, `placed`, `camera` and `cube` make the parts.
- `wave(rate, channels, seconds, |channel, t| value)` makes the sound of a film.
- `scaled(film, k)`, `shifted(film, frames)` and `rated(film, k)` (k times the frame rate) make the films for the properties of every check: another size, a later time and another frame rate give the same verdict.
- `golden(dir, checks)` runs every `tests/golden/ID__NAME.jsonl` and compares the report with `ID__NAME.txt`. `ID__NAME.toml` is its config. `VIDEO2PROOF_BLESS=1 cargo test` writes the reports; read the change before you keep it.

### How to add a check

`text.safe` in `video2proof-2d/src/text.rs` and `cam.solid` in `video2proof-3d/src/camera.rs` are complete examples. Write the law and the check in the file of its group, put it in that file's `checks()`, and add the three tests and a golden film. `lib.rs` need not change. `video2proof-2d/src/track.rs` follows an operation from sample to sample by the partner rule of section 3.

### What the other crates export

```rust
// video2proof-2d and video2proof-3d
pub fn checks() -> Vec<Box<dyn video2proof_core::contract::Check>>;

// video2proof-record
pub struct Options { pub fps: Option<f64>, pub from: Option<f64>, pub to: Option<f64>, pub size: Option<[f64; 2]>, pub camera: Option<String>, pub animation: Option<String> }
/// by extension: gltf, glb, mp4, mov, webm, mkv; a video file is then told by its content. The error text says what to do next.
pub fn record(path: &std::path::Path, o: &Options) -> Result<Vec<video2proof_core::model::Line>, String>;
```

### What the runner enforces

- A `Need` that is not in the film: SKIP with "needs ...". The check is not called.
- A finding above the grade of its law, above the level in the config, or with basis `between` in a sparse film: lowered to INFO.
- `tested` 0 and no finding: SKIP with "nothing to test", never PASS.
- A FAIL whose measured value lies within its own `bound` of the limit, or is not a number: lowered to INFO and reported as UNSURE. A plain fact uses measured 1, limit 0, bound 0.
- `seen` ids are written as references (`op:title`, `node:hero`, `joint:body/foot`); a text without an id is `text:` and its string. Waivers match on them.
- `Need::Safe` is met by the header, a named profile or `[safe]`; `Need::Crop` and `Need::Player` only by `[crop]` and `[player]`.
- A waiver needs a reason. The whole finding must lie within its times (half a frame is forgiven), so a fault that grows comes back. The finding stays in the output, marked, and counted under `waived`. A waiver that matches nothing gives a note.
- A panic inside a check is caught and reported as an internal error, exit code 3.
- Verdict of a check: FAIL, else UNSURE, else INFO, else PASS. The verdict of the film goes the same way: FAIL if any check fails; else UNSURE if any check is UNSURE, because one open question leaves the film open; else PASS if any check came to PASS or INFO; else SKIP, because a film on which nothing was tested has not passed. The counts show the rest. The exit code follows the counts: 1 for a FAIL, and with `--strict` for an UNSURE too.

### Tests every FAIL law must have

In the crate of the check, named after the id with dots as underscores: `good_text_safe`, `bad_text_safe`, `prop_text_safe`. The property test makes random films, decides each with a slow independent method (dense sampling or plain enumeration, not the same helper functions), and compares. Films within the stated bound of the limit are left out and their number is printed. A test in the command line crate reads `checks()` and the sources, and fails the build when a law of grade FAIL has no such three tests. Two more tests there run every registered check: `demo.rs` on the eight demo films (the good ones must stay clean; the bad ones hold a known fault for 33 checks, and a check that exists must find its own), and `broken.rs` on films with odd numbers in them, where no check may panic.

Two further properties apply to every check: scaling the frame and all coordinates by k scales boxes by k and keeps the verdict when limits are shares; shifting all times by d shifts the findings by d.

## 5. Checks in 0.1

The tables give the plan of each check. The page of the check in [checks/](checks/) is what counts when the two differ in detail.

"Settled" text has at least 0.95 of the highest alpha it reaches while it is on screen, and reaches at least 0.1. Text that fades in or out, or is wholly painted over, is not tested. "Stated" means the user wrote the number in `video2proof.toml`. "Choice" marks a limit that is ours and not a standard; it can be changed.

### 2D and pixels (crate `video2proof-2d`)

| id | grade | law | limit and where it comes from | decided by |
|---|---|---|---|---|
| `text.safe` | FAIL | Text that rests and is settled lies inside the declared safe rectangle, and so does, at some time, text that drifts through the picture. | 0.5 px; `hold` 0.3 s; it rests while it moves no further than `drift`, 0.005 of the frame height, within `hold`; text that never rests fails when it stays past one side all its life, for `stay` 1 s or more, and never leaves the frame (choices). Runs only when a safe zone was declared | linear, exact |
| `text.crop` | FAIL | A second crop neither cuts text that rests nor leaves it out. | `tol` 0.001 of the frame height (choice); the crop is the user's | as `text.safe`, once for each crop |
| `text.player` | FAIL | Text that rests is not under what a player draws. | `tol` 0.005 of the frame height (choice); the parts are the user's | as `text.safe`, once for each part |
| `text.overlap` | FAIL | Two different settled texts do not run into each other. | overlap deeper than 0.25 of the smaller font size (choice: tight lines share a few percent, letters collide well before a quarter); `hold` 0.3 s. A faint text, and a big pale one behind a text that reads well, are decoration and not tested | rectangles linear, exact; turned text is UNSURE |
| `text.contrast` | FAIL | Settled text differs from what lies under it by the WCAG ratio. | FAIL under 3.0 on at least 10 percent of the ink box (WCAG 2.2 SC 1.4.3, large text); 3.0 to 4.5 is INFO, or FAIL when the user states `min_ratio`; `hold` 0.3 s. The 10 percent is a choice. Text that looks like decoration, a watermark or a control that is off is INFO. So is, when it can be read for its full reading time (20 characters a second), a text with the colour of its ground (up to 1.05:1 and 8 codes) before and after that, and one that moves or fades in or out and is hard to read for up to a second; a text that was not visible and is readable from one frame to the next is UNSURE | the outlines of the layers cut into rectangles; interval arithmetic on composited colour, at samples |
| `text.hidden` | INFO | Settled text is not partly covered by something painted later. | 5 to 95 percent covered | exact area for rectangles |
| `text.font` | FAIL | Every font family used by a text did load. | fact from the header, which the recorder finds by measuring; not known is UNSURE | record |
| `text.size` | FAIL if stated | Text is at least `min_share` of the frame height tall (font size). | no standard fits all screens: INFO under 0.02 (choice), FAIL only on the user's own number | exact at samples |
| `text.time` | FAIL if stated | Text stays long enough to be read. | INFO over 20 characters a second (a common subtitle ceiling; recheck the source), FAIL only on the user's own number | exact |
| `box.frame` | FAIL | A declared subject is in frame: some of it, or all of it. | 0.5 px | linear, exact |
| `box.size` | FAIL | A declared subject is at least `min_height` of the frame tall. | user | linear, exact |
| `box.hidden` | FAIL | A declared subject shows at least `min_visible` of itself. | user | any outline (holes and round ones too) cut into rectangles that it covers and small ones that it crosses: a range, made finer near the limit |
| `box.opaque` | FAIL | A subject declared `opaque` is not see-through. | alpha under 0.95 for `hold` 0.3 s (choice) | linear, exact |
| `box.apart` | FAIL | A declared pair does not overlap. | `tol`, default 0.5 px | rectangles linear, exact; rings by separating axes for convex shapes, else UNSURE |
| `box.inside` | FAIL | A declared inner box stays in its outer box. | `tol`, default 0.5 px | linear, exact |
| `box.contact` | FAIL | The lower edge of `a` rests on the upper edge of `on`, over it, without sliding. | gap 1 px, slide 1 px (choice), or the user's | linear, exact |
| `frame.still` | INFO | Nothing changes for a long time. | 3 s (choice) | exact on ops |
| `frame.seam` | FAIL if stated | Two backdrops of nearly one colour do not meet in a level line across the upper part of the frame. | a CIE76 step of 3.5 to 11 (Mahy 1994 for 2.3; choice); the default gives INFO, the user's own number FAIL | exact in 40 places over the width |
| `frame.blank` | INFO | No operation is visible. | 0.5 s (choice) | exact at samples |
| `move.jump` | INFO | An operation moves more than a share of the frame in one frame with no cut. | 0.1 of the diagonal (choice) | exact at samples |
| `pixel.flash` | FAIL | No more than three flashes in any one second over more than a quarter of a 10 degree field of view. | WCAG 2.2 SC 2.3.1: two opposite luminance changes of 0.10 or more, darker state under 0.80. The field is 341 x 256 px of a 1024 x 768 screen that the film fills (WCAG, note 1) | enumeration on cell means, at samples |
| `pixel.freeze` | INFO | The picture changes. | luma change under 0.05 levels for 2 s (choice) | at samples |
| `pixel.still` | INFO | The picture as a whole does not stand still. | under 0.2 percent of the tiles, or one tile, change by more than 2 levels against 0.25 s earlier, for 2 s (choice) | at samples |
| `pixel.dull` | INFO | Something happens in the picture. | under 0.4 percent of the tiles, or one tile, change by more than 8 levels against 0.25 s earlier, for 10 s (choice) | at samples |
| `pixel.rest` | INFO | The picture comes to rest somewhere. | a stretch as in `pixel.dull` of 1 s, in a film of 5 s or more (choice) | at samples |
| `pixel.held` | INFO | No picture is held inside an even move. | 1.5 times as long as the pictures around, 0.025 s longer at least, up to 0.3 s (choice) | at samples; not a plain picture, nor a film without a rhythm |
| `pixel.black` | INFO | The picture is not black. | 99 percent at code 0 for 0.5 s (choice) | at samples |
| `pixel.clip` | INFO | Highlights are not burnt out. | 10 percent at code 255 (choice) | at samples |

Notes:

- **Rest.** A text rests at a time that lies in a stretch of `hold` seconds in which some line of its box along each axis (start, middle or end) keeps within `drift`. So text that is typed out from a fixed edge, or that swells about its middle, rests, and a slide, credits and a ticker do not.
- **Overlap.** Two texts with the same string are one text drawn twice (shadow, outline). A text whose string is part of the other one, in the box of the other, is that part drawn again (the spoken word of a caption). Two single letters are neighbours unless the middle of one lies in the box of the other. A text that never gets over an alpha of 0.3 is decoration.
- **Sliding.** A box that changes its width about any of its points has not slid. What is reported is the least movement of any point of the lower edge of `a` against any point of the upper edge of `on`. A pair counts only when no opaque operation painted between them covers their intersection, so a card with text over other text is fine.
- **Contrast.** Split the ink box along the edges of every rectangle under it. In each cell composite bottom to top, with the header background first and later operations over both text and ground. A shape that covers part of a cell, a gradient, a range or an unknown paint gives each channel a range; luminance rises with each channel, so the ratio gets a range too. FAIL when the top of the range is under 3.0, UNSURE when the range spans 3.0. `halo` makes a low result UNSURE: the outline may carry the letters. sRGB branch at 0.04045, contrast (L1 + 0.05) / (L2 + 0.05).
- **Cells and flashes.** The luminance of a cell is a mean. A flash finer than a cell can be missed, a cell counts whole when only a part of it flashes, and red flashes are not tested. The page must say that this is not a medical clearance.
- **Tiles and rest.** `pixel.freeze` takes the mean change of the whole picture, so a small bright thing that moves, or noise, hides a dead picture. The three checks on tiles count tiles instead: 30 over the width, against the picture a quarter of a second earlier. A tile that an `[ignore]` rectangle reaches into is not counted, and the share is still one of the whole picture, so leaving a part out makes no check stricter. A single tile is always let pass: in a wide picture, which has fewer tiles, it would be more than the share.
- `inexact` operations and unknown blend modes lead to UNSURE wherever they touch the answer.

### Sound (crate `video2proof-2d`)

| id | grade | law, in short | limit and source | measured |
|---|---|---|---|---|
| `sound.loud` | FAIL with a target | The film is as loud as it was meant to be. | a named document (`--loudness`) or the user's number; without one SKIP, which tells the number | ITU-R BS.1770-4, within 0.1 LU |
| `sound.peak` | FAIL if stated | The true peak stays under the ceiling. | 0 dBTP gives INFO; a loudness profile or the user's number FAIL | four points for each sample |
| `sound.clip` | FAIL if stated | No flat tops at full scale. | 3 samples on end (choice) | count |
| `sound.start` | FAIL if stated | The sound begins with the film. | 1 s (choice) | steps of 5 ms |
| `sound.gap` | FAIL if stated | No long silence. | 2 s at 50 dB under the film's own level (choice) | steps of 5 ms |
| `sound.stop` | FAIL if stated | No sound breaks off. | 30 dB in 20 ms (choice) | steps of 5 ms |
| `sound.click` | FAIL if stated | No single sample jumps. | 26 dB over the samples around it (choice) | steps of 5 ms; three or more within 2 s are one finding |
| `sound.length` | FAIL if stated | Sound and picture end together. | 0.25 s (choice) | fact of the file |
| `sound.cue` | FAIL | A declared sound comes with its picture. | 40 ms before, 60 ms after (EBU R37-2007) | steps of 5 ms; UNSURE when another sound covers it |

The recorder writes levels and not samples, on a clock of 5 ms and 100 ms that does not know the frame rate. The film's own level is the mean power of the steps over -70 dBFS that are no more than 10 dB under the mean of those; every limit on a level is counted from it, but for loudness, true peak and clipping, which are about full scale.

### 3D (crate `video2proof-3d`)

| id | grade | law | limit and where it comes from | decided by |
|---|---|---|---|---|
| `cam.near` | FAIL for subjects, INFO for other nodes | The near plane does not cut the surface of a subject inside the picture. | the cut is at least 1 percent of the frame height long (choice) | triangle against near rectangle, at samples; true mesh only |
| `cam.solid` | FAIL | The camera is never inside a solid, and does not pass through one between two frames. | depth over 0; physical fact | certified solver on the signed distance |
| `cam.roll` | FAIL | The camera stays level within `max_roll_deg`. | user; angle between the camera's right axis and the horizontal | exact at samples; UNSURE within 10 degrees of straight up or down |
| `view.frame` | FAIL | A declared subject is in frame: some of it, or all of it. | 0; `margin` as a share if stated | `any`: its box lies wholly outside one frustum side, which proves it unseen. `whole`: a mesh vertex lies outside; with a box only, UNSURE |
| `view.size` | FAIL | A declared subject is at least `min_height` of the frame tall. | user | box corners give an upper bound; FAIL when even that is too small |
| `view.hidden` | FAIL | At least `min_visible` of the subject's silhouette in frame is not behind an opaque surface. | user | depth raster with a range, refined to 2048 cells wide; FAIL when the top of the range is too small |
| `touch.gap` | FAIL | A declared contact neither floats nor sinks. | 0.02 m (choice), or `gap` | linear for a ground plane; certified for a solid; a mesh that is flat or a box is measured like one |
| `touch.slide` | FAIL | A declared contact does not slide from where it landed, in the space of what it stands on. | 0.02 m (choice), or `slide` | at samples |
| `solid.overlap` | FAIL | Two solids do not enter each other. | 0.005 m (choice). Pairs in one family tree are skipped | separating axes for turned boxes, at samples |
| `rig.length` | FAIL | Bones of a rig declared `rigid` keep their rest length, up to the scale of the root. | 1 percent (choice) | exact at samples |
| `rig.side` | FAIL | Every joint of a rig declared `rigid` sits on the side of its parent where the rest pose has it, and is not mirrored. | fact | exact at samples |
| `rig.limit` | FAIL | A joint stays inside its declared limit. | user; 0.1 degree of slack | twist and swing of the rotation from rest, at samples |
| `rig.snap` | INFO | No joint turns away for one single pose and comes back. | 15 degrees, and 6 times what is usual within 0.5 s (choices) | the pose is taken out, and the rest must be even to a quarter; no rate is assumed |
| `rig.through` | INFO | The line of an upper arm, a forearm, a thigh or a shin does not lie in a solid. | 0.1 of the bone (choice) | the shortest way out, by separating axes, at samples; what is carried, and what holds most of the body, is left out |
| `human.joint` | INFO | Knees and elbows of a person do not bend too far, nor a knee the wrong way. | 165 degrees, 15 past straight (CDC joint study, plus 10 to 12, a choice) | places of the joints only; the wrong way needs two witnesses, the toes and the pelvis |
| `human.slide` | INFO | While a person stands or walks, one foot holds. | 0.06 of a leg over 0.15 s (choice) | running, sitting and lying are UNSURE; climbing is not told apart |
| `depth.fight` | FAIL | Two surfaces that look different do not share one depth step where both are seen (two of one look give UNSURE). | a step is z^2 (far - near) / (near far 2^bits); needs `depth_bits`; seen area at least 16 px^2 (choice); no `depth_offset` | plane distance over the clipped overlap of triangle pairs, at samples |
| `texture.missing` | FAIL | Every texture of a visible material did load. | fact | record |
| `light.none` | FAIL | A visible lit material has light. | `hold` 1 s, and any length when the film is never lit (choice); no light with intensity over 0 and nothing emissive in the scene: the surface is black by the rendering equation. A dark start before a light comes on is INFO | at samples, when `lights` is recorded |
| `lens.focus` | FAIL | A subject declared `sharp` is in focus. | blur circle over 1/1500 of the frame diagonal (Carl Zeiss, Camera Lens News 1, 1997) | thin lens; FAIL when the best depth of its box is still too blurred |
| `line.cross` | FAIL | A cut keeps the camera on its side of the declared line of action. | within 10 degrees of the line counts as neutral and passes | sign of a triple product, before and after each cut |
| `spin.alias` | FAIL | A declared spin does not look still or backwards. | half a repeat a frame (sampling theorem): 2 fold turns / fps under 1 | arithmetic |
| `move.pop` | INFO | A node does not jump with no cut. | moves more than its own size and 0.1 of the frame diagonal in one frame (choice) | at samples |
| `cam.jerk` | INFO | Camera movement is smooth. | reports the three largest jumps in acceleration; no law fixes a limit | third differences |

Notes:

- **Meshes.** `error` over 0, or `deformed`, means the mesh cannot prove a fault that needs the exact surface. Bounds always contain the node, so they prove absence ("out of frame", "too small") and never presence.
- **Hidden.** First every thing is left out that a plane keeps apart from all lines of sight to the subject, such as the floor it stands on; this settles most frames without a raster, and a test compares it with the raster. Then: a cell is undecided when a silhouette or border edge of the subject or an occluder passes through it, or when the depth ranges of subject and occluder meet in it. The faces that look toward the camera and those that look away are two surfaces, or a closed thing would never hide what lies between them. The range is (visible without the undecided cells, visible with them) over the silhouette. Occluders are opaque true meshes and solid boxes with depth test and depth write, and without holes. Leaving a doubtful occluder out can only raise visibility, so FAIL stays right, but a pass is then UNSURE. A subject known by its box only can FAIL only when the whole box is hidden, and passes only when no part of it is.
- **Behind the camera.** Test against planes in clip or camera space before any division by w.
- **Units.** Metre limits are divided by `metres_per_unit`.

## 6. video2proof.toml and profiles

Looked for beside the film, then in the folders above it up to the first one that holds `.git`; or given with `--config`. When no folder above holds `.git`, only the folder of the film is searched, so a stray file far above it cannot change a verdict. A film from stdin has a config only with `--config`. The text report names the file it used, on stderr.

```toml
profile = "vertical"
loudness = "ebu-r128"             # what a published document asks for; the user names it, nothing is guessed

[safe]
text = [0.08, 0.14, 0.84, 0.51]   # x, y, width, height as shares; wins over the profile

[ignore]
captions = [0, 0.9, 1, 0.1]       # x, y, width, height as shares, under any name; pixel.still, pixel.dull and pixel.rest leave it out

[crop]
feed = "4:5"                      # a part of the frame that is shown on its own: a ratio, cut from the middle, or a rectangle in shares

[player]
buttons = [0.86, 0.5, 0.14, 0.4]  # what a player draws over the picture, in shares, under any name

[check."text.contrast"]
min_ratio = 4.5                   # a stated number may turn INFO into FAIL
hold = 0.5

[check."cam.jerk"]
off = true

[check."box.contact"]
level = "info"                    # can lower a grade, never raise it

[[subject]]
of = "node:hero"
frame = "whole"
min_height = 0.2

[[waive]]
check = "text.overlap"
of = "op:title"
from = 2.0
to = 2.6
reason = "the words merge on purpose"
```

The other intent lists are `[[contact]]`, `[[apart]]`, `[[inside]]`, `[[axis]]`, `[[spin]]`, `[[dark]]`, `[[cue]]`, `[[human]]` and `[level]`. The parser reads this subset: tables, arrays of tables, quoted keys, basic strings, numbers, booleans, one-line arrays, comments. An unknown key or check id is an error with its line, because a misspelt limit must not be ignored.

| profile | ratio | text safe rectangle, in shares | from |
|---|---|---|---|
| `vertical` | 9:16 | 0.06, 0.14, 0.88, 0.51 | our choice, to stay clear of the buttons of full-screen vertical feeds: top 14, bottom 35, sides 6 percent |
| `square` | 1:1 | 0.05, 0.05, 0.90, 0.90 | the 5 percent margin of the wide profile, applied to a square (choice) |
| `wide` | 16:9 | 0.05, 0.05, 0.90, 0.90 | our choice: 5 percent on each side |

These rectangles are our choices, not a standard and not the word of any platform. Platforms change their layout, so give your own rectangle with `[safe]` when you know it. A profile sets the safe rectangle only. If the ratio of the film differs by over 1 percent, video2proof says so and goes on. `[safe]` wins over the profile the user named, and that profile over the header. Without `--profile`, a config, or `safe` in the header, `text.safe` is SKIP: video2proof does not guess where a film will be shown.

| loudness | target | limits | true peak | from |
|---|---|---|---|---|
| `ebu-r128` | -23 LUFS | -24 to -22, the widest tolerance that it allows (where the target cannot be met in practice) | -1 dBTP | EBU R 128-2023, items h and m |
| `aes-td1008` | -18 LUFS | at most -16 | -1 dBTP | AES TD1008 (2021), table 1, assorted content; no lower limit is given |
| `apple-podcasts` | -16 LUFS | -17 to -15 | -1 dBTP | Apple Podcasts for Creators, audio requirements |
| `spotify` | -14 LUFS | none given, so only the distance is told | -1 dBTP | Spotify for Artists, loudness normalization |

A profile of loudness holds only what its document says. Services that publish no number for uploaded films have none here; `[check."sound.loud"] target = -16` states any other.

## 7. Command line

```text
video2proof check FILE        a film, or - for stdin; .glb .gltf .mp4 .mov .webm .mkv are recorded first, in memory
  --profile NAME           vertical, square or wide
  --loudness NAME          ebu-r128, aes-td1008, apple-podcasts or spotify
  --config PATH
  --only ID[,ID]           run these checks only
  --animation NAME         of a glTF: play this one only
  --format text|json|sarif default text; colour only on a terminal, and never with NO_COLOR
  --output PATH            write the report there
  --strict                 UNSURE also gives exit code 1
video2proof explain ID        law, limits and their source, proof, blind spots, how to fix
video2proof explain --all     every check in one table; --format json for tools
video2proof record FILE -o OUT.jsonl [--fps N] [--from S] [--to S] [--size WxH] [--camera NAME] [--animation NAME]
video2proof demo [2d|3d|sound|person] check a built-in film with known faults; --write DIR saves the films
video2proof --version | --help
```

| exit code | meaning |
|---|---|
| 0 | no FAIL |
| 1 | at least one FAIL, or UNSURE with `--strict` |
| 2 | wrong use, or a file that cannot be read; the message names the line and the repair |
| 3 | an error inside video2proof |

`demo` returns 0, since its faults are expected.

**Text.** One block per finding, FAIL first: level, id, seconds, line of the film; the message with the numbers; the fix. The last line has the counts, SKIP and UNSURE included.

```text
FAIL  text.overlap  1.200-2.400 s  line 14
      "Leaves at nine" and "Platform 4" overlap by 41 px, box 90,322 610x41 (limit 24 px)
      fix: move one of them, or end the first before the second appears
```

**JSON.** The `Report` of section 4. `file` is the path as given, relative to the working folder; a path outside it is cut to the file name. A check that broke has an `error`. `format` is 1 and follows the same promise as the film format. Order is stable: checks by id, findings by time. The same film and config give the same bytes; there is no clock and no path of the machine in it.

**SARIF 2.1.0.** One rule per law. FAIL is level `error`. INFO is kind `informational` and UNSURE is kind `open`, both with level `none`. The location is the film file and the line of the sample; seconds, boxes and ids are in `properties`.

## 8. Recorders

| recorder | file | records | does not |
|---|---|---|---|
| film writer | `recorders/js/film.mjs`, `recorders/python/film.py` | small helpers to write a film by hand | |
| canvas 2D | `recorders/js/canvas2d.mjs` | wraps a 2D context; tracks transform, clip, alpha, paint and `Path2D`; measures whether a font is there; `tag(id)` names what is drawn next | read pixels, but for `putImageData`. Filters and most path clips are marked `inexact`, and what it does not know is written as unknown. Images have unknown colour |
| three.js | `recorders/js/three.mjs` | camera, nodes, bounds, meshes up to a budget, materials, textures, lights, skeletons; duck-typed, so it imports nothing and runs in Node without a GPU | shader effects (a material with its own shader is marked `inexact`), post-processing, instancing beyond bounds |
| glTF, GLB | `video2proof-record`, Rust | animation (step, linear, cubic spline; all together or one by name), cameras, skins, bounds of skinned vertices, punctual lights, embedded or side-by-side buffers | Draco or meshopt geometry (falls back to accessor bounds), morph targets beyond bounds |
| Blender | `recorders/blender/record.py` | evaluated scene per frame: camera with depth of field, objects, meshes up to a budget, armatures with limits, materials, lights | shader nodes beyond "lit, emissive, textured", volumes |
| video | `video2proof-record`, runs `ffmpeg` | the pixel grid and the tiles of every decoded picture, at the time the file gives it, native frame rate; read while `ffmpeg` decodes, from its luma and colour planes. A gap is one held picture with its length (`frames`). A second `ffmpeg` decodes the first sound track at its own rate as floating point numbers, and its levels become the line `sound` | anything but the `pixel.*` and `sound.*` checks, containers other than MP4, MOV, WebM and Matroska, videos over 24 h, 200,000 pictures or 36 million pixels a picture. Needs `ffmpeg` 5.1 or newer; the error says so |

All recorders write `frames` sampling at the frame rate of the video. When something cannot be written exactly, they mark it. `source` is a file name without its folder. The recorder reads side files only next to the glTF, never through a path that leaves its folder. `ffmpeg` gets its arguments as a list, never through a shell, with `-nostdin`, and only after video2proof has read the first bytes itself: it names the one container that it saw, allows no other and no address, and follows no reference to another file ([SECURITY.md](../SECURITY.md)).

A page or script made by an agent should expose `seek(t)` that draws the frame at t from t alone. The recorder calls it for k / fps.

## 9. Files

```text
video2proof/
  Cargo.toml                      workspace: resolver 2, members crates/*
  crates/
    core/src/                     model contract solve math color sound film fast config registry report testkit
    2d/src/                       text legible boxes frame pixels calm held sound, and geom shape sweep ground track rig
    3d/src/                       camera view touch rig human surface, and geom raster scene
    record/src/                   gltf video picture sound container
    2d/tests, 3d/tests            golden/ID__NAME.jsonl .txt .toml
    cli/src/                      main args explain demo
    cli/demo/                     good-2d bad-2d good-3d bad-3d good-sound bad-sound (.jsonl), made by make.mjs;
                                  good-person bad-person, made by 3d/tests/golden/make.mjs
    cli/tests/                    grades demo broken cli docs regression stop
  regression/                     films of the kinds that people make, good and with a planted fault: scenes2d scenes3d make
                                  (.mjs), films/2d and films/3d, and expected.txt
  recorders/                      js, python, blender
  examples/                       a canvas script and a canvas page, a three.js scene, a small glTF, the eight demo films
  docs/                           DESIGN FORMAT CHECKS INSPIRATION WRITING_A_CHECK, a page for each check in checks/
```

The folder of a crate is its name without `video2proof-`; the program is in `cli`. The path dependencies carry a version (`{ package = "video2proof-core", path = "crates/core", version = "0.1.0" }`), which a registry needs. `docs/CHECKS.md` and the pages of the checks are made from the program, so that they cannot disagree.

## 10. Left out of 0.1

| left out | why |
|---|---|
| lip sync, captions against speech, what is said or played | needs recognition, which guesses |
| a score for beauty or quality | taste. Weights learned on one body of work say little about another |
| "too plain", "too little detail", flat areas, colour seams found from pixels | in our trials 6 to 10 of 20 such findings were right. Not good enough. `frame.seam` reads one kind of seam from the operations: a level line between two backdrops |
| finding people, faces, hands, or the main subject by itself | a guess. Subjects are declared |
| headroom, thirds, good composition | conventions that good films break |
| natural hands and thumbs | joint angles alone do not decide it. Declared limits are checked |
| solids that are not boxes, and concave shapes | need their own proof; boxes first |
| shadow direction, exposure, texture stretch, level-of-detail pops | need inputs that recorders do not give reliably yet |
| motion blur, rolling shutter | a frame is one instant in version 1 |
| reading text or geometry back out of a finished video | needs recognition, which guesses |
| red flashes | need colour per cell; later |
| a recorder that drives a browser | needs a browser on the machine; the canvas recorder runs in the user's own page (only its test drives one) |
| plug-ins loaded at run time | the `Check` trait is public, so a Rust program can add its own checks today |

## 11. Before a public release

Open. Nobody can settle these from inside the code:

- Turn on private vulnerability reporting in the public repository; [SECURITY.md](../SECURITY.md) sends people there.
- Leave `.work/` out: it holds working notes. `.gitignore` lists it.

Settled before the first release:

- The name `video2proof` was free on crates.io, npm and PyPI. In the code it stands in one macro (`name!` in crates/core/src/lib.rs), in `NAME` of the two film writers under recorders/, and in the Cargo.toml files; the crates know each other as film-core, film-2d, film-3d and film-record, and the film header says `format`, not the name. Look again on the day of the release.
- The licences in INSPIRATION.md were read at their source, except that of Unreal Engine, as its row says.
- The limits that name a standard were compared with its text. WCAG 2.2, SC 1.4.3 (4.5, 3, contrast ratio, relative luminance with the branch at 0.04045, large text) agrees with the code. SC 2.3.1 agrees in the change (0.10), the darker state (0.80) and the count (more than three in a second), and did not agree in the area: the code took a quarter of the frame, WCAG takes a quarter of any 10 degree field of view, and exactly a quarter passes. The code follows WCAG now. The blur circle of `lens.focus` (1/1500 of the diagonal) stands in Camera Lens News 1 by Carl Zeiss. The safe rectangles and the reading speed name no source: they are our choices.
- The canvas and three.js recorders were run in a real browser (Microsoft Edge 159, software GL): `recorders/js/test/browser.test.mjs`.
- The regression set holds 166 films, 121 good and 45 with a planted fault. No good one fails, ten are UNSURE for a reason that is true, and each planted fault is named: `crates/cli/tests/regression.rs`.
- The Blender recorder was run in Blender 5.2.2 LTS and its boxes compared with rendered pixels: `recorders/blender/test/test_real_blender.py`.
- Rust 1.92 is declared because it is the oldest version that was tested.
