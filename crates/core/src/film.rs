//! A recording that passed every reader rule in docs/FORMAT.md, section 7.
use crate::{
    fast::Fast,
    math,
    model::*,
    registry::{closest, did_you_mean},
    sound,
};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    io::{BufRead, Read, Write},
};

/// Longest line the reader takes, in bytes.
pub const MAX_LINE: usize = 256 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct Film {
    pub header: Header,
    pub meshes: BTreeMap<String, Mesh>,
    /// bounds of each mesh, grown by its error
    pub mesh_bounds: BTreeMap<String, [V3; 2]>,
    pub materials: BTreeMap<String, Material>,
    pub nodes: BTreeMap<String, NodeDef>,
    pub rigs: BTreeMap<String, Rig>,
    pub grounds: BTreeMap<String, Ground>,
    pub sound: Option<Sound>,
    /// the 1-based line of `sound`; 0 when there is none
    pub sound_line: usize,
    /// all intent lines and the config's intent, joined
    pub intent: Intent,
    /// every id that an operation carries in some sample
    pub op_ids: BTreeSet<String>,
    /// time order; delta lines are filled in, so every sample is complete
    pub samples: Vec<Sample>,
    /// `lines[i]` is the 1-based line of `samples[i]`
    pub lines: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilmError {
    pub line: usize,
    pub message: String,
}
impl fmt::Display for FilmError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}
impl std::error::Error for FilmError {}

/// What a reference in the intent points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target<'a> {
    Op(&'a str),
    Node(&'a str),
    Joint { rig: &'a str, joint: usize },
    Ground(&'a str),
}

impl Film {
    pub fn read(mut r: impl BufRead) -> Result<Film, FilmError> {
        let (mut b, mut buf, mut n) = (Builder::default(), Vec::new(), 0);
        let mut fast = Fast::default();
        loop {
            buf.clear();
            let err = |message: String| FilmError { line: n + 1, message };
            let got = (&mut r)
                .take(MAX_LINE as u64 + 1)
                .read_until(b'\n', &mut buf)
                .map_err(|e| err(format!("cannot read on: {e}")))?;
            if got == 0 {
                break;
            }
            n += 1;
            let err = |message: String| FilmError { line: n, message };
            if got > MAX_LINE {
                return Err(err(
                    "the line is over 256 MiB. Simplify the meshes, or put each one on its own line".into()
                ));
            }
            let s =
                std::str::from_utf8(&buf).map_err(|_| err("this is not UTF-8 text. Save the film as UTF-8".into()))?;
            let s = if n == 1 { s.trim_start_matches('\u{feff}') } else { s }.trim();
            if s.is_empty() {
                continue;
            }
            let before = b.samples.last().and_then(|s| s.ops.as_deref());
            let line = match fast.sample(s, before) {
                Some(s) => Line::Sample(s),
                None => parse_line(s).map_err(err)?,
            };
            b.push(n, line).map_err(err)?;
        }
        b.finish(n)
    }

    pub fn parse(text: &str) -> Result<Film, FilmError> {
        Film::read(text.as_bytes())
    }

    /// for recorders that hold the lines in memory; line numbers count from 1
    pub fn from_lines(lines: Vec<Line>) -> Result<Film, FilmError> {
        let (mut b, n) = (Builder::default(), lines.len());
        for (i, l) in lines.into_iter().enumerate() {
            b.push(i + 1, l).map_err(|message| FilmError { line: i + 1, message })?;
        }
        b.finish(n)
    }

    /// how long `samples[i]` is on screen: to the next sample, or to the end
    pub fn hold(&self, i: usize) -> (f64, f64) {
        (self.samples[i].t, self.samples.get(i + 1).map_or(self.header.duration, |s| s.t))
    }

    /// true when a cut lies after `samples[i].t` and not after `samples[i + 1].t`, from header.cuts or a new camera id.
    /// Cut times may be rounded: a hundredth of a frame is forgiven.
    pub fn cut_after(&self, i: usize) -> bool {
        let Some(b) = self.samples.get(i + 1) else { return false };
        let (a, slack) = (&self.samples[i], 0.01 / self.header.fps);
        self.header.cuts.iter().any(|c| c - slack > a.t && c - slack <= b.t)
            || matches!((&a.camera, &b.camera), (Some(x), Some(y)) if x.id != y.id)
    }

    /// Looks a reference up. The error says what is wrong with it.
    pub fn target<'a>(&'a self, r: &'a str) -> Result<Target<'a>, String> {
        let missing = |kind: &str, id: &str, known: Vec<&str>| {
            Err(format!("\"{r}\": there is no {kind} \"{id}\" in the film{}", did_you_mean(id, &known)))
        };
        match r.split_once(':') {
            Some(("op", id)) if self.op_ids.contains(id) => Ok(Target::Op(id)),
            Some(("op", id)) => missing("operation with id", id, self.op_ids.iter().map(|s| s.as_str()).collect()),
            Some(("node", id)) if self.nodes.contains_key(id) => Ok(Target::Node(id)),
            Some(("node", id)) => missing("node", id, self.nodes.keys().map(|s| s.as_str()).collect()),
            Some(("ground", id)) if self.grounds.contains_key(id) => Ok(Target::Ground(id)),
            Some(("ground", id)) => missing("ground", id, self.grounds.keys().map(|s| s.as_str()).collect()),
            Some(("joint", path)) => {
                for (id, rig) in &self.rigs {
                    if let Some(name) = path.strip_prefix(id.as_str()).and_then(|p| p.strip_prefix('/')) {
                        return match rig.joints.iter().position(|j| j.name == name) {
                            Some(joint) => Ok(Target::Joint { rig: id, joint }),
                            None => missing("joint", name, rig.joints.iter().map(|j| j.name.as_str()).collect()),
                        };
                    }
                }
                Err(format!("\"{r}\": no such rig. Write joint:RIG/NAME"))
            }
            _ => Err(format!("\"{r}\" is not a reference. Write op:ID, node:ID, joint:RIG/NAME or ground:ID")),
        }
    }

    /// Joins more intent, such as that of the config file, after the same tests as an intent line.
    pub fn add_intent(&mut self, i: &Intent) -> Result<(), String> {
        check_intent(i)?;
        self.check_refs(i)?;
        join(&mut self.intent, i.clone())
    }

    /// Local bounds of a node at a sample: its state, else its definition, else its mesh. None: unknown or not drawn.
    pub fn bounds(&self, sample: usize, id: &str) -> Option<[V3; 2]> {
        let (state, def) = (self.samples[sample].nodes.as_ref()?.get(id)?, self.nodes.get(id)?);
        state.bounds.or(def.bounds).or_else(|| {
            let mesh = def.mesh.as_ref().filter(|_| !state.deformed)?;
            self.mesh_bounds.get(mesh).copied()
        })
    }

    /// true when id is root or hangs below it
    pub fn within(&self, id: &str, root: &str) -> bool {
        let mut at = Some(id);
        while let Some(i) = at {
            if i == root {
                return true;
            }
            at = self.nodes.get(i).and_then(|n| n.parent.as_deref());
        }
        false
    }

    /// a node and all that hang below it, by id
    pub fn family<'a>(&'a self, root: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.nodes.keys().map(|s| s.as_str()).filter(move |id| self.within(id, root))
    }

    fn check_refs(&self, i: &Intent) -> Result<(), String> {
        let flat = |t: Target| matches!(t, Target::Op(_));
        for s in &i.subjects {
            match self.target(&s.of)? {
                Target::Op(_) if s.sharp => return Err(format!("subject \"{}\": sharp needs a 3D node", s.of)),
                Target::Node(_) if s.opaque => {
                    return Err(format!("subject \"{}\": opaque is checked for operations only in this version", s.of))
                }
                Target::Op(_) | Target::Node(_) => {}
                _ => return Err(format!("subject \"{}\": a subject is an op or a node", s.of)),
            }
        }
        for c in &i.contacts {
            let (a, on) = (self.target(&c.a)?, self.target(&c.on)?);
            if matches!(a, Target::Ground(_)) || matches!(on, Target::Joint { .. }) {
                return Err(format!(
                    "contact \"{}\" on \"{}\": the first is an op, node or joint, the second an op, node or ground",
                    c.a, c.on
                ));
            }
            if flat(a) != flat(on) {
                return Err(format!("contact \"{}\" on \"{}\": one is 2D and the other 3D", c.a, c.on));
            }
        }
        for h in &i.humans {
            let Some(rig) = self.rigs.get(&h.rig) else {
                let known: Vec<&str> = self.rigs.keys().map(|k| k.as_str()).collect();
                return Err(format!(
                    "human: no rig \"{}\"{}. Known: {}",
                    h.rig,
                    did_you_mean(&h.rig, &known),
                    known.join(", ")
                ));
            };
            for (part, name) in h.named() {
                let known: Vec<&str> = rig.joints.iter().map(|j| j.name.as_str()).collect();
                if !known.contains(&name) {
                    return Err(format!(
                        "human \"{}\": {part} is no joint of it: \"{name}\"{}",
                        h.rig,
                        did_you_mean(name, &known)
                    ));
                }
            }
        }
        for (name, list) in [("apart", &i.apart), ("inside", &i.inside)] {
            for p in list {
                if !(flat(self.target(&p.a)?) && flat(self.target(&p.b)?)) {
                    return Err(format!("{name} \"{}\", \"{}\": only operations (op:ID) in this version", p.a, p.b));
                }
            }
        }
        for a in &i.axes {
            for r in [&a.a, &a.b] {
                if !matches!(self.target(r)?, Target::Node(_) | Target::Joint { .. }) {
                    return Err(format!("axis end \"{r}\" must be a node or a joint"));
                }
            }
        }
        for s in &i.spins {
            if !matches!(self.target(&s.of)?, Target::Node(_) | Target::Op(_)) {
                return Err(format!("spin \"{}\" must be a node or an op", s.of));
            }
        }
        Ok(())
    }
}

/// Writes a film as JSON Lines. A line with a number that is not finite, or another fault the reader would refuse in
/// that line alone, is an error here, so that a recorder fails at the cause.
pub fn write_lines(w: &mut dyn Write, lines: &[Line]) -> std::io::Result<()> {
    for (i, l) in lines.iter().enumerate() {
        check_line(l).map_err(|m| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, format!("line {} of the film: {m}", i + 1))
        })?;
        serde_json::to_writer(&mut *w, l)?;
        w.write_all(b"\n")?;
    }
    Ok(())
}

