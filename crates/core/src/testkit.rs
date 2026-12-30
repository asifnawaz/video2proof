//! For tests in every crate: a seeded generator, makers of small films, a one-check runner and golden files.
//! No property-test dependency is needed. This module is not part of the public promise of the crate.
use crate::{
    config::Config,
    contract::Check,
    film::{Film, FilmError},
    math,
    model::*,
    report::{self, CheckReport},
    sound,
};
use std::{collections::BTreeMap, path::Path};

/// SplitMix64. The same seed gives the same numbers on every machine.
pub struct Rng(pub u64);
impl Rng {
    pub fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.unit()
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.unit() * n as f64) as usize
    }
    /// a point with each coordinate from -k to k
    pub fn point(&mut self, k: f64) -> V3 {
        [self.range(-k, k), self.range(-k, k), self.range(-k, k)]
    }
}

/// Runs one check under the rules of the runner, with the intent of cfg joined in.
/// Panics when the check panics, so that a test shows the cause.
pub fn one(check: Box<dyn Check>, film: &Film, cfg: &Config) -> CheckReport {
    let joined;
    let film = if cfg.intent == Intent::default() {
        film
    } else {
        let mut f = film.clone();
        f.add_intent(&cfg.intent).expect("intent of the config");
        joined = f;
        &joined
    };
    let r = report::run(film, cfg, &[check]).checks.pop().expect("one check");
    if let Some(e) = &r.error {
        panic!("{} broke: {e}", r.id)
    }
    r
}

// ---------- making films ----------
pub struct Make {
    pub header: Header,
    pub defs: Vec<Line>,
    pub samples: Vec<Sample>,
}
impl Make {
    pub fn sparse(size: [f64; 2], fps: f64, duration: f64) -> Make {
        let header = Header {
            format: 1,
            size,
            fps,
            duration,
            sampling: Sampling::Sparse,
            delta: false,
            cuts: vec![],
            safe: BTreeMap::new(),
            fonts: vec![],
            background: None,
            metres_per_unit: 1.0,
            up: [0.0, 1.0, 0.0],
            clip_z: Some(ClipZ::NegOneOne),
            depth_bits: None,
            recorder: None,
            source: None,
            ext: None,
        };
        Make { header, defs: vec![], samples: vec![] }
    }
    /// One sample per frame, from its number and its time.
    pub fn frames(size: [f64; 2], fps: f64, duration: f64, mut f: impl FnMut(usize, f64) -> Sample) -> Make {
        let mut m = Make::sparse(size, fps, duration);
        m.header.sampling = Sampling::Frames;
        m.samples = (0..crate::film::frame_count(&m.header)).map(|k| f(k, k as f64 / fps)).collect();
        m
    }
    pub fn def(&mut self, l: Line) -> &mut Make {
        self.defs.push(l);
        self
    }
    pub fn sample(&mut self, s: Sample) -> &mut Make {
        self.samples.push(s);
        self
    }
    pub fn lines(&self) -> Vec<Line> {
        let mut v = vec![Line::Header(self.header.clone())];
        v.extend(self.defs.iter().cloned());
        v.extend(self.samples.iter().cloned().map(Line::Sample));
        v.push(Line::End(End { samples: self.samples.len() }));
        v
    }
    pub fn try_build(&self) -> Result<Film, FilmError> {
        Film::from_lines(self.lines())
    }
    pub fn build(&self) -> Film {
        self.try_build().unwrap_or_else(|e| panic!("the reader refused a test film: {e}"))
    }
}

