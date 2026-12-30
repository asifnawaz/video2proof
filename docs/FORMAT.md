# video2proof film, version 1

A video2proof film is a text file that says what a video draws, and when. video2proof reads it and checks it. Any program in any language can write one.

- JSON Lines: one JSON object per line, UTF-8, extension `.jsonl`.
- Every line has a `type`. The first line is the header and the last is `end`.
- A film may hold 2D draw operations, a 3D scene, decoded pixels, or any mix.
- Any frame size and any ratio.
- The Rust types in the appendix are the normative definition. The text explains them.

## 1. The smallest film

```json
{"type":"header","format":1,"size":[1080,1920],"fps":30,"duration":2,"sampling":"sparse","safe":{"text":[64,268,952,980]},"fonts":[{"family":"Inter","loaded":true}],"background":[255,255,255,1]}
{"type":"intent","subjects":[{"of":"op:car","frame":"whole"}],"apart":[{"a":"op:car","b":"op:tree"}]}
{"type":"sample","t":0,"ops":[{"kind":"fill","box":[0,0,1080,1920],"paint":[20,30,60,1]},{"id":"car","kind":"fill","box":[100,1100,300,160],"paint":[230,80,60,1]},{"id":"tree","kind":"fill","box":[700,900,120,360],"paint":[40,140,80,1]},{"id":"title","kind":"text","box":[90,300,700,84],"paint":[255,255,255,1],"text":{"string":"Leaves at nine","px":96,"family":"Inter"}}]}
{"type":"sample","t":1,"ops":[{"kind":"fill","box":[0,0,1080,1920],"paint":[20,30,60,1]},{"id":"car","kind":"fill","box":[340,1100,300,160],"paint":[230,80,60,1]},{"id":"tree","kind":"fill","box":[700,900,120,360],"paint":[40,140,80,1]},{"id":"title","kind":"text","box":[90,300,700,84],"paint":[255,255,255,1],"text":{"string":"Leaves at nine","px":96,"family":"Inter"}}]}
{"type":"end","samples":2}
```

A car drives toward a tree. In this film they never touch, so the `apart` rule holds.

## 2. Lines, in order

| type | count | holds |
|---|---|---|
| `header` | 1, first | size, fps, duration, sampling, safe zones, fonts, units |
| `mesh` `material` `node` `rig` `ground` | any | things that do not change |
| `intent` | any, joined together | what the author promises: subjects, contacts, line of action |
| `sound` | 0 or 1 | what was measured in the sound of a video (section 9) |
| `sample` | 1 or more | the state at one time |
| `end` | 1, last | the number of samples, so a cut-off file is noticed |

Definition, intent and sound lines come before the first sample. An unknown field is an error that names the field, because a misspelt field would otherwise pass in silence. Put your own data in `ext`, which no check reads; most lines have it. (One exception: `recorder_notes` in the header of a film whose `recorder` starts with `video2proof` are repeated in the report. They change no verdict.)

## 3. Header

| field | meaning | default |
|---|---|---|
| `format` | version of the format, 1 | required |
| `size` | width and height in pixels | required |
| `fps` | frames per second of the finished video | required |
| `duration` | seconds | required |
| `sampling` | `frames`: one sample for every frame, at `t = k / fps`. `sparse`: fewer | required |
| `delta` | true: a node, rig, light list or camera that a sample leaves out keeps its last state | false |
| `cuts` | times of hard cuts, in seconds. A new camera `id` is also a cut | none |
| `safe` | named rectangles in pixels. `text` is used by the text check | none |
| `fonts` | `family` and `loaded`: true when it was there, false when another font stood in for it. Leave `loaded` out when nobody can say | none |
| `background` | colour behind all operations | unknown |
| `metres_per_unit` | scale of the 3D world | 1 |
| `up` | up direction of the 3D world | `[0,1,0]` |
| `clip_z` | depth range of `proj`: `neg_one_one` (OpenGL, three.js), `zero_one`, `reversed` | needed with a camera |
| `depth_bits` | bits of an integer depth buffer; leave out for float depth | none |
| `recorder`, `source` | who wrote the film, and from what file name (no folder) | none |

**Prefer `frames`.** A video shows only its frames, so a film with one sample per frame has nothing hidden between samples. With `sparse` sampling video2proof assumes straight movement between samples, and a fault seen only between two samples is reported as INFO.

## 4. 2D: `ops`

`ops` is the full list of draw operations of the frame, back to front, after every transform, in frame pixels. The origin is top left and y points down. It is always complete, also with `delta`.