// ---------- building ----------
#[derive(Default)]
struct Builder {
    /// frames that have no sample of their own, because the picture before them stands
    held: usize,
    header: Option<Header>,
    meshes: BTreeMap<String, Mesh>,
    mesh_bounds: BTreeMap<String, [V3; 2]>,
    materials: BTreeMap<String, Material>,
    nodes: BTreeMap<String, NodeDef>,
    node_lines: BTreeMap<String, usize>,
    rigs: BTreeMap<String, Rig>,
    grounds: BTreeMap<String, Ground>,
    intents: Vec<(usize, Intent)>,
    sound: Option<(usize, Sound)>,
    op_ids: BTreeSet<String>,
    samples: Vec<Sample>,
    lines: Vec<usize>,
    end: Option<(usize, usize)>,
    /// a fault in an earlier line, seen only once all definitions were read
    late: Option<FilmError>,
}

fn put<T>(map: &mut BTreeMap<String, T>, kind: &str, id: String, v: T) -> Result<(), String> {
    if map.contains_key(&id) {
        return Err(format!("a second {kind} with id \"{id}\". Give each its own id"));
    }
    map.insert(id, v);
    Ok(())
}

impl Builder {
    fn push(&mut self, n: usize, line: Line) -> Result<(), String> {
        if self.late.is_some() {
            return Ok(());
        }
        if self.end.is_some() {
            return Err("there are lines after the end line. One file holds one film".into());
        }
        if self.header.is_none() && !matches!(line, Line::Header(_)) {
            return Err("the first line must be the header: {\"type\":\"header\",\"format\":1,\"size\":[1080,1920],\"fps\":30,\"duration\":2,\"sampling\":\"frames\"}".into());
        }
        check_line(&line)?;
        if !self.samples.is_empty() && !matches!(line, Line::Sample(_) | Line::End(_) | Line::Header(_)) {
            return Err("definitions, intent and sound come before the first sample. Move this line up".into());
        }
        match line {
            Line::Header(_) if self.header.is_some() => {
                return Err("a second header. One file holds one film".into());
            }
            Line::Header(h) => self.header = Some(h),
            Line::Mesh(m) => {
                self.mesh_bounds.insert(m.id.clone(), mesh_bounds(&m));
                put(&mut self.meshes, "mesh", m.id.clone(), m)?
            }
            Line::Material(m) => put(&mut self.materials, "material", m.id.clone(), m)?,
            Line::Node(d) => {
                self.node_lines.insert(d.id.clone(), n);
                put(&mut self.nodes, "node", d.id.clone(), d)?
            }
            Line::Rig(r) => put(&mut self.rigs, "rig", r.id.clone(), r)?,
            Line::Ground(g) => put(&mut self.grounds, "ground", g.id.clone(), g)?,
            Line::Intent(i) => self.intents.push((n, i)),
            Line::Sound(_) if self.sound.is_some() => {
                return Err("a second sound line. A film has one".into());
            }
            Line::Sound(s) => self.sound = Some((n, s)),
            Line::Sample(s) => {
                if self.samples.is_empty() {
                    if let Err(e) = self.check_nodes() {
                        self.late = Some(e);
                        return Ok(());
                    }
                }
                self.sample(n, s)?
            }
            Line::End(e) => self.end = Some((n, e.samples)),
        }
        Ok(())
    }

    /// References among definitions, once all of them are known.
    fn check_nodes(&self) -> Result<(), FilmError> {
        for (id, d) in &self.nodes {
            let err =
                |message: String| FilmError { line: self.node_lines[id], message: format!("node \"{id}\": {message}") };
            let find = |kind: &str, name: &Option<String>, known: Vec<&str>| match name {
                Some(n) if !known.contains(&n.as_str()) => {
                    Err(err(format!("there is no {kind} \"{n}\"{}", did_you_mean(n, &known))))
                }
                _ => Ok(()),
            };
            find("mesh", &d.mesh, self.meshes.keys().map(|s| s.as_str()).collect())?;
            find("material", &d.material, self.materials.keys().map(|s| s.as_str()).collect())?;
            find("parent node", &d.parent, self.nodes.keys().map(|s| s.as_str()).collect())?;
            let (mut at, mut steps) = (d.parent.as_ref(), 0);
            while let Some(p) = at {
                steps += 1;
                if p == id || steps > self.nodes.len() {
                    return Err(err("its parents form a loop".into()));
                }
                at = self.nodes.get(p).and_then(|x| x.parent.as_ref());
            }
            if let (Some(b), Some(m)) = (&d.bounds, &d.mesh) {
                holds_mesh(b, &self.meshes[m]).map_err(err)?;
            }
            if d.solid == Solid::Box && d.bounds.is_none() && d.mesh.is_none() {
                return Err(err("a solid box needs bounds".into()));
            }
            if d.solid == Solid::Box {
                let b = d.bounds.unwrap_or_else(|| self.mesh_bounds[d.mesh.as_ref().expect("mesh")]);
                thick(&b).map_err(err)?;
            }
        }
        Ok(())
    }