/// a sample with nothing in it
pub fn at(t: f64) -> Sample {
    Sample { t, ops: None, camera: None, nodes: None, rigs: None, lights: None, pixels: None, ext: None }
}
/// an empty id makes an operation without one
pub fn fill(id: &str, bbox: Rect, paint: [f64; 4]) -> Op {
    Op {
        id: (!id.is_empty()).then(|| id.to_string()),
        kind: OpKind::Fill,
        bbox,
        rings: None,
        evenodd: false,
        width: None,
        paint: Some(Paint::Solid(paint)),
        alpha: 1.0,
        blend: None,
        clip: None,
        inexact: false,
        text: None,
        ext: None,
    }
}
/// white text; px is the height of the box
pub fn words(id: &str, string: &str, bbox: Rect) -> Op {
    let text = TextInfo { string: string.into(), px: bbox[3], family: None, weight: None, halo: false };
    Op { kind: OpKind::Text, text: Some(text), ..fill(id, bbox, [255.0, 255.0, 255.0, 1.0]) }
}
pub fn subject(of: &str) -> Subject {
    Subject {
        of: of.into(),
        from: None,
        to: None,
        frame: None,
        min_height: None,
        min_visible: None,
        sharp: false,
        opaque: false,
    }
}
pub fn node(id: &str) -> NodeDef {
    NodeDef { id: id.into(), parent: None, bounds: None, mesh: None, material: None, solid: Solid::No, ext: None }
}
pub fn solid_box(id: &str, bounds: [V3; 2]) -> NodeDef {
    NodeDef { bounds: Some(bounds), solid: Solid::Box, ..node(id) }
}
pub fn placed(world: Mat4) -> NodeState {
    NodeState { world, visible: true, opacity: 1.0, bounds: None, deformed: false }
}
/// near 0.1, far 100, clip_z neg_one_one, as Make::sparse and Make::frames set it
pub fn camera(eye: V3, target: V3, fov_y_deg: f64, aspect: f64) -> Camera {
    Camera {
        id: "main".into(),
        view: math::look_at(eye, target, [0.0, 1.0, 0.0]).expect("the camera looks along up"),
        proj: math::perspective(fov_y_deg, aspect, 0.1, 100.0, ClipZ::NegOneOne),
        near: 0.1,
        far: 100.0,
        lens: None,
    }
}
/// a closed box as a mesh of 12 triangles, counter-clockwise from outside
pub fn cube(id: &str, b: [V3; 2]) -> Mesh {
    let positions = math::corners(&math::IDENTITY, &b).to_vec();
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let triangles = quads.iter().flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).collect();
    Mesh { id: id.into(), positions, triangles, error: 0.0, ext: None }
}

/// A valid film with a bit of everything, for tests of reading and writing.
pub fn random_lines(r: &mut Rng) -> Vec<Line> {
    let mut m = Make::sparse([1080.0, 1920.0], 30.0, 4.0);
    m.header.background = Some([0.0, 0.0, r.range(0.0, 255.0), 1.0]);
    m.header.safe.insert("text".into(), [10.0, 10.0, 900.5, 1000.0]);
    m.header.cuts = vec![1.0];
    m.def(Line::Mesh(cube("cube", [[-1.0; 3], [1.0; 3]])));
    m.def(Line::Material(Material {
        id: "clay".into(),
        lit: true,
        color: None,
        emissive: false,
        transparent: false,
        double_sided: true,
        depth_offset: false,
        depth_test: r.below(4) > 0,
        depth_write: r.below(4) > 0,
        holes: r.below(4) == 0,
        own_light: r.below(4) == 0,
        inexact: r.below(4) == 0,
        textures: vec![Texture { slot: "map".into(), name: "a.png".into(), loaded: r.below(2) == 0 }],
        ext: None,
    }));
    let hero = solid_box("hero", [[-1.0; 3], [1.0; 3]]);
    m.def(Line::Node(NodeDef { mesh: Some("cube".into()), material: Some("clay".into()), ..hero }));
    m.def(Line::Node(NodeDef { parent: Some("hero".into()), ..node("hat") }));
    m.def(Line::Ground(Ground { id: "floor".into(), point: [0.0; 3], normal: [0.0, 1.0, 0.0] }));
    let joint = |name: &str, parent| {
        let limit = Some(Limit { axis: [1.0, 0.0, 0.0], twist_deg: [0.0, 140.0], swing_deg: 5.0 });
        Joint { name: name.into(), parent, rest: math::IDENTITY, limit }
    };
    let joints = vec![joint("hip", None), joint("foot", Some(0))];
    m.def(Line::Rig(Rig { id: "body".into(), rigid: true, joints, ext: None }));
    let foot = "joint:body/foot".to_string();
    m.def(Line::Intent(Intent {
        subjects: vec![Subject { frame: Some(Framing::Whole), min_height: Some(0.2), ..subject("node:hero") }],
        contacts: vec![Contact {
            a: foot,
            on: "ground:floor".into(),
            from: 0.0,
            to: 1.0,
            offset: 0.1,
            gap: None,
            slide: Some(0.5),
        }],
        apart: vec![Pair { a: "op:card".into(), b: "op:title".into(), from: None, to: Some(2.0), tol: None }],
        level: Some(Level { max_roll_deg: 1.0 }),
        ..Default::default()
    }));
    let mut t = 0.0;
    for _ in 0..1 + r.below(6) {
        let turned = |r: &mut Rng| {
            math::Pose { t: r.point(5.0), q: math::quat_axis(r.point(1.0), r.unit()), s: [1.5, 1.0, 0.5] }.matrix()
        };
        let at_ = [r.range(-50.0, 900.0), r.unit() * 1e-3, 100.0, 1.0 / 3.0];
        let mut card = fill("card", at_, [r.range(0.0, 255.0), 0.0, 9.0, r.unit()]);
        card.rings = Some(vec![vec![[0.0, 0.1], [r.unit(), 7.0], [3.0, 3.0]]]);
        if r.below(2) == 0 {
            let stops = vec![(0.0, [1.0, 2.0, 3.0, 0.5]), (1.0, [0.0; 4])];
            card.paint = Some(Paint::Linear { linear: [0.0, 0.0, 1.0, 1.0], stops });
        }
        let ext = Some(serde_json::json!({ "mine": [null, { "a": r.unit() }] }));
        let clip = Some([0.0, 0.0, 5.0, 5.0]);
        let other = Op { kind: OpKind::Image, paint: None, clip, ext, ..card.clone() };
        let title = words("title", "Leaves at \"nine\" \u{1f68b}", [r.range(0.0, 99.0), 20.0, 300.0, 40.0]);
        let lens = Some(Lens { focus: 3.0, focal_mm: 50.0, f_number: 2.8, sensor_height_mm: 24.0 });
        let hat = NodeState { visible: false, opacity: r.unit(), ..placed(turned(r)) };
        let kind = LightKind::Directional;
        let sun = Light { id: "sun".into(), kind, intensity: r.unit() * 1e9, color: None, world: None, range: None };
        m.sample(Sample {
            t,
            ops: Some(vec![card, title, other]),
            camera: Some(Camera { lens, ..camera([r.unit(), 1.0, 5.0], [0.0; 3], 40.0, 0.5625) }),
            nodes: Some([("hero".to_string(), placed(turned(r))), ("hat".to_string(), hat)].into()),
            rigs: Some([("body".to_string(), vec![turned(r), turned(r)])].into()),
            lights: Some(vec![sun]),
            pixels: Some(Pixels {
                cols: 2,
                rows: 1,
                lum: vec![r.unit(), r.unit()],
                white: 0.0,
                black: 1.0,
                diff: None,
                frames: None,
                tiles: (r.below(2) == 0).then(|| Tiles { cols: 1, rows: 2, luma: vec![r.below(2551) as u16, 2550] }),
            }),
            ext: None,
        });
        t += r.range(0.01, 0.6);
    }
    m.lines()
}