| field | meaning |
|---|---|
| `id` | name of the thing, the same in every sample. One id may own several operations. Name what your intent mentions |
| `kind` | `fill`, `stroke`, `text`, `image` |
| `box` | `[x, y, w, h]`. For text, the ink bounds, not the line box. Turned text also gives its four corners in `rings` |
| `rings` | flattened outline, a list of closed rings (a stroke: open lines). Also for an image, or for a fill that was cut by a round clip. Without it the box is the shape. Flatten to 0.25 px or better |
| `evenodd` | fill rule; default nonzero |
| `width` | stroke width in pixels. On a text: its letters are drawn as outlines of this width |
| `paint` | `[r,g,b,a]` with rgb 0 to 255 in sRGB and a 0 to 1; or `{"linear":[x0,y0,x1,y1],"stops":[[0,[r,g,b,a]],[1,[r,g,b,a]]]}`; or `{"range":[[r,g,b,a],[r,g,b,a]]}` when every pixel lies between two colours |
| `alpha` | all group and global alpha multiplied; the alpha of `paint` comes on top |
| `blend` | absent or `normal`; other modes make the colour unknown |
| `clip` | clip rectangle in pixels |
| `inexact` | true when a filter, a shadow or something else could not be written down: the thing may lie anywhere near its box, or a part of it may be missing. It never proves a fault |
| `text` | `string`, `px` (font size on screen), `family`, `weight`, `halo` (it has an outline, shadow or glow) |

**Say unknown when it is unknown.** No `paint` means the colour is not known. A check that needs it answers UNSURE. A guessed value would turn into a false PASS or FAIL.

## 5. 3D

### Conventions

Same as glTF and three.js: right-handed, column vectors, matrices as 16 numbers column by column, so the translation is numbers 13, 14 and 15. The camera looks along its own -Z with +Y up. From numpy or Blender, transpose before you flatten.

```json
{"type":"header","format":1,"size":[1920,1080],"fps":24,"duration":1,"sampling":"frames","delta":true,"clip_z":"neg_one_one","depth_bits":24}
{"type":"material","id":"clay","lit":true,"color":[200,120,90,1]}
{"type":"mesh","id":"cube","positions":[[-1,-1,-1],[1,-1,-1],[1,1,-1],[-1,1,-1],[-1,-1,1],[1,-1,1],[1,1,1],[-1,1,1]],"triangles":[[0,2,1],[0,3,2],[4,5,6],[4,6,7],[0,1,5],[0,5,4],[3,7,6],[3,6,2],[0,4,7],[0,7,3],[1,2,6],[1,6,5]]}
{"type":"node","id":"hero","bounds":[[-1,-1,-1],[1,1,1]],"mesh":"cube","material":"clay"}
{"type":"ground","id":"floor","point":[0,-1,0],"normal":[0,1,0]}
{"type":"rig","id":"body","rigid":true,"joints":[{"name":"hip","rest":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1]},{"name":"foot","parent":0,"rest":[1,0,0,0,0,1,0,0,0,0,1,0,0,-1,0,1],"limit":{"axis":[1,0,0],"twist_deg":[0,140],"swing_deg":5}}]}
{"type":"intent","subjects":[{"of":"node:hero","frame":"whole","min_height":0.2,"min_visible":0.6}],"contacts":[{"a":"joint:body/foot","on":"ground:floor","from":0,"to":1}],"level":{"max_roll_deg":1}}
{"type":"sample","t":0,"camera":{"id":"main","view":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,-8,1],"proj":[1.3580,0,0,0,0,2.4142,0,0,0,0,-1.0020,-1,0,0,-0.2002,0],"near":0.1,"far":100},"nodes":{"hero":{"world":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1]}},"rigs":{"body":[[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1],[1,0,0,0,0,1,0,0,0,0,1,0,0,-1,0,1]]},"lights":[{"id":"sun","kind":"directional","intensity":3}]}
{"type":"end","samples":1}
```

(One frame is shown. A real film with `sampling` `frames` holds all 24.)

### Definitions