    fn sample(&mut self, n: usize, mut s: Sample) -> Result<(), String> {
        let h = self.header.as_ref().expect("header");
        let k = self.samples.len();
        if let Some(last) = self.samples.last() {
            if s.t <= last.t {
                return Err(format!("time {} does not come after {}. Samples must rise in time", s.t, last.t));
            }
        }
        if s.t < 0.0 || s.t > h.duration * (1.0 + 1e-12) {
            return Err(format!("time {} lies outside the film, 0 to {} s", s.t, h.duration));
        }
        if h.sampling == Sampling::Frames {
            let k = k + self.held;
            let (want, total) = (k as f64 / h.fps, frame_count(h));
            if k >= total {
                return Err(format!(
                    "the film has {total} frames ({} s at {} fps), and this is one more",
                    h.duration, h.fps
                ));
            }
            if (s.t - want).abs() > 0.01 / h.fps * (1.0 + 1e-9) {
                return Err(format!(
                    "sampling is \"frames\", so frame {k} must be at t = {want:.6}, but this sample is at {}. Record every frame, or write \"sampling\":\"sparse\"",
                    s.t
                ));
            }
        }
        if let Some(n) = s.pixels.as_ref().and_then(|p| p.frames) {
            let alone = s.ops.is_none()
                && s.camera.is_none()
                && s.nodes.is_none()
                && s.rigs.is_none()
                && s.lights.is_none()
                && self.nodes.is_empty();
            if n == 0 || h.sampling != Sampling::Frames || !alone {
                return Err("pixels: frames says for how many frames one picture stands. It is 1 or more, needs \"sampling\":\"frames\", and the film may hold nothing but pixels".into());
            }
            self.held += n as usize - 1;
        }
        if s.camera.is_some() && h.clip_z.is_none() {
            return Err(
                "a camera needs clip_z in the header: neg_one_one (OpenGL, three.js), zero_one or reversed".into()
            );
        }
        if let (Some(c), Some(z)) = (&s.camera, h.clip_z) {
            check_near(c, z)?;
        }
        for (id, st) in s.nodes.iter().flatten() {
            let Some(d) = self.nodes.get(id) else {
                let known: Vec<&str> = self.nodes.keys().map(|s| s.as_str()).collect();
                return Err(format!("nodes: \"{id}\" has no node line{}", did_you_mean(id, &known)));
            };
            if let Some(b) = &st.bounds {
                let at = |m: String| format!("nodes.{id}: {m}");
                if d.solid == Solid::Box {
                    thick(b).map_err(at)?
                }
                if let (Some(m), false) = (&d.mesh, st.deformed) {
                    holds_mesh(b, &self.meshes[m]).map_err(at)?
                }
            }
        }
        for (id, m) in s.rigs.iter().flatten() {
            let Some(r) = self.rigs.get(id) else {
                let known: Vec<&str> = self.rigs.keys().map(|s| s.as_str()).collect();
                return Err(format!("rigs: \"{id}\" has no rig line{}", did_you_mean(id, &known)));
            };
            if r.joints.len() != m.len() {
                return Err(format!("rigs.{id}: {} matrices for {} joints", m.len(), r.joints.len()));
            }
        }
        for id in s.ops.iter().flatten().filter_map(|o| o.id.as_ref()) {
            if !self.op_ids.contains(id) {
                self.op_ids.insert(id.clone());
            }
        }
        if let (true, Some(last)) = (h.delta, self.samples.last()) {
            s.camera = s.camera.or_else(|| last.camera.clone());
            s.lights = s.lights.or_else(|| last.lights.clone());
            s.nodes = fill(last.nodes.as_ref(), s.nodes);
            s.rigs = fill(last.rigs.as_ref(), s.rigs);
        }
        self.samples.push(s);
        self.lines.push(n);
        Ok(())
    }

    fn finish(mut self, last: usize) -> Result<Film, FilmError> {
        if let Some(e) = self.late {
            return Err(e);
        }
        let err = |line: usize, message: String| FilmError { line, message };
        let Some(header) = self.header.take() else {
            return Err(err(1, "the file is empty. A film starts with a header line".into()));
        };
        let Some((end, count)) = self.end else {
            return Err(err(last, format!(
                "the film stops without an end line, so part of it may be missing. After the last sample write {{\"type\":\"end\",\"samples\":{}}}",
                self.samples.len()
            )));
        };
        if self.samples.is_empty() {
            return Err(err(end, "the film has no sample".into()));
        }
        if count != self.samples.len() {
            return Err(err(
                end,
                format!("the end line promises {count} samples, but the film has {}", self.samples.len()),
            ));
        }
        let frames = count + self.held;
        if header.sampling == Sampling::Frames && frames != frame_count(&header) {
            return Err(err(end, format!(
                "sampling is \"frames\" and {} s at {} fps make {} frames, but the film has {frames}. Record every frame, correct duration, or write \"sampling\":\"sparse\"",
                header.duration, header.fps, frame_count(&header)
            )));
        }
        let (sound_line, sound) = self.sound.map_or((0, None), |(n, s)| (n, Some(s)));
        let mut film = Film {
            header,
            sound,
            sound_line,
            meshes: self.meshes,
            mesh_bounds: self.mesh_bounds,
            materials: self.materials,
            nodes: self.nodes,
            rigs: self.rigs,
            grounds: self.grounds,
            intent: Intent::default(),
            op_ids: self.op_ids,
            samples: self.samples,
            lines: self.lines,
        };
        for (n, i) in self.intents {
            film.add_intent(&i).map_err(|m| err(n, m))?;
        }
        Ok(film)
    }
}

/// Frames a film of this length has. The last one may be shown for less than a full step.
pub fn frame_count(h: &Header) -> usize {
    ((h.duration * h.fps - 0.01).ceil() as usize).max(1)
}

fn fill<T: Clone>(last: Option<&BTreeMap<String, T>>, now: Option<BTreeMap<String, T>>) -> Option<BTreeMap<String, T>> {
    match (last, now) {
        (Some(l), Some(n)) => {
            let mut all = l.clone();
            all.extend(n);
            Some(all)
        }
        (l, n) => n.or_else(|| l.cloned()),
    }
}

fn join(to: &mut Intent, from: Intent) -> Result<(), String> {
    if let Some(l) = from.level {
        if to.level.as_ref().is_some_and(|x| *x != l) {
            return Err("level is stated twice with different limits".into());
        }
        to.level = Some(l);
    }
    to.subjects.extend(from.subjects);
    to.contacts.extend(from.contacts);
    to.apart.extend(from.apart);
    to.inside.extend(from.inside);
    to.axes.extend(from.axes);
    to.spins.extend(from.spins);
    to.dark.extend(from.dark);
    to.cues.extend(from.cues);
    to.humans.extend(from.humans);
    Ok(())
}

fn mesh_bounds(m: &Mesh) -> [V3; 2] {
    let mut b = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for p in &m.positions {
        for i in 0..3 {
            b[0][i] = b[0][i].min(p[i]);
            b[1][i] = b[1][i].max(p[i]);
        }
    }
    [b[0].map(|x| x - m.error), b[1].map(|x| x + m.error)]
}

/// Bounds must contain the mesh; checks rest their proofs on it. Rounding to 1e-4 of the size is forgiven.
fn holds_mesh(b: &[V3; 2], m: &Mesh) -> Result<(), String> {
    let slack = m.error + 1e-4 * math::len(math::sub(b[1], b[0])) + 1e-9;
    match m.positions.iter().position(|p| (0..3).any(|i| p[i] < b[0][i] - slack || p[i] > b[1][i] + slack)) {
        Some(i) => Err(format!(
            "vertex {i} of mesh \"{}\" at {:?} lies outside the bounds. Bounds are local (before world) and contain all that is drawn",
            m.id, m.positions[i]
        )),
        None => Ok(()),
    }
}
fn thick(b: &[V3; 2]) -> Result<(), String> {
    if (0..3).all(|i| b[1][i] > b[0][i]) {
        Ok(())
    } else {
        Err("a solid box needs a size above 0 on all three axes".into())
    }
}