/// The sound of a wave: f gives the value of a channel at a time in seconds.
pub fn wave(rate: u32, channels: usize, seconds: f64, f: impl Fn(usize, f64) -> f64) -> Sound {
    let mut m = sound::Meter::new(rate, channels, sound::weights("", channels)).expect("a rate and a channel");
    let n = (seconds * rate as f64).round() as u64;
    let mut all = Vec::with_capacity(channels);
    for k in 0..n {
        all.clear();
        all.extend((0..channels).map(|c| f(c, k as f64 / rate as f64) as f32));
        m.push(&all);
    }
    m.finish(0.0).expect("a sound with samples")
}

// ---------- the properties every check has ----------
/// The film with the frame and all pixel lengths multiplied by k. Findings must have boxes times k.
/// Limits in pixels must be scaled by the caller. The 3D scene stays as it is.
pub fn scaled(film: &Film, k: f64) -> Film {
    let mut f = film.clone();
    let r4 = |r: &mut Rect| *r = r.map(|x| x * k);
    f.header.size = f.header.size.map(|x| x * k);
    f.header.safe.values_mut().for_each(r4);
    for o in f.samples.iter_mut().flat_map(|s| s.ops.iter_mut().flatten()) {
        r4(&mut o.bbox);
        o.clip.iter_mut().for_each(r4);
        o.rings.iter_mut().flatten().flatten().for_each(|p| *p = [p[0] * k, p[1] * k]);
        o.width = o.width.map(|w| w * k);
        o.text.iter_mut().for_each(|t| t.px *= k);
        if let Some(Paint::Linear { linear, .. }) = &mut o.paint {
            r4(linear)
        }
    }
    let flat = |r: &str| r.starts_with("op:");
    for c in f.intent.contacts.iter_mut().filter(|c| flat(&c.a)) {
        c.offset *= k;
        c.gap = c.gap.map(|x| x * k);
        c.slide = c.slide.map(|x| x * k);
    }
    for p in f.intent.apart.iter_mut().chain(&mut f.intent.inside).filter(|p| flat(&p.a)) {
        p.tol = p.tol.map(|x| x * k)
    }
    f
}