- **`node`**: `id`, `parent` (groups, and pairs that belong together), `bounds` (local min and max; must contain all that is drawn), `mesh`, `material`, `solid`. With `"solid":"box"` the bounds are a filled box that no camera and no other solid may enter. Do not mark a room or a hollow thing as solid.
- **`mesh`**: `positions`, `triangles` (counter-clockwise from outside), `error`: the largest distance to the surface that is really drawn. 0 for the true mesh. A simplified mesh must say its error, and is then not used to prove a fault that needs the exact surface.
- **`material`**: `lit` (needs light to be seen), `color` (sRGB like `paint`; without it two materials may look the same, and `depth.fight` says UNSURE), `emissive`, `transparent`, `double_sided`, `depth_offset` (polygon offset is on), `textures` with `slot`, `name`, `loaded`. And what makes a surface less than plain, all optional: `depth_test` false (it shows through what is in front), `depth_write` false (what is drawn later shows through it), `holes` (an alpha test, dithered alpha, a clipping plane or a stencil may leave parts out), `own_light` (a baked light map or an environment map on the material itself), `inexact` (a shader of the user's own: shape, holes and light may differ from the film). Such a surface hides nothing for certain, so the checks answer UNSURE where it matters. Leave them out only when you know that they do not apply.
- **`rig`**: `joints` with `name`, `parent` (index of an earlier joint), `rest` (matrix in the parent joint) and an optional `limit`. `rigid: true` promises that bones do not change length. A limit reads: the rotation away from rest, split into a twist about `axis` and a swing off it, keeps the twist in `twist_deg` and the swing at or under `swing_deg`.
- **`ground`**: a plane through `point` with `normal`.

### State in a sample

- **`camera`**: `id`, `view` (world to camera, rotation and translation only), `proj`, `near`, `far`, and `lens` for depth of field: `focus` in units, `focal_mm`, `f_number`, `sensor_height_mm`.
- **`nodes`**: id to `world` matrix, `visible`, `opacity`, `bounds` (replaces the fixed bounds) and `deformed` (skinning or morphing changed the mesh). A node without `bounds` gets those of its mesh, unless it is deformed. A node that is not listed is not drawn, unless `delta` is on.
- **`rigs`**: id to the world matrix of every joint, in the order of the rig line.
- **`lights`**: `id`, `kind`, `intensity`, `color`, `world`, `range`. An environment map is a light of kind `environment`. An empty list says there is no light; leaving `lights` out says it is unknown.

## 6. Intent

video2proof does not guess what matters in your picture. Say it, and it becomes checkable. A reference is `op:ID`, `node:ID`, `joint:RIG/NAME` or `ground:ID`. A node reference includes its descendants, so a group can be a subject. An op reference covers all operations with that id.

| list | promise |
|---|---|
| `subjects` | `of`, `from`, `to`, and any of: `frame` (`any`: part of it is in frame; `whole`: all of it), `min_height` (share of the frame height), `min_visible` (share not hidden), `sharp` (in focus), `opaque` (not see-through) |
| `contacts` | `a` touches `on` from `from` to `to` without sliding. `offset` is the height of the reference point over the sole. `gap` and `slide` replace the default limits, in units (pixels for ops) |
| `apart` | `a` and `b` never overlap |
| `inside` | `a` stays inside `b`, for example a label in its card |
| `axes` | the line of action from `a` to `b`, from `from` to `to` (both are required); cuts in that time keep the camera on one side, except the cuts in `crosses` |
| `level` | `max_roll_deg` of the camera |
| `spins` | `of` looks the same after 1/`fold` of a turn and turns at `turns_per_second` |
| `dark` | from `from` to `to` the scene is meant to have no light |
| `cues` | something is seen at `at`, and its sound begins with it. `name` is for the report; `early` and `late` replace the limits of the check, in seconds |
| `humans` | `rig` has the body of a person. Its joints are found by their names, as Mixamo, VRM, Rigify, Unreal, 3ds Max Biped and others give them. One that is not found can be named: `hips`, `chest`, and with `left_` or `right_` before it `upper_arm`, `lower_arm`, `hand`, `upper_leg`, `lower_leg`, `foot`, `toes`. `floor` is the height of the level ground under it; without it the only ground of the film counts, and without that the lowest level of the feet |

The same lists can be written in `video2proof.toml`, so a film from a recorder needs no edit.

## 7. What the reader refuses

Each refusal gives the line number and says what to change. The exit code is 2.

1. The first line is not a header, the version is not 1, or `end` is missing or has the wrong count.
2. An unknown field, a missing field, a number that is not finite, or a size, fps or duration that is not above 0.
3. Sample times that do not rise, or lie outside 0 to `duration`.
4. `sampling` is `frames` and a frame is missing, or a time is more than a hundredth of a frame from `k / fps`.
5. A reference, mesh, material, parent or rig that does not exist, or a loop of parents.
6. A matrix with a non-zero 4th, 8th or 12th number: it is written row by row. A matrix whose 16th number is not 1. A `view` that is not a pure rotation and translation, within 1e-4.
7. `near` differs from the near plane inside `proj` by more than 1 percent. This catches a wrong `clip_z`. A `proj` that flips the picture (number 6 below 0, as in Vulkan) or looks along +Z.
8. A solid box with no thickness, a triangle index outside its mesh, an `up` or `normal` of length 0.
9. The `lum` list is not `cols * rows` long.
10. A line over 256 MiB.
11. A mesh that sticks out of the `bounds` of its node by more than its `error` (and a rounding of 1e-4 of the size). Checks prove absence from bounds, so bounds must hold.
12. A number outside its range: an alpha, opacity or share not from 0 to 1, a colour code not from 0 to 255, a box with a size below 0, a `far` not above `near`.
13. A `sound` whose lists do not fit its `duration`, or with a level outside -12000 to 12000; a second `sound`. An operation of kind `text` without `text`; a gradient without stops, or with stops out of order; two definitions of one kind with the same id.
14. A promise that no check of this version tests, because it would pass in silence: `apart` and `inside` take operations only, `sharp` takes nodes only, `opaque` takes operations only, a `contact` cannot join 2D and 3D, and `level` can be stated once.

With `frames` sampling a film has `duration * fps` frames, rounded up; the last one may be shown for less than a full step. Blank lines and a byte order mark are allowed.

video2proof opens no file or address named inside a film.

## 8. Pixels

A plain video has no operations and no scene. The video recorder writes, for each decoded frame, a coarse grid of mean relative luminance (0 to 1, WCAG definition), the shares of pixels at code 255 and at code 0, and the mean luma change from the frame before.

```json
{"type":"header","format":1,"size":[1920,1080],"fps":25,"duration":0.04,"sampling":"frames","source":"clip.mp4"}
{"type":"sample","t":0,"pixels":{"cols":2,"rows":2,"lum":[0.1,0.1,0.2,0.9],"white":0.01,"black":0}}
{"type":"end","samples":1}
```

`tiles` is a finer grid for the checks that ask how much of the picture moves: the mean 8-bit luma of tiles that are close to square, in tenths of a level (0 to 2550), row by row. The video recorder writes 30 of them over the width. It is optional. Two tiles, at 24.5 and at 255: `"tiles":{"cols":2,"rows":1,"luma":[245,2550]}`.

A picture that stands for a long time is written once. `frames` says for how many frames it stands, and the next sample comes that many frames later. Without it a picture stands for one frame. It needs `sampling` `frames`, a value of 1 or more, and a film that holds nothing but pixels. Here the first picture stands for 249 frames:

```json
{"type":"header","format":1,"size":[1920,1080],"fps":25,"duration":10,"sampling":"frames","source":"gap.mp4"}
{"type":"sample","t":0,"pixels":{"cols":2,"rows":2,"lum":[0.1,0.1,0.2,0.9],"white":0.01,"black":0,"frames":249}}
{"type":"sample","t":9.96,"pixels":{"cols":2,"rows":2,"lum":[0.3,0.1,0.2,0.9],"white":0.01,"black":0,"diff":12.5}}
{"type":"end","samples":2}
```

## 9. Sound

The video recorder also measures the sound of the file and writes it as one line. It holds levels, not samples, and it has a clock of its own that does not follow the frame rate: step k begins k steps after `start`. All levels are whole hundredths of a decibel, and -12000 stands for silence.

| field | meaning | default |
|---|---|---|
| `rate`, `channels` | samples a second, and how many channels | required |
| `start` | the time of the first sample in seconds of the film; below 0 when it comes before the first picture | 0 |
| `duration` | seconds of sound | required |
| `level` | every 5 ms: the mean power of all channels in dBFS, without a constant offset | required |
| `edge` | every 5 ms: how far one sample stood out of the line between its two neighbours, at most, in dB of full scale | required |
| `loud` | every 100 ms: the power after the two filters of ITU-R BS.1770-4 and with its weights for the channels, in LUFS. Left out when the order of the channels is unknown | none |
| `peak` | every 100 ms: the true peak in dBTP, from four points for each sample | required |
| `full` | `[step, samples]`: the longest run of two samples or more at or over full scale that begins in that step of 100 ms | none |
| `begun`, `goes_on` | true when this is a part of a longer sound (`--from`, `--to`), which had begun before it or goes on after it | false |

`level` and `edge` hold 200 numbers a second, `loud` and `peak` 10; the last step may be cut short. A second and a half would be 300 and 15 numbers. Here is a sound of 20 ms:

```json
{"type":"header","format":1,"size":[1920,1080],"fps":25,"duration":0.04,"sampling":"frames","source":"clip.mp4"}
{"type":"sound","rate":48000,"channels":2,"duration":0.02,"level":[-2400,-2310,-2350,-2500],"edge":[-5200,-5100,-5150,-5300],"loud":[-2090],"peak":[-1190]}
{"type":"sample","t":0,"pixels":{"cols":2,"rows":2,"lum":[0.1,0.1,0.2,0.9],"white":0.01,"black":0}}
{"type":"end","samples":1}
```

The samples are measured by the function `Meter` in `crates/core/src/sound.rs`, which any Rust program can feed.

## 10. Changes to the format

A film of version 1 stays readable by every 0.x and 1.x release. A new optional field or kind of line may arrive in a minor release; an older video2proof then refuses the film and names it. Version 0.2 added `pixels.tiles`, the line `sound`, and `cues` and `humans` in the intent. A change of meaning raises `format` to 2.

## Appendix: the normative types

Rust with serde: the file `crates/core/src/model.rs`. `default` marks an optional field; `skip_serializing_if` only keeps written films short.

```rust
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
```