// ---------- tests of one line alone ----------
fn fin(what: &str, v: &[f64]) -> Result<(), String> {
    match v.iter().find(|x| !x.is_finite()) {
        Some(x) => Err(format!("{what} holds {x}, which is not a finite number")),
        None => Ok(()),
    }
}
fn above0(what: &str, x: f64) -> Result<(), String> {
    if x.is_finite() && x > 0.0 {
        Ok(())
    } else {
        Err(format!("{what} must be above 0, not {x}"))
    }
}
fn least0(what: &str, x: f64) -> Result<(), String> {
    if x.is_finite() && x >= 0.0 {
        Ok(())
    } else {
        Err(format!("{what} must be 0 or more, not {x}"))
    }
}
/// Rounding just past the ends is forgiven.
fn within(what: &str, x: f64, lo: f64, hi: f64) -> Result<(), String> {
    if x >= lo - 1e-6 && x <= hi + 1e-6 {
        Ok(())
    } else {
        Err(format!("{what} must lie between {lo} and {hi}, not {x}"))
    }
}
fn rect(what: &str, r: &Rect) -> Result<(), String> {
    fin(what, r)?;
    if r[2] < 0.0 || r[3] < 0.0 {
        return Err(format!("{what} is [x, y, width, height], and {r:?} has a size below 0"));
    }
    Ok(())
}
fn rgba(what: &str, c: &[f64; 4]) -> Result<(), String> {
    for x in &c[..3] {
        within(&format!("{what}: red, green and blue"), *x, 0.0, 255.0)?;
    }
    within(&format!("{what}: alpha (the 4th number)"), c[3], 0.0, 1.0)
}
fn matrix(what: &str, m: &Mat4) -> Result<(), String> {
    fin(what, m)?;
    if [m[3], m[7], m[11]].iter().any(|x| x.abs() > 1e-6) {
        return Err(format!(
            "{what}: the 4th, 8th and 12th numbers must be 0. The matrix is written row by row; transpose it, so that the translation is numbers 13, 14 and 15"
        ));
    }
    if (m[15] - 1.0).abs() > 1e-6 {
        return Err(format!("{what}: the 16th number must be 1, not {}", m[15]));
    }
    Ok(())
}
fn bounds(b: &[V3; 2]) -> Result<(), String> {
    fin("bounds", &b.concat())?;
    if (0..3).any(|i| b[0][i] > b[1][i]) {
        return Err("bounds are [min, max], and here a min is larger than its max".into());
    }
    Ok(())
}
fn window(what: &str, from: Option<f64>, to: Option<f64>) -> Result<(), String> {
    fin(what, &[from.unwrap_or(0.0), to.unwrap_or(0.0)])?;
    match (from, to) {
        (Some(a), Some(b)) if a > b => Err(format!("{what}: from {a} comes after to {b}")),
        _ => Ok(()),
    }
}

/// Everything that can be tested without the other lines.
pub fn check_line(l: &Line) -> Result<(), String> {
    match l {
        Line::Header(h) => {
            if h.format != 1 {
                return Err(format!("this film has format version {}. This version reads version 1", h.format));
            }
            above0("size: width", h.size[0])?;
            above0("size: height", h.size[1])?;
            above0("fps", h.fps)?;
            above0("duration", h.duration)?;
            above0("metres_per_unit", h.metres_per_unit)?;
            if h.duration * h.fps > 1e9 {
                return Err("the film has over a billion frames. duration is in seconds".into());
            }
            for c in &h.cuts {
                within("cuts", *c, 0.0, h.duration)?;
            }
            for (name, r) in &h.safe {
                rect(&format!("safe.{name}"), r)?;
                above0(&format!("safe.{name}: width and height"), r[2].min(r[3]))?;
            }
            if let Some(c) = &h.background {
                rgba("background", c)?;
            }
            fin("up", &h.up)?;
            math::unit(h.up).ok_or("up has length 0")?;
            if h.depth_bits.is_some_and(|b| !(1..=32).contains(&b)) {
                return Err("depth_bits must lie between 1 and 32. Leave it out for float depth".into());
            }
            Ok(())
        }
        Line::Mesh(m) => {
            if m.positions.is_empty() {
                return Err(format!("mesh \"{}\" has no positions", m.id));
            }
            for (i, p) in m.positions.iter().enumerate() {
                if !p.iter().all(|x| x.is_finite()) {
                    return Err(format!("mesh \"{}\": position {i} is not finite", m.id));
                }
            }
            if let Some(i) = m.triangles.iter().position(|t| t.iter().any(|v| *v as usize >= m.positions.len())) {
                return Err(format!(
                    "mesh \"{}\": triangle {i} points at vertex {}, but there are {} (counted from 0)",
                    m.id,
                    m.triangles[i].iter().max().expect("three"),
                    m.positions.len()
                ));
            }
            least0("error", m.error)
        }
        Line::Material(m) => m.color.as_ref().map_or(Ok(()), |c| rgba("color", c)),
        Line::Node(d) => d.bounds.as_ref().map_or(Ok(()), bounds),
        Line::Rig(r) => {
            let mut names = BTreeSet::new();
            for (i, j) in r.joints.iter().enumerate() {
                let at = |m: String| format!("joints[{i}] \"{}\": {m}", j.name);
                if !names.insert(&j.name) {
                    return Err(at("a second joint with this name".into()));
                }
                if j.parent.is_some_and(|p| p >= i) {
                    return Err(at("parent must be the index of an earlier joint".into()));
                }
                matrix("rest", &j.rest).map_err(at)?;
                if let Some(l) = &j.limit {
                    fin("limit", &[l.axis[0], l.axis[1], l.axis[2], l.twist_deg[0], l.twist_deg[1]]).map_err(at)?;
                    least0("swing_deg", l.swing_deg).map_err(at)?;
                    math::unit(l.axis).ok_or_else(|| at("the axis of the limit has length 0".into()))?;
                    if l.twist_deg[0] > l.twist_deg[1] {
                        return Err(at("twist_deg is [least, most]".into()));
                    }
                }
            }
            Ok(())
        }
        Line::Ground(g) => {
            fin("point", &g.point)?;
            fin("normal", &g.normal)?;
            math::unit(g.normal).ok_or("normal has length 0")?;
            Ok(())
        }
        Line::Intent(i) => check_intent(i),
        Line::Sound(s) => check_sound(s).map_err(|m| format!("sound: {m}")),
        Line::Sample(s) => check_sample(s),
        Line::End(_) => Ok(()),
    }
}

fn check_sound(s: &Sound) -> Result<(), String> {
    if s.rate == 0 || s.channels == 0 {
        return Err("rate and channels must be 1 or more".into());
    }
    fin("start", &[s.start])?;
    above0("duration", s.duration)?;
    let loud = (!s.loud.is_empty()).then_some(("loud", s.loud.len(), sound::COARSE));
    let lists = [
        ("level", s.level.len(), sound::FINE),
        ("edge", s.edge.len(), sound::FINE),
        ("peak", s.peak.len(), sound::COARSE),
    ];
    for (name, n, a_second) in lists.into_iter().chain(loud) {
        let want = s.duration * a_second as f64;
        if (n as f64) < want - 1e-3 || n as f64 > want + 1.0 + 1e-3 {
            return Err(format!(
                "{name} holds {n} numbers, but {} s with {a_second} steps a second need {}",
                s.duration,
                (want - 1e-3).ceil().max(1.0)
            ));
        }
    }
    for (name, list) in [("level", &s.level), ("edge", &s.edge), ("loud", &s.loud), ("peak", &s.peak)] {
        if let Some(v) = list.iter().find(|v| v.abs() > -sound::SILENCE) {
            return Err(format!("{name} holds {v}. Levels are hundredths of a decibel, from -12000 to 12000"));
        }
    }
    if s.full.windows(2).any(|w| w[0][0] >= w[1][0]) || s.full.iter().any(|f| f[0] as usize >= s.peak.len() || f[1] < 2)
    {
        return Err(
            "full is a list of [step of 100 ms, samples], with rising steps inside the sound and 2 samples or more"
                .into(),
        );
    }
    Ok(())
}