/// The film n frames later, after a cut from an empty picture. Findings must move by n / fps.
pub fn shifted(film: &Film, n: usize) -> Film {
    let (mut f, d) = (film.clone(), n as f64 / film.header.fps);
    let first = &film.samples[0];
    let empty = |k: usize| Sample {
        ops: first.ops.as_ref().map(|_| vec![]),
        nodes: first.nodes.as_ref().map(|_| BTreeMap::new()),
        ..at(k as f64 / film.header.fps)
    };
    for s in &mut f.samples {
        s.t += d
    }
    f.samples = (0..n).map(empty).chain(f.samples).collect();
    f.lines = (0..n).map(|_| 1).chain(f.lines).collect();
    f.header.duration += d;
    f.header.cuts = [d].into_iter().chain(film.header.cuts.iter().map(|c| c + d)).collect();
    let (start, end) = (Some(d), Some(f.header.duration));
    let opt = |from: &mut Option<f64>, to: &mut Option<f64>| {
        *from = from.map(|x| x + d).or(start);
        *to = to.map(|x| x + d).or(end);
    };
    let i = &mut f.intent;
    i.subjects.iter_mut().for_each(|s| opt(&mut s.from, &mut s.to));
    i.apart.iter_mut().chain(&mut i.inside).for_each(|s| opt(&mut s.from, &mut s.to));
    i.spins.iter_mut().for_each(|s| opt(&mut s.from, &mut s.to));
    i.dark.iter_mut().for_each(|s| opt(&mut s.from, &mut s.to));
    i.cues.iter_mut().for_each(|c| c.at += d);
    f.sound.iter_mut().for_each(|s| s.start += d);
    for c in &mut i.contacts {
        c.from += d;
        c.to += d
    }
    for a in &mut i.axes {
        a.from += d;
        a.to += d;
        a.crosses.iter_mut().for_each(|c| *c += d)
    }
    f
}

/// The film at k times its frame rate: every picture is shown k times as often, each for a k-th of its time. Findings must
/// keep their times and their verdict. For films with sampling frames.
pub fn rated(film: &Film, k: usize) -> Film {
    let mut f = film.clone();
    f.header.fps *= k as f64;
    (f.samples, f.lines) = (vec![], vec![]);
    for (s, line) in film.samples.iter().zip(&film.lines) {
        let again = |n: usize| {
            let t = ((s.t * film.header.fps).round() * k as f64 + n as f64) / f.header.fps;
            let mut s = Sample { t, ..s.clone() };
            // a picture that is shown again does not differ from the one before
            s.pixels.iter_mut().filter(|_| n > 0).for_each(|p| p.diff = Some(0.0));
            s
        };
        f.samples.extend((0..k).map(again));
        f.lines.extend((0..k).map(|_| *line));
    }
    f
}

// ---------- golden films ----------
/// Runs every film ID__NAME.jsonl in dir through the check ID and compares the text report with ID__NAME.txt beside it.
/// ID__NAME.toml, when there is one, is the config. VIDEO2PROOF_BLESS=1 writes the reports instead; read the change before
/// you keep it. Returns how many films ran.
pub fn golden(dir: &Path, checks: fn() -> Vec<Box<dyn Check>>) -> usize {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|f| f.expect("a file").path())
        .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
        .collect();
    files.sort();
    let read = |p: &Path| std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    let mut wrong = Vec::new();
    for p in &files {
        let name = p.file_stem().and_then(|s| s.to_str()).expect("a name");
        let id = name.split("__").next().expect("a check id");
        let found = checks().into_iter().find(|c| c.law().id == id);
        let check = found.unwrap_or_else(|| panic!("{name}: no check {id}"));
        let mut film = Film::parse(&read(p)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let toml = p.with_extension("toml");
        let toml = if toml.exists() { read(&toml) } else { String::new() };
        let cfg = Config::parse(&toml).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        film.add_intent(&cfg.intent).unwrap_or_else(|e| panic!("{name}: {e}"));
        let got = report::text(&report::run(&film, &cfg, &[check]), false);
        // accepting a new report must not hide that a check no longer finds its fault
        let finds = |level: &str| got.lines().any(|l| l.starts_with(&format!("{level}  {id}  ")));
        if name.ends_with("__bad") && !finds("FAIL") && !finds("INFO") {
            wrong.push(format!("--- {name} has a fault, and {id} does not find it:\n{got}"));
            continue;
        }
        let want = p.with_extension("txt");
        if std::env::var_os("VIDEO2PROOF_BLESS").is_some() {
            std::fs::write(&want, &got).expect("write the report");
        } else if !want.exists() || read(&want).replace("\r\n", "\n") != got {
            wrong.push(format!("--- {name}, now:\n{got}"));
        }
    }
    let (n, all) = (wrong.len(), files.len());
    assert!(
        n == 0,
        "{n} of {all} golden reports are not as they were (VIDEO2PROOF_BLESS=1 accepts a changed one)\n{}",
        wrong.join("\n")
    );
    all
}