fn check_sample(s: &Sample) -> Result<(), String> {
    fin("t", &[s.t])?;
    for (i, o) in s.ops.iter().flatten().enumerate() {
        check_op(o).map_err(|m| match &o.id {
            Some(id) => format!("ops[{i}] \"{id}\": {m}"),
            None => format!("ops[{i}]: {m}"),
        })?;
    }
    if let Some(c) = &s.camera {
        check_camera(c).map_err(|m| format!("camera: {m}"))?;
    }
    for (id, n) in s.nodes.iter().flatten() {
        matrix("world", &n.world)
            .and_then(|_| within("opacity", n.opacity, 0.0, 1.0))
            .and_then(|_| n.bounds.as_ref().map_or(Ok(()), bounds))
            .map_err(|m| format!("nodes.{id}: {m}"))?;
    }
    for (id, r) in s.rigs.iter().flatten() {
        for (i, m) in r.iter().enumerate() {
            matrix(&format!("rigs.{id}[{i}]"), m)?;
        }
    }
    for (i, l) in s.lights.iter().flatten().enumerate() {
        fin("intensity", &[l.intensity])
            .and_then(|_| fin("color", &l.color.unwrap_or_default()))
            .and_then(|_| l.range.map_or(Ok(()), |r| least0("range", r)))
            .and_then(|_| l.world.as_ref().map_or(Ok(()), |m| matrix("world", m)))
            .map_err(|m| format!("lights[{i}] \"{}\": {m}", l.id))?;
    }
    if let Some(p) = &s.pixels {
        if p.cols == 0 || p.rows == 0 || p.cols.checked_mul(p.rows) != Some(p.lum.len()) {
            return Err(format!(
                "pixels: lum holds {} numbers, but {} x {} cells need another count",
                p.lum.len(),
                p.cols,
                p.rows
            ));
        }
        for x in &p.lum {
            within("pixels: lum", *x, 0.0, 1.0)?;
        }
        within("pixels: white", p.white, 0.0, 1.0)?;
        within("pixels: black", p.black, 0.0, 1.0)?;
        within("pixels: diff", p.diff.unwrap_or(0.0), 0.0, 255.0)?;
        if let Some(t) = &p.tiles {
            if t.cols == 0 || t.rows == 0 || t.cols.checked_mul(t.rows) != Some(t.luma.len()) {
                return Err(format!(
                    "pixels: tiles: luma holds {} numbers, but {} x {} tiles need another count",
                    t.luma.len(),
                    t.cols,
                    t.rows
                ));
            }
            for x in &t.luma {
                within("pixels: tiles: luma, in tenths of a level,", *x as f64, 0.0, 2550.0)?;
            }
        }
    }
    Ok(())
}

fn check_op(o: &Op) -> Result<(), String> {
    rect("box", &o.bbox)?;
    within("alpha", o.alpha, 0.0, 1.0)?;
    if let Some(c) = &o.clip {
        rect("clip", c)?;
    }
    if let Some(w) = o.width {
        least0("width", w)?;
    }
    if o.rings.iter().flatten().flatten().any(|p| !p[0].is_finite() || !p[1].is_finite()) {
        return Err("rings hold a number that is not finite".into());
    }
    match &o.paint {
        Some(Paint::Solid(c)) => rgba("paint", c)?,
        Some(Paint::Range { range }) => {
            rgba("paint", &range[0])?;
            rgba("paint", &range[1])?
        }
        Some(Paint::Linear { linear, stops }) => {
            fin("paint: linear", linear)?;
            if stops.is_empty() {
                return Err("paint: a gradient needs stops".into());
            }
            for s in stops {
                within("paint: the place of a stop", s.0, 0.0, 1.0)?;
                rgba("paint", &s.1)?;
            }
            if stops.windows(2).any(|w| w[1].0 < w[0].0) {
                return Err("paint: stops must be in order".into());
            }
        }
        None => {}
    }
    match (&o.text, o.kind) {
        (Some(t), _) => {
            least0("text: px", t.px)?;
            fin("text: weight", &[t.weight.unwrap_or(0.0)])
        }
        (None, OpKind::Text) => Err("an operation of kind text needs \"text\":{\"string\":...,\"px\":...}".into()),
        _ => Ok(()),
    }
}

fn check_camera(c: &Camera) -> Result<(), String> {
    matrix("view", &c.view)?;
    let (x, y, z) = (math::column(&c.view, 0), math::column(&c.view, 1), math::column(&c.view, 2));
    let off = [
        math::dot(x, x) - 1.0,
        math::dot(y, y) - 1.0,
        math::dot(z, z) - 1.0,
        math::dot(x, y),
        math::dot(y, z),
        math::dot(z, x),
    ];
    if math::max_abs(&off) > 1e-4 {
        return Err(
            "view must hold a rotation and a translation only. Remove the scale of the camera and of its parents"
                .into(),
        );
    }
    if math::det3(&c.view) < 0.0 {
        return Err("view mirrors the world. The format is right-handed".into());
    }
    fin("proj", &c.proj)?;
    fin("near and far", &[c.near, c.far])?;
    if c.far <= c.near {
        return Err(format!("far {} must be larger than near {}", c.far, c.near));
    }
    let p = &c.proj;
    let flat = p[11].abs() < 1e-9 && (p[15] - 1.0).abs() < 1e-6;
    if !flat && p[11] >= -1e-9 {
        return Err("proj: the 12th number must be below 0 (perspective; the camera looks along -Z), or 0 with a 1 at the end (parallel)".into());
    }
    if !flat && (p[14] + 1.0).abs() < 1e-9 && (p[11] + 1.0).abs() > 1e-9 {
        return Err("proj is written row by row. Transpose it: the -1 is number 12".into());
    }
    if p[0] == 0.0 || p[5] == 0.0 {
        return Err("proj flattens the picture: numbers 1 and 6 must not be 0".into());
    }
    if p[5] < 0.0 {
        return Err("proj turns the picture upside down: number 6 is below 0, as in Vulkan. Change its sign".into());
    }
    if !flat && c.near <= 0.0 {
        return Err(format!("near must be above 0, not {}", c.near));
    }
    if let Some(l) = &c.lens {
        above0("lens.focus", l.focus)?;
        above0("lens.focal_mm", l.focal_mm)?;
        above0("lens.f_number", l.f_number)?;
        above0("lens.sensor_height_mm", l.sensor_height_mm)?;
    }
    Ok(())
}

fn check_near(c: &Camera, z: ClipZ) -> Result<(), String> {
    let (got, flat) = (math::near_of(&c.proj, z), c.proj[11].abs() < 1e-9);
    let slack = 0.01 * if flat { c.far - c.near } else { c.near };
    if (got - c.near).abs() <= slack {
        return Ok(());
    }
    let name = |z| match z {
        ClipZ::NegOneOne => "neg_one_one",
        ClipZ::ZeroOne => "zero_one",
        ClipZ::Reversed => "reversed",
    };
    let fits = [ClipZ::NegOneOne, ClipZ::ZeroOne, ClipZ::Reversed]
        .into_iter()
        .find(|k| (math::near_of(&c.proj, *k) - c.near).abs() <= slack);
    Err(match fits {
        Some(k) => format!("camera: with clip_z \"{}\" proj has its near plane at {got:.4}, not at {}. It fits \"{}\"; correct clip_z in the header", name(z), c.near, name(k)),
        None => format!("camera: proj has its near plane at {got:.4}, but near says {}", c.near),
    })
}

fn check_intent(i: &Intent) -> Result<(), String> {
    for s in &i.subjects {
        let at = |m: String| format!("subject \"{}\": {m}", s.of);
        window("time", s.from, s.to).map_err(at)?;
        within("min_height", s.min_height.unwrap_or(0.0), 0.0, 1.0).map_err(at)?;
        within("min_visible", s.min_visible.unwrap_or(0.0), 0.0, 1.0).map_err(at)?;
    }
    for c in &i.contacts {
        let at = |m: String| format!("contact \"{}\" on \"{}\": {m}", c.a, c.on);
        window("time", Some(c.from), Some(c.to)).map_err(at)?;
        fin("offset", &[c.offset]).map_err(at)?;
        least0("gap", c.gap.unwrap_or(0.0)).map_err(at)?;
        least0("slide", c.slide.unwrap_or(0.0)).map_err(at)?;
    }
    for p in i.apart.iter().chain(&i.inside) {
        let at = |m: String| format!("pair \"{}\", \"{}\": {m}", p.a, p.b);
        window("time", p.from, p.to).map_err(at)?;
        fin("tol", &[p.tol.unwrap_or(0.0)]).map_err(at)?;
        if p.a == p.b {
            return Err(at("both names are the same".into()));
        }
    }
    for a in &i.axes {
        window("axis: time", Some(a.from), Some(a.to))?;
        fin("axis: crosses", &a.crosses)?;
    }
    if let Some(l) = &i.level {
        least0("level.max_roll_deg", l.max_roll_deg)?;
    }
    for s in &i.spins {
        let at = |m: String| format!("spin \"{}\": {m}", s.of);
        window("time", s.from, s.to).map_err(at)?;
        fin("turns_per_second", &[s.turns_per_second]).map_err(at)?;
        if s.fold == 0 {
            return Err(at("fold must be 1 or more".into()));
        }
    }
    for d in &i.dark {
        window("dark: time", d.from, d.to)?;
    }
    for c in &i.cues {
        least0("cue: at", c.at)?;
        least0("cue: early", c.early.unwrap_or(0.0))?;
        least0("cue: late", c.late.unwrap_or(0.0))?;
    }
    for h in &i.humans {
        fin("human: floor", &[h.floor.unwrap_or(0.0)])?;
    }
    Ok(())
}

// ---------- helpful errors ----------
const TYPES: [&str; 10] = ["header", "mesh", "material", "node", "rig", "ground", "intent", "sound", "sample", "end"];

/// One line of JSON to a typed line. The error names the place and, where it can, the repair.
pub fn parse_line(s: &str) -> Result<Line, String> {
    serde_json::from_str(s).map_err(|e| explain(s, &e))
}

fn explain(s: &str, e: &serde_json::Error) -> String {
    let v: Value = match serde_json::from_str(s) {
        Ok(v) => v,
        Err(e) if e.is_eof() => {
            return "the JSON is not complete. Write each object on one line; a pretty-printed or cut-off file cannot be read".into()
        }
        Err(e) => {
            let mut m = format!("this is not valid JSON at column {}: {}", e.column(), tidy(&e.to_string()));
            if ["NaN", "Infinity", "undefined"].iter().any(|w| s.contains(w)) {
                m += ". NaN, Infinity and undefined are not JSON; find the value that could not be computed";
            }
            return m;
        }
    };
    let Value::Object(mut o) = v else { return "a line must be a JSON object, { ... }".into() };
    let ty = match o.remove("type") {
        Some(Value::String(t)) => t,
        _ => return format!("the line has no \"type\". It is one of: {}", TYPES.join(", ")),
    };
    if !TYPES.contains(&ty.as_str()) {
        return format!(
            "there is no line type \"{ty}\"{}. It is one of: {}",
            did_you_mean(&ty, &TYPES),
            TYPES.join(", ")
        );
    }
    let inner = match ty.as_str() {
        "sample" => list::<Op>(&o, "ops")
            .or_else(|| one::<Camera>(&o, "camera"))
            .or_else(|| map::<NodeState>(&o, "nodes"))
            .or_else(|| map::<Vec<Mat4>>(&o, "rigs"))
            .or_else(|| list::<Light>(&o, "lights"))
            .or_else(|| one::<Pixels>(&o, "pixels")),
        "intent" => list::<Subject>(&o, "subjects")
            .or_else(|| list::<Contact>(&o, "contacts"))
            .or_else(|| list::<Pair>(&o, "apart"))
            .or_else(|| list::<Pair>(&o, "inside"))
            .or_else(|| list::<Axis>(&o, "axes"))
            .or_else(|| list::<Spin>(&o, "spins"))
            .or_else(|| one::<Level>(&o, "level")),
        "rig" => list::<Joint>(&o, "joints"),
        "material" => list::<Texture>(&o, "textures"),
        "header" => list::<Font>(&o, "fonts"),
        _ => None,
    };
    inner.unwrap_or_else(|| tidy(&e.to_string()))
}

type Object = serde_json::Map<String, Value>;
fn fault<T: DeserializeOwned>(v: &Value) -> Option<String> {
    if let Some(p) = v.get("paint").filter(|p| !p.is_null()) {
        if serde_json::from_value::<Paint>(p.clone()).is_err() {
            return Some(format!("paint {} is not a colour. Write [r,g,b,a] with 0 to 255 and alpha 0 to 1, {{\"linear\":[x0,y0,x1,y1],\"stops\":[[0,[r,g,b,a]]]}} or {{\"range\":[[r,g,b,a],[r,g,b,a]]}}, or leave it out when it is unknown", short(p)));
        }
    }
    serde_json::from_value::<T>(v.clone()).err().map(|e| tidy(&e.to_string()))
}
fn short(v: &Value) -> String {
    let s = v.to_string();
    if s.chars().count() > 60 {
        s.chars().take(57).chain("...".chars()).collect()
    } else {
        s
    }
}
fn one<T: DeserializeOwned>(o: &Object, k: &str) -> Option<String> {
    o.get(k).filter(|v| !v.is_null()).and_then(fault::<T>).map(|m| format!("{k}: {m}"))
}
fn list<T: DeserializeOwned>(o: &Object, k: &str) -> Option<String> {
    o.get(k)?.as_array()?.iter().enumerate().find_map(|(i, v)| {
        let name = ["id", "of", "name", "a"].iter().find_map(|n| v.get(*n)?.as_str()).map(|n| format!(" \"{n}\""));
        fault::<T>(v).map(|m| format!("{k}[{i}]{}: {m}", name.unwrap_or_default()))
    })
}
fn map<T: DeserializeOwned>(o: &Object, k: &str) -> Option<String> {
    o.get(k)?.as_object()?.iter().find_map(|(id, v)| fault::<T>(v).map(|m| format!("{k}.{id}: {m}")))
}

/// serde's words, without the column (it counts inside the line) and with a guess at the right name.
pub(crate) fn tidy(e: &str) -> String {
    let mut m = e.split(" at line ").next().unwrap_or(e).to_string();
    let names: Vec<&str> = m.split('`').skip(1).step_by(2).collect();
    if m.starts_with("unknown ") && names.len() > 1 {
        if let Some(c) = closest(names[0], &names[1..]) {
            m = format!("{m}. Did you mean \"{c}\"?");
        }
        m += " Your own data goes in \"ext\"";
    } else if m.contains("invalid type: null") {
        m += ". JSON.stringify writes NaN and Infinity as null; find the value that could not be computed";
    } else if m.contains("array of length 16") {
        m += ". A matrix is 16 numbers, column by column";
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{self, Make, Rng};

    const H: &str = r#"{"type":"header","format":1,"size":[100,200],"fps":10,"duration":1,"sampling":"sparse"}"#;
    fn refuse(text: &str, line: usize, words: &[&str]) {
        let e = Film::parse(text).expect_err(text);
        assert_eq!(e.line, line, "{e}");
        for w in words {
            assert!(e.message.contains(w), "\"{}\" lacks \"{w}\"", e.message);
        }
    }
    #[test]
    fn bad_a_sound_that_does_not_fit_its_length_is_refused() {
        let film = |lists: &str| {
            format!(
                "{H}\n{{\"type\":\"sound\",\"rate\":8000,\"channels\":1,\"duration\":0.02,{lists}}}\n{}\n{}",
                r#"{"type":"sample","t":0}"#, r#"{"type":"end","samples":1}"#
            )
        };
        let (four, three) = ("[-2000,-2000,-2000,-2000]", "[-2000,-2000,-2000]");
        let good = film(&format!("\"level\":{four},\"edge\":{four},\"peak\":[-900]"));
        assert!(Film::parse(&good).unwrap().sound.is_some());
        refuse(&good.replacen(four, three, 1), 2, &["level holds 3 numbers", "need 4"]);
        refuse(&good.replacen(four, "[-2000,-2000,-2000,-2000,-2000,-2000]", 1), 2, &["level holds 6 numbers"]);
        refuse(&good.replacen("[-900]", "[]", 1), 2, &["peak holds 0 numbers"]);
        refuse(&good.replacen("[-900]", "[-90000]", 1), 2, &["hundredths of a decibel"]);
    }
    fn body(lines: &str) -> String {
        format!("{H}\n{lines}\n{{\"type\":\"sample\",\"t\":0}}\n{{\"type\":\"end\",\"samples\":1}}\n")
    }
    fn sample(rest: &str) -> String {
        format!("{H}\n{{\"type\":\"sample\",\"t\":0{rest}}}\n{{\"type\":\"end\",\"samples\":1}}\n")
    }

    #[test]
    fn a_human_names_a_rig_and_its_joints() {
        let one = "[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1]";
        let rig = format!(r#"{{"type":"rig","id":"walker","joints":[{{"name":"Hips","rest":{one}}}]}}"#);
        let film = |human: &str| body(&format!("{rig}\n{{\"type\":\"intent\",\"humans\":[{human}]}}"));
        let ok = Film::parse(&film(r#"{"rig":"walker","hips":"Hips","floor":-0.5}"#)).unwrap();
        assert_eq!((ok.intent.humans[0].floor, ok.intent.humans[0].named()), (Some(-0.5), vec![("hips", "Hips")]));
        refuse(&film(r#"{"rig":"walkr"}"#), 3, &["no rig \"walkr\"", "Did you mean \"walker\""]);
        refuse(&film(r#"{"rig":"walker","left_foot":"Hip"}"#), 3, &["left_foot is no joint", "Hips"]);
        refuse(&film(r#"{"rig":"walker","left_fot":"Hips"}"#), 3, &["left_fot"]);
        // from the config file it is held to the same
        let more = |t: &str| {
            crate::config::Config::parse(t)
                .map_err(|e| e.1)
                .and_then(|c| Film::parse(&film(r#"{"rig":"walker"}"#)).unwrap().add_intent(&c.intent))
        };
        assert!(more("[[human]]\nrig = \"walker\"\nhips = \"Hips\"\nfloor = 0").is_ok());
        assert!(more("[[human]]\nrig = \"nobody\"").unwrap_err().contains("nobody"));
        assert!(crate::config::Config::parse("[human]\nrig = \"walker\"").is_err());
    }

    #[test]
    fn frame_rules() {
        refuse("", 1, &["empty"]);
        refuse("{\"type\":\"end\",\"samples\":0}", 1, &["header"]);
        refuse(&H.replace(":1,\"size", ":2,\"size"), 1, &["version 2"]);
        refuse(&format!("{H}\n{{\"type\":\"sample\",\"t\":0}}"), 2, &["end line", "\"samples\":1"]);
        refuse(
            &format!("{H}\n{{\"type\":\"sample\",\"t\":0}}\n{{\"type\":\"end\",\"samples\":2}}"),
            3,
            &["promises 2"],
        );
        refuse(&format!("{H}\n{H}"), 2, &["second header"]);
        refuse(&H.replace("\"fps\":10", "\"fps\":0"), 1, &["fps", "above 0"]);
        refuse(
            &format!("{H}\n{{\"type\":\"sample\",\"t\":0.5}}\n{{\"type\":\"sample\",\"t\":0.5}}"),
            3,
            &["rise in time"],
        );
        refuse(&sample("").replace("\"t\":0", "\"t\":3"), 2, &["outside the film"]);
        refuse(&format!("{H}\n{{\"type\":\"sample\",\"t\":0}}\n{{\"type\":\"ground\",\"id\":\"g\",\"point\":[0,0,0],\"normal\":[0,1,0]}}"), 3, &["Move this line up"]);
        refuse(&format!("{}\n{H}", sample("")), 5, &["after the end"]);
        assert!(
            Film::parse(&format!("\u{feff}{}\n\n", sample(""))).is_ok(),
            "a byte order mark and blank lines are fine"
        );
    }

    #[test]
    fn tiles_are_counted_and_kept_in_range() {
        let film = |tiles: &str| {
            sample("").replace("\"t\":0", &format!("\"t\":0,\"pixels\":{{\"cols\":1,\"rows\":1,\"lum\":[0.5],\"white\":0,\"black\":0,\"tiles\":{tiles}}}"))
        };
        assert!(Film::parse(&film("{\"cols\":2,\"rows\":1,\"luma\":[0,2550]}")).is_ok());
        refuse(&film("{\"cols\":2,\"rows\":1,\"luma\":[0,2551]}"), 2, &["tenths of a level", "2550"]);
        refuse(&film("{\"cols\":2,\"rows\":2,\"luma\":[0,1]}"), 2, &["2 numbers, but 2 x 2 tiles"]);
        refuse(&film("{\"cols\":0,\"rows\":2,\"luma\":[]}"), 2, &["0 x 2 tiles"]);
        refuse(&film("{\"cols\":1,\"rows\":1,\"luma\":[0.5]}"), 2, &["u16"]);
    }
    #[test]
    fn a_picture_may_stand_for_many_frames() {
        let h = H.replace("sparse", "frames");
        let px = |t: f64, more: &str| {
            format!("{{\"type\":\"sample\",\"t\":{t},\"pixels\":{{\"cols\":1,\"rows\":1,\"lum\":[0.5],\"white\":0,\"black\":0{more}}}}}")
        };
        let end = "{\"type\":\"end\",\"samples\":2}";
        let film = |a: &str, b: &str| format!("{h}\n{a}\n{b}\n{end}\n");
        // ten frames: the first picture stands for seven, the second for three
        let ok = Film::parse(&film(&px(0.0, ",\"frames\":7"), &px(0.7, ",\"frames\":3"))).unwrap();
        assert_eq!((ok.hold(0), ok.hold(1)), ((0.0, 0.7), (0.7, 1.0)));
        refuse(&film(&px(0.0, ",\"frames\":7"), &px(0.6, ",\"frames\":3")), 3, &["frame 7 must be at t = 0.7"]);
        refuse(&film(&px(0.0, ",\"frames\":7"), &px(0.7, "")), 4, &["make 10 frames, but the film has 8"]);
        refuse(&film(&px(0.0, ",\"frames\":4294967295"), &px(0.1, "")), 3, &["one more"]);
        refuse(&film(&px(0.0, ",\"frames\":0"), &px(0.1, "")), 2, &["1 or more"]);
        refuse(&film(&px(0.0, ",\"frames\":-2"), &px(0.1, "")), 2, &["expected u32"]);
        let with = px(0.0, ",\"frames\":7").replace("\"pixels\"", "\"ops\":[],\"pixels\"");
        refuse(&film(&with, &px(0.7, "")), 2, &["nothing but pixels"]);
        refuse(
            &film(&px(0.0, ",\"frames\":7"), &px(0.7, ""))
                .replace("frames\",\"", "x")
                .replace("\"sampling\":\"frames\"", "\"sampling\":\"sparse\""),
            2,
            &["frames"],
        );
    }

    #[test]
    fn words_are_helpful() {
        refuse(&sample(",\"opps\":[]"), 2, &["opps", "Did you mean \"ops\"", "ext"]);
        refuse(
            &sample(r#","ops":[{"kind":"fill","box":[0,0,1,1]},{"id":"a","kind":"fill","box":[0,0,1,1],"alpah":1}]"#),
            2,
            &["ops[1] \"a\"", "alpha"],
        );
        refuse(
            &sample(r#","ops":[{"kind":"fill","box":[0,0,1,1],"paint":[1,2,3]}]"#),
            2,
            &["ops[0]", "[1,2,3]", "[r,g,b,a]"],
        );
        refuse(&sample(r#","ops":[{"kind":"fill","box":[0,null,1,1]}]"#), 2, &["ops[0]", "NaN"]);
        refuse(&sample(r#","ops":[{"kind":"fill","box":[0,NaN,1,1]}]"#), 2, &["column", "NaN"]);
        refuse(&sample(r#","ops":[{"kind":"text","box":[0,0,1,1]}]"#), 2, &["needs \"text\""]);
        refuse(&sample(r#","ops":[{"kind":"fill","box":[0,0,-1,1]}]"#), 2, &["below 0"]);
        refuse(&body("{\"type\":\"smaple\"}"), 2, &["Did you mean \"sample\""]);
        refuse(&body("{\"kind\":1}"), 2, &["no \"type\""]);
        refuse("{\n\"type\":\"header\"\n}", 1, &["one line"]);
        refuse(
            &body(r#"{"type":"intent","subjects":[{"of":"op:x","min_hight":1}]}"#),
            2,
            &["subjects[0] \"op:x\"", "min_height"],
        );
    }

    #[test]
    fn references() {
        refuse(&body(r#"{"type":"node","id":"a","mesh":"m"}"#), 2, &["node \"a\"", "no mesh \"m\""]);
        refuse(
            &body(
                "{\"type\":\"node\",\"id\":\"a\",\"parent\":\"b\"}\n{\"type\":\"node\",\"id\":\"b\",\"parent\":\"a\"}",
            ),
            2,
            &["loop"],
        );
        refuse(&body("{\"type\":\"node\",\"id\":\"a\"}\n{\"type\":\"node\",\"id\":\"a\"}"), 3, &["second node"]);
        refuse(&body(r#"{"type":"intent","subjects":[{"of":"op:car"}]}"#), 2, &["no operation with id \"car\""]);
        refuse(&body(r#"{"type":"intent","subjects":[{"of":"car"}]}"#), 2, &["op:ID"]);
        refuse(&sample(",\"nodes\":{\"a\":{\"world\":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1]}}"), 2, &["no node line"]);
        refuse(&body(r#"{"type":"node","id":"a","solid":"box","bounds":[[0,0,0],[1,0,1]]}"#), 2, &["above 0"]);
        refuse(&body("{\"type\":\"mesh\",\"id\":\"m\",\"positions\":[[0,0,0],[5,0,0],[0,1,0]],\"triangles\":[[0,1,2]]}\n{\"type\":\"node\",\"id\":\"a\",\"mesh\":\"m\",\"bounds\":[[0,0,0],[1,1,1]]}"), 3, &["vertex 1", "outside the bounds"]);
        refuse(
            &body(r#"{"type":"mesh","id":"m","positions":[[0,0,0]],"triangles":[[0,0,1]]}"#),
            2,
            &["vertex 1", "there are 1"],
        );
        let mut mk = Make::sparse([100.0, 100.0], 10.0, 1.0);
        mk.sample(Sample {
            ops: Some(vec![testkit::fill("card", [0.0, 0.0, 9.0, 9.0], [1.0, 2.0, 3.0, 1.0])]),
            ..testkit::at(0.0)
        });
        let mut film = mk.build();
        let bad = Intent { subjects: vec![testkit::subject("op:crd")], ..Default::default() };
        assert!(film.add_intent(&bad).unwrap_err().contains("Did you mean \"card\""));
    }

    #[test]
    fn matrices_and_cameras() {
        let cam = |f: &dyn Fn(&mut Camera)| {
            let mut c = testkit::camera([0.0, 1.0, 5.0], [0.0; 3], 50.0, 1.0);
            f(&mut c);
            let mut m = Make::sparse([100.0, 100.0], 10.0, 1.0);
            m.sample(Sample { camera: Some(c), ..testkit::at(0.0) });
            m.try_build()
        };
        assert!(cam(&|_| {}).is_ok());
        let no = |f: &dyn Fn(&mut Camera), w: &str| {
            let e = cam(f).unwrap_err();
            assert!(e.message.contains(w), "{e} lacks {w}")
        };
        no(&|c| c.view = transpose(&c.view), "row by row");
        no(&|c| c.proj = transpose(&c.proj), "row by row");
        no(&|c| c.view[0] *= 1.01, "rotation");
        no(&|c| c.near = 0.5, "near plane");
        no(&|c| c.proj[5] *= -1.0, "upside down");
        no(&|c| c.proj = math::perspective(50.0, 1.0, c.near, c.far, ClipZ::ZeroOne), "It fits \"zero_one\"");
        no(&|c| c.proj = math::perspective(50.0, 1.0, c.near, c.far, ClipZ::Reversed), "It fits \"reversed\"");
        no(&|c| c.view[12] = f64::NAN, "finite");
    }
    fn transpose(m: &Mat4) -> Mat4 {
        std::array::from_fn(|i| m[(i % 4) * 4 + i / 4])
    }

    #[test]
    fn frames_must_all_be_there() {
        let mut m = Make::frames([10.0, 10.0], 24.0, 1.0, |_, t| testkit::at(t));
        assert_eq!(m.build().samples.len(), 24);
        m.samples.remove(7);
        let e = m.try_build().unwrap_err();
        assert!(e.message.contains("frame 7"), "{e}");
        let mut m = Make::frames([10.0, 10.0], 24.0, 1.0, |_, t| testkit::at(t));
        m.samples.pop();
        assert!(m.try_build().unwrap_err().message.contains("24 frames"));
        for (fps, dur, n) in [(29.97, 10.01, 300), (30.0, 0.1, 3), (25.0, 0.04, 1), (24.0, 1.02, 25)] {
            let m = Make::frames([10.0, 10.0], fps, dur, |_, t| testkit::at((t * 1e4f64).round() / 1e4));
            assert_eq!(m.build().samples.len(), n, "{fps} {dur}");
        }
    }

    #[test]
    fn delta_keeps_the_last_state() {
        let mut m = Make::sparse([10.0, 10.0], 10.0, 1.0);
        m.header.delta = true;
        for id in ["a", "b"] {
            m.def(Line::Node(testkit::node(id)));
        }
        let st = |x: f64| testkit::placed(math::translation([x, 0.0, 0.0]));
        m.sample(Sample {
            nodes: Some([("a".into(), st(1.0)), ("b".into(), st(2.0))].into()),
            lights: Some(vec![]),
            ..testkit::at(0.0)
        });
        m.sample(Sample { nodes: Some([("b".into(), st(3.0))].into()), ..testkit::at(0.1) });
        m.sample(testkit::at(0.2));
        let f = m.build();
        for (i, b) in [(1, 3.0), (2, 3.0)] {
            let n = f.samples[i].nodes.as_ref().unwrap();
            assert_eq!((n["a"].world[12], n["b"].world[12]), (1.0, b));
            assert_eq!(f.samples[i].lights, Some(vec![]));
        }
        assert_eq!(f.samples[2].ops, None);
    }

    #[test]
    fn cuts_fall_between_the_right_frames() {
        let mut m = Make::frames([10.0, 10.0], 30.0, 0.2, |_, t| testkit::at(t));
        m.header.cuts = vec![0.0333, 0.1001];
        let f = m.build();
        assert_eq!((0..6).map(|i| f.cut_after(i)).collect::<Vec<_>>(), [true, false, true, false, false, false]);
    }

    #[test]
    fn what_is_written_is_read_back() {
        let mut r = Rng(9);
        for _ in 0..60 {
            let lines = testkit::random_lines(&mut r);
            let mut out = Vec::new();
            write_lines(&mut out, &lines).unwrap();
            let a = Film::read(&out[..]).unwrap();
            assert_eq!(a, Film::from_lines(lines).unwrap());
        }
        let bad = Line::Sample(Sample {
            ops: Some(vec![testkit::fill("a", [f64::NAN, 0.0, 1.0, 1.0], [0.0; 4])]),
            ..testkit::at(0.0)
        });
        assert!(write_lines(&mut Vec::new(), &[bad]).unwrap_err().to_string().contains("finite"));
    }

    #[test]
    fn broken_text_never_panics() {
        let mut r = Rng(10);
        let mut out = Vec::new();
        write_lines(&mut out, &testkit::random_lines(&mut r)).unwrap();
        for _ in 0..3000 {
            let mut b = out.clone();
            for _ in 0..1 + r.below(3) {
                let i = r.below(b.len());
                match r.below(3) {
                    0 => b[i] = b"0123456789-,:[]{}\"en\n"[r.below(21)],
                    1 => b.truncate(i.max(1)),
                    _ => {
                        b.remove(i);
                    }
                }
            }
            if let Err(e) = Film::read(&b[..]) {
                assert!(!e.message.is_empty());
            }
        }
    }
}
