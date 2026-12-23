//! What several checks share: the time window of a promise, the drawn parts of a subject, what one camera sees,
//! polygon clipping, distances between boxes, and the report of a fault that lasts for several samples.
use crate::raster::{self, Shape, Weld};
use film_core::{
    contract::*,
    film::Film,
    math::{self, cross, dot, len, noise, scale, sub, Plane, Pose, Projector},
    model::{Camera, ClipZ, Mat4, Material, Mesh, NodeState, Rect, Sampling, Solid, V3},
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

// ---------- time ----------
/// True when sample i shows a moment of the window. With one sample per frame, the frame that starts at "to" is after it.
pub fn during(film: &Film, i: usize, from: Option<f64>, to: Option<f64>) -> bool {
    let (t, slack) = (film.samples[i].t, 0.01 / film.header.fps);
    let ends = if film.header.sampling == Sampling::Sparse { slack } else { -slack };
    from.is_none_or(|a| t >= a - slack) && to.is_none_or(|b| t < b + ends)
}

/// One sample that shows a fault.
#[derive(Debug, Clone)]
pub struct Hit {
    pub i: usize,
    pub measured: f64,
    pub limit: f64,
    pub unit: &'static str,
    /// largest error of measured
    pub bound: f64,
    pub bbox: Option<Rect>,
    pub message: String,
}

/// Joins hits at neighbouring samples of one shot into findings. The worst sample speaks for all.
/// A frame lasts to the next one. In a sparse film only the samples themselves are proven, so a span ends at one.
pub fn report(film: &Film, out: &mut Out, law: &'static Law, level: Level, id: &str, hits: Vec<Hit>) {
    let mut start = 0;
    for k in 0..hits.len() {
        let last = hits[k].i;
        if hits.get(k + 1).is_some_and(|n| n.i == last + 1 && !film.cut_after(last)) {
            continue;
        }
        let mut run = &hits[start..=k];
        start = k + 1;
        let over = |h: &Hit| (h.measured - h.limit).abs();
        // a sample on the limit itself does not make a fault longer
        let clear = |h: &Hit| over(h) > h.bound;
        if let (Some(a), Some(b)) = (run.iter().position(clear), run.iter().rposition(clear)) {
            run = &run[a..=b];
        }
        let last = run[run.len() - 1].i;
        // the first of the worst ones
        let worst = run.iter().fold(&run[0], |w, h| if over(h) > over(w) { h } else { w });
        let holds = film.header.sampling == Sampling::Frames || last + 1 == film.samples.len();
        out.push(Finding {
            check: law.id,
            level,
            from: film.samples[run[0].i].t,
            to: if holds { film.hold(last).1 } else { film.samples[last].t },
            line: film.lines[run[0].i],
            seen: vec![Seen { id: id.to_string(), t: film.samples[worst.i].t, bbox: worst.bbox }],
            measured: worst.measured,
            limit: worst.limit,
            unit: worst.unit,
            bound: worst.bound,
            basis: Basis::Sample,
            message: if run.iter().all(|h| h.measured == worst.measured) {
                worst.message.clone()
            } else {
                format!("{}, worst at {:.3} s", worst.message, film.samples[worst.i].t)
            },
            waived: None,
        });
    }
}

/// "0.200 to 0.500 s, 1.000 s" for a list of samples, cut short after three spans.
pub fn times(film: &Film, at: &[usize]) -> String {
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for &i in at {
        match spans.last_mut() {
            Some(l) if l.1 + 1 == i => l.1 = i,
            _ => spans.push((i, i)),
        }
    }
    let t = |i: usize| film.samples[i].t;
    let say = |s: &(usize, usize)| {
        if s.0 == s.1 {
            format!("{:.3} s", t(s.0))
        } else {
            format!("{:.3} to {:.3} s", t(s.0), t(s.1))
        }
    };
    let more = if spans.len() > 3 { format!(" and {} more times", spans.len() - 3) } else { String::new() };
    spans.iter().take(3).map(say).collect::<Vec<_>>().join(", ") + &more
}

// ---------- what is drawn ----------
/// A node that is drawn at one sample.
#[derive(Clone, Copy)]
pub struct Part<'a> {
    pub id: &'a str,
    pub state: &'a NodeState,
    /// they contain all of it; None when nobody said
    pub bounds: Option<[V3; 2]>,
    /// only when it is exactly the drawn surface
    pub mesh: Option<&'a Mesh>,
    pub material: Option<&'a Material>,
    pub solid: bool,
    /// it has a mesh, true or not
    pub meshed: bool,
}

/// The drawn nodes among ids at sample i. A node with neither mesh nor bounds is a group and draws nothing.
pub fn parts<'a>(film: &'a Film, i: usize, ids: &[&'a str]) -> Vec<Part<'a>> {
    let Some(states) = &film.samples[i].nodes else { return vec![] };
    ids.iter()
        .filter_map(|&id| {
            let (state, def) = (states.get(id).filter(|s| s.visible)?, film.nodes.get(id)?);
            let bounds = film.bounds(i, id);
            if bounds.is_none() && def.mesh.is_none() {
                return None;
            }
            let mesh = def.mesh.as_ref().and_then(|m| film.meshes.get(m));
            let material = def.material.as_ref().and_then(|m| film.materials.get(m));
            // a shader of the user's own may move the vertices
            let known = !material.is_some_and(|m| m.inexact);
            Some(Part {
                id,
                state,
                bounds,
                mesh: mesh.filter(|m| known && m.error == 0.0 && !state.deformed && !m.triangles.is_empty()),
                material,
                solid: def.solid == Solid::Box,
                meshed: def.mesh.is_some(),
            })
        })
        .collect()
}

impl Part<'_> {
    /// Corners of the bounds in the world.
    pub fn corners(&self) -> Option<[V3; 8]> {
        self.bounds.map(|b| math::corners(&self.state.world, &b))
    }
    /// Vertices of the true surface in the world, those of its triangles only. A solid box is its own surface.
    pub fn exact(&self) -> Option<Vec<V3>> {
        let m = match self.mesh {
            Some(m) => m,
            None if self.solid => return self.corners().map(|c| c.to_vec()),
            None => return None,
        };
        let mut used = vec![false; m.positions.len()];
        m.triangles.iter().flatten().for_each(|k| used[*k as usize] = true);
        let place = |(p, _): (&V3, &bool)| math::point(&self.state.world, *p);
        Some(m.positions.iter().zip(&used).filter(|x| *x.1).map(place).collect())
    }
}

impl Part<'_> {
    /// true when light passes, so that it hides nothing for certain
    pub fn see_through(&self) -> bool {
        self.state.opacity < 1.0 || self.material.is_some_and(|m| m.transparent)
    }
    /// true when it hides for certain what lies behind it: an opaque paint without holes, drawn with depth
    pub fn hides(&self) -> bool {
        self.material.is_some_and(|m| m.depth_test && m.depth_write && !m.holes && !m.inexact) && !self.see_through()
    }
    /// What it covers on the screen: its true surface, or else its bounds. sure says that it is there and hides.
    /// None when nothing is known, or the numbers are too large.
    pub fn shape(&self, eye: &Eye, welds: &Welds) -> Option<Shape> {
        let opaque = self.hides();
        if let Some(m) = self.mesh {
            let points: Vec<V3> = m.positions.iter().map(|p| math::point(&self.state.world, *p)).collect();
            // a face that looks away is not drawn, unless the material has two sides or is not known
            let one_side = self.material.is_some_and(|m| !m.double_sided);
            let culled = one_side.then(|| math::det3(&self.state.world) < 0.0);
            return raster::shape(eye, &points, &m.triangles, &welds.of(m), culled, opaque);
        }
        raster::shape(eye, &self.corners()?, &BOX_TRIANGLES, &welds.box_, None, opaque && self.solid && !self.meshed)
    }
}

/// The edges of the meshes of a film, each found when it is first asked for.
pub struct Welds {
    box_: Weld,
    meshes: RefCell<HashMap<String, Rc<Weld>>>,
}
impl Default for Welds {
    fn default() -> Welds {
        let corners = math::corners(&math::IDENTITY, &[[0.0; 3], [1.0; 3]]);
        Welds { box_: Weld::new(&corners, &BOX_TRIANGLES), meshes: RefCell::default() }
    }
}
impl Welds {
    fn of(&self, m: &Mesh) -> Rc<Weld> {
        if let Some(w) = self.meshes.borrow().get(&m.id) {
            return w.clone();
        }
        let w = Rc::new(Weld::new(&m.positions, &m.triangles));
        self.meshes.borrow_mut().insert(m.id.clone(), w.clone());
        w
    }
}

/// Where the light goes that makes the picture: to a point, or all in one direction.
pub enum Sight {
    To(V3),
    Along(V3),
}
impl Sight {
    /// None for a view that is neither a plain perspective nor a plain parallel one.
    pub fn new(eye: &Eye) -> Option<Sight> {
        let (p, pose) = (&eye.camera.proj, Pose::of_camera(eye.camera)?);
        let straight = p[12] == 0.0 && p[13] == 0.0 && p[15] == 0.0;
        let parallel = p[3] == 0.0 && p[7] == 0.0 && p[11] == 0.0 && p[8] == 0.0 && p[9] == 0.0;
        match (straight, parallel) {
            (true, _) => Some(Sight::To(pose.t)),
            (_, true) => Some(Sight::Along(math::rotate(pose.q, [0.0, 0.0, 1.0]))),
            _ => None,
        }
    }
}
/// True when a part can cover nothing of the subject: no line of sight from any of the points of the subject (or from
/// anything between them) comes through it.
///
/// A line of sight that starts on one side of a plane, or in it, and ends on that side does not cross the plane. So a face
/// whose plane has all points of the subject and the camera on one side is not in the way. The bounds of a part are convex
/// and hold all of it, so one plane between them and both ends of the line is enough.
///
/// stand: a subject that is only known by its bounds may stand on a surface that looks up: the way up, and how much of its
/// height may lie below the surface. Bounds from numbers of single precision lie below their floor by a rounding error too.
pub fn out_of_the_way(
    part: &Part,
    sight: &Sight,
    subject: &[V3],
    flat: &dyn Fn(V3, V3, f64) -> bool,
    stand: Option<(V3, f64)>,
) -> bool {
    let eps = |p: &[V3]| slack(subject).max(slack(p)).max(if let Sight::To(c) = sight { slack(&[*c]) } else { 0.0 });
    // are the camera and the subject on this side of the plane through o?
    let beyond = |o: V3, n: V3, eps: f64| {
        let to = match sight {
            Sight::To(c) => dot(sub(*c, o), n) > eps,
            Sight::Along(d) => dot(*d, n) > 1e-9,
        };
        let (mut least, mut most, mut on) = (f64::MAX, f64::MIN, 0);
        for p in subject {
            let h = dot(sub(*p, o), n);
            (least, most) = (least.min(h), most.max(h));
            on += (h <= eps) as usize;
        }
        let below = stand.map_or(eps, |(up, share)| {
            let sole = if dot(n, up) >= 0.5 { share * (most - least) } else { 0.0 };
            eps.max(sole).max(SINGLE * extent(subject))
        });
        // where a face of the subject lies in the plane itself, the two fight for the place
        to && least >= -below && (on < 3 || !flat(o, n, eps))
    };
    let face = |t: [V3; 3]| math::unit(cross(sub(t[1], t[0]), sub(t[2], t[0])));
    if let Some(c) = part.corners() {
        let (e, mid) = (eps(&c), math::lerp(c[0], c[7], 0.5));
        let clear = |t: &[u32; 3]| {
            let t = t.map(|k| c[k as usize]);
            face(t).is_some_and(|n| {
                let n = if dot(sub(mid, t[0]), n) > 0.0 { scale(n, -1.0) } else { n };
                beyond(t[0], n, e)
            })
        };
        // one of the two triangles of each side is enough
        if BOX_TRIANGLES.iter().step_by(2).any(clear) {
            return true;
        }
    }
    let Some(m) = part.mesh else { return false };
    let at: Vec<V3> = m.positions.iter().map(|p| math::point(&part.state.world, *p)).collect();
    let e = eps(&at);
    m.triangles.iter().all(|t| {
        let t = t.map(|k| at[k as usize]);
        // a triangle without an area covers nothing
        face(t).is_none_or(|n| beyond(t[0], n, e) || beyond(t[0], scale(n, -1.0), e))
    })
}

/// A few rounding steps of a number of single precision, 2^-24 each: what files and graphics cards store.
const SINGLE: f64 = 1e-6;

/// Triangles of a box whose corners are in the order of math::corners, counter-clockwise from outside.
pub const BOX_TRIANGLES: [[u32; 3]; 12] = [
    [0, 2, 3],
    [0, 3, 1],
    [4, 5, 7],
    [4, 7, 6],
    [0, 1, 5],
    [0, 5, 4],
    [2, 6, 7],
    [2, 7, 3],
    [0, 4, 6],
    [0, 6, 2],
    [1, 3, 7],
    [1, 7, 5],
];

// ---------- one camera ----------
pub struct Eye<'a> {
    pub camera: &'a Camera,
    pub to_frame: Projector,
    /// left, right, bottom, top, near, far
    pub planes: [Plane; 6],
}

pub const SIDES: [&str; 6] = [
    "beyond the left edge",
    "beyond the right edge",
    "below the bottom edge",
    "above the top edge",
    "before the near plane or behind the camera",
    "beyond the far plane",
];

impl<'a> Eye<'a> {
    pub fn new(film: &'a Film, i: usize) -> Option<Eye<'a>> {
        let camera = film.samples[i].camera.as_ref()?;
        let to_frame = Projector::new(camera, film.header.clip_z?, film.header.size);
        let good = to_frame.world_to_clip.iter().all(|x| x.is_finite());
        good.then(|| Eye { camera, to_frame, planes: to_frame.planes() })
    }
    /// The box around points on the screen, in pixels. None when one of them is not before the camera.
    pub fn rect(&self, points: &[V3]) -> Option<Rect> {
        let mut r = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for p in points {
            let q = self.to_frame.pixel(*p)?;
            r = [r[0].min(q[0]), r[1].min(q[1]), r[2].max(q[0]), r[3].max(q[1])];
        }
        (r[0] <= r[2]).then(|| [r[0], r[1], r[2] - r[0], r[3] - r[1]])
    }
    /// A side of the view that all points lie beyond, so nothing in their convex hull is seen.
    pub fn beyond(&self, points: &[V3], eps: f64) -> Option<usize> {
        [4, 5, 0, 1, 2, 3].into_iter().find(|k| points.iter().all(|p| self.planes[*k].distance(*p) < -eps))
    }
    /// Value above 0 before the near plane, linear in clip coordinates.
    pub fn past_near(&self, c: &[f64; 4]) -> f64 {
        match self.to_frame.clip_z {
            ClipZ::NegOneOne => c[2] + c[3],
            ClipZ::ZeroOne => c[2],
            ClipZ::Reversed => c[3] - c[2],
        }
    }
    pub fn before_far(&self, c: &[f64; 4]) -> f64 {
        match self.to_frame.clip_z {
            ClipZ::NegOneOne | ClipZ::ZeroOne => c[3] - c[2],
            ClipZ::Reversed => c[2],
        }
    }
    /// The box around points on the screen as left, top, right, bottom, and their range of depth after projection. None
    /// when one of them is not before the camera: then what lies between them may be anywhere.
    pub fn span(&self, points: &[V3]) -> Option<([f64; 4], (f64, f64))> {
        let (mut r, mut z) = ([f64::MAX, f64::MAX, f64::MIN, f64::MIN], (f64::MAX, f64::MIN));
        let sign = if self.to_frame.clip_z == ClipZ::Reversed { 1.0 } else { -1.0 };
        for p in points {
            let (q, c) = (self.to_frame.pixel(*p)?, self.to_frame.clip(*p));
            let near = sign * c[2] / c[3];
            r = [r[0].min(q[0]), r[1].min(q[1]), r[2].max(q[0]), r[3].max(q[1])];
            z = (z.0.min(near), z.1.max(near));
        }
        Some((r, z))
    }
    /// Distance in front of the camera, along its axis.
    pub fn depth(&self, p: V3) -> f64 {
        -math::point(&self.camera.view, p)[2]
    }
}

/// Finds pairs of boxes that are nowhere on the screen within so much depth of each other.
///
/// Let F be the height over a plane, with F <= 0 on all of box A. In clip space F is a linear form a x + b y + c z + e w, so
/// at one pixel two points differ in F / w by c times their difference in depth. When F > m w on all of box B, then their
/// depths differ by more than m / |c| at every pixel where both are seen. F - m w is linear too, so the corners decide, also
/// for a box that reaches behind the camera.
pub struct Apart {
    /// the point that the camera takes to (0, 0, 1, 0): c is its product with the plane
    z: [f64; 4],
    /// the row of the camera that gives w, and the least w that is drawn
    w: [f64; 4],
    least_w: f64,
}
impl Apart {
    /// None for a camera that this cannot be said of.
    pub fn new(eye: &Eye) -> Option<Apart> {
        let m = &eye.to_frame.world_to_clip;
        let w = math::row(m, 3);
        let flat = w[..3].iter().all(|x| *x == 0.0);
        let least_w = if flat { w[3] } else { eye.camera.near };
        // solve m z = (0, 0, 1, 0), with the largest pivot first
        let mut a: [[f64; 5]; 4] = std::array::from_fn(|i| {
            let r = math::row(m, i);
            [r[0], r[1], r[2], r[3], (i == 2) as u8 as f64]
        });
        for k in 0..4 {
            let best = (k..4).fold(k, |b, i| if a[i][k].abs() > a[b][k].abs() { i } else { b });
            a.swap(k, best);
            let pivot = a[k];
            if pivot[k] == 0.0 {
                return None;
            }
            for (_, row) in a.iter_mut().enumerate().filter(|(i, _)| *i != k) {
                let f = row[k] / pivot[k];
                (0..5).for_each(|j| row[j] -= f * pivot[j]);
            }
        }
        let z = std::array::from_fn(|k| a[k][4] / a[k][k]);
        let good = least_w > 0.0 && z.iter().all(|x: &f64| x.is_finite());
        good.then_some(Apart { z, w, least_w })
    }
    /// true: nowhere on the screen are they within this much depth. The corners as math::corners gives them.
    pub fn by(&self, a: &[V3; 8], b: &[V3; 8], limit: f64) -> bool {
        let eps = 1e3 * noise(extent(a).max(extent(b)));
        let beyond = |a: &[V3; 8], b: &[V3; 8]| {
            let mid = math::lerp(a[0], a[7], 0.5);
            // one of the two triangles of each side is enough
            BOX_TRIANGLES.iter().step_by(2).any(|t| {
                let t = t.map(|k| a[k as usize]);
                let Some(n) = math::unit(cross(sub(t[1], t[0]), sub(t[2], t[0]))) else { return false };
                [n, scale(n, -1.0)].into_iter().any(|n| {
                    let d = dot(t[0], n);
                    if dot(mid, n) > d + eps {
                        return false;
                    }
                    let c = self.z[0] * n[0] + self.z[1] * n[1] + self.z[2] * n[2] - self.z[3] * d;
                    let m = limit * c.abs() * (1.0 + 1e-6) + 2.0 * eps / self.least_w;
                    b.iter().all(|p| {
                        let w = self.w[0] * p[0] + self.w[1] * p[1] + self.w[2] * p[2] + self.w[3];
                        dot(*p, n) - d - m * w > eps
                    })
                })
            })
        };
        beyond(a, b) || beyond(b, a)
    }
}

pub fn extent(points: &[V3]) -> f64 {
    points.iter().fold(0.0, |m, p| m.max(math::max_abs(p)))
}

// ---------- polygons ----------
/// The part of a convex polygon where f >= 0. f must be linear along each edge.
pub fn cut<const N: usize>(poly: &[[f64; N]], f: impl Fn(&[f64; N]) -> f64) -> Vec<[f64; N]> {
    let mut o = Vec::with_capacity(poly.len() + 1);
    for (k, a) in poly.iter().enumerate() {
        let b = &poly[(k + 1) % poly.len()];
        let (u, v) = (f(a), f(b));
        if u >= 0.0 {
            o.push(*a);
        }
        if (u >= 0.0) != (v >= 0.0) {
            let s = u / (u - v);
            o.push(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * s));
        }
    }
    o
}

pub fn area(poly: &[[f64; 2]]) -> f64 {
    let Some(o) = poly.first() else { return 0.0 };
    let twice: f64 =
        poly.windows(2).map(|w| (w[0][0] - o[0]) * (w[1][1] - o[1]) - (w[1][0] - o[0]) * (w[0][1] - o[1])).sum();
    (twice / 2.0).abs()
}

// ---------- boxes ----------
/// A box as a pose, with its middle and half size in the turned space of the node.
#[derive(Clone, Copy)]
pub struct Block {
    pub pose: Pose,
    pub mid: V3,
    pub half: V3,
}
impl Block {
    /// None when the matrix has shear.
    pub fn new(world: &Mat4, b: &[V3; 2]) -> Option<Block> {
        let pose = Pose::split(world)?;
        let half = scale(sub(b[1], b[0]), 0.5);
        let mid = math::hadamard(pose.s, math::add(b[0], half));
        Some(Block { pose, mid, half: math::hadamard(pose.s, half).map(f64::abs) })
    }
    /// p seen from the middle of the box, along its axes, in world lengths
    pub fn local(&self, p: V3) -> V3 {
        sub(math::rotate(math::quat_inv(self.pose.q), sub(p, self.pose.t)), self.mid)
    }
    pub fn world(&self, q: V3) -> V3 {
        math::add(self.pose.t, math::rotate(self.pose.q, math::add(q, self.mid)))
    }
    /// Signed distance, under 0 inside.
    pub fn distance(&self, p: V3) -> f64 {
        math::box_distance(self.local(p), self.half)
    }
    #[cfg(test)]
    fn closest(&self, p: V3) -> V3 {
        let q = self.local(p);
        self.world([0, 1, 2].map(|i| q[i].clamp(-self.half[i], self.half[i])))
    }
    /// The axis of the face that p lies over: where p stands out most, or is least deep.
    pub fn face(&self, p: V3) -> usize {
        let q = self.local(p);
        let out = |i: usize| q[i].abs() - self.half[i];
        (0..3).fold(0, |m, i| if out(i) > out(m) { i } else { m })
    }
}

/// Two boxes given by their matrices, shear allowed. Above 0: how far they must be moved to come free (the least
/// overlap over the 15 axes on which two boxes can be separated: 3 + 3 face normals and 9 cross products of edges).
/// Under 0: they are apart, and the distance is at least that.
///
/// Why 15 axes are enough: the overlap along a unit direction n is h(n), the support of the Minkowski difference
/// A - B in that direction. The least h over all n is the distance from 0 to the nearest face of that polytope, and
/// each of its face normals is a face normal of A or of B, or the cross product of an edge of each.
pub fn overlap(a: &Mat4, ab: &[V3; 2], b: &Mat4, bb: &[V3; 2]) -> Option<f64> {
    let (ia, ib) = (math::inverse(a)?, math::inverse(b)?);
    let (ca, cb) = (math::corners(a, ab), math::corners(b, bb));
    let normals = |m: &Mat4| [0, 1, 2].map(|i| math::row(m, i)).map(|r| [r[0], r[1], r[2]]);
    let mut axes: Vec<V3> = normals(&ia).into_iter().chain(normals(&ib)).filter_map(math::unit).collect();
    for i in 0..3 {
        for j in 0..3 {
            let (x, y) = (math::unit(math::column(a, i))?, math::unit(math::column(b, j))?);
            let n = cross(x, y);
            // edges that are nearly parallel give no new axis
            if len(n) > 1e-6 {
                axes.extend(math::unit(n));
            }
        }
    }
    let span =
        |c: &[V3; 8], n: V3| c.iter().map(|p| dot(*p, n)).fold((f64::MAX, f64::MIN), |s, x| (s.0.min(x), s.1.max(x)));
    let along = |n: &V3| {
        let (p, q) = (span(&ca, *n), span(&cb, *n));
        (p.1 - q.0).min(q.1 - p.0)
    };
    axes.iter().map(along).reduce(f64::min).filter(|d| d.is_finite())
}

/// The distance between two boxes that are apart. The closest points of two convex bodies with flat faces are a corner
/// and a point of the other body, or lie inside an edge of each: all of these pairs are tried.
pub fn apart(a: &Block, b: &Block) -> f64 {
    let corners = |x: &Block| {
        [0, 1, 2, 3, 4, 5, 6, 7usize].map(|k| {
            let s = |i: usize| if k >> i & 1 == 1 { x.half[i] } else { -x.half[i] };
            x.world([s(0), s(1), s(2)])
        })
    };
    let (p, q) = (corners(a), corners(b));
    let mut best = p.iter().map(|c| b.distance(*c)).chain(q.iter().map(|c| a.distance(*c))).fold(f64::MAX, f64::min);
    let edges = || (0..8usize).flat_map(|k| (0..3).map(move |i| (k, k | 1 << i))).filter(|e| e.0 != e.1);
    for (i, j) in edges() {
        let (o, u) = (p[i], sub(p[j], p[i]));
        for (k, l) in edges() {
            let (r, v) = (q[k], sub(q[l], q[k]));
            // the two feet of the common normal of both lines
            let w = sub(o, r);
            let (uu, uv, vv, uw, vw) = (dot(u, u), dot(u, v), dot(v, v), dot(u, w), dot(v, w));
            let d = uu * vv - uv * uv;
            if d <= 1e-12 * uu * vv {
                continue; // parallel: a corner is as close
            }
            let (s, t) = ((uv * vw - vv * uw) / d, (uu * vw - uv * uw) / d);
            if (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t) {
                best = best.min(len(sub(math::add(o, scale(u, s)), math::add(r, scale(v, t)))));
            }
        }
    }
    best
}

/// Closest point of a triangle to p, and whether it lies inside the face and not on its rim.
pub fn closest_on_triangle(p: V3, t: [V3; 3]) -> (V3, bool) {
    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    if let Some(n) = math::unit(n) {
        let q = sub(p, scale(n, dot(sub(p, t[0]), n)));
        if (0..3).all(|k| dot(cross(sub(t[(k + 1) % 3], t[k]), sub(q, t[k])), n) > 0.0) {
            return (q, true);
        }
    }
    let mut best = (t[0], f64::MAX);
    for k in 0..3 {
        let (a, d) = (t[k], sub(t[(k + 1) % 3], t[k]));
        let l = dot(d, d);
        let s = if l > 0.0 { (dot(sub(p, a), d) / l).clamp(0.0, 1.0) } else { 0.0 };
        let q = math::add(a, scale(d, s));
        if len(sub(p, q)) < best.1 {
            best = (q, len(sub(p, q)))
        }
    }
    (best.0, false)
}

/// True when a mesh has an inside and an outside: each edge is used once in each direction, and the volume is over 0.
pub fn closed(m: &Mesh) -> bool {
    // the pole of a ball is often a ring of points that differ in their last digit
    let grid = 1e-7 * extent(&m.positions).max(1e-300);
    let place = |k: u32| m.positions[k as usize].map(|x| (x / grid).round() as i64);
    let mut edges = std::collections::HashMap::new();
    let mut volume = 0.0;
    for t in &m.triangles {
        for k in 0..3 {
            let (a, b) = (place(t[k]), place(t[(k + 1) % 3]));
            if a == b {
                continue;
            }
            let (key, way) = if a < b { ((a, b), 1i64) } else { ((b, a), -1) };
            *edges.entry(key).or_insert(0i64) += way;
        }
        let [a, b, c] = t.map(|k| m.positions[k as usize]);
        volume += dot(a, cross(b, c));
    }
    volume > 0.0 && edges.values().all(|n| *n == 0)
}

/// The rounding allowance for lengths among these points.
pub fn slack(points: &[V3]) -> f64 {
    noise(extent(points))
}

#[cfg(test)]
mod tests {
    use super::*;
    use film_core::testkit::Rng;

    fn pose(r: &mut Rng, far: f64) -> Pose {
        let s = [0; 3].map(|_| r.range(0.5, 1.5));
        Pose { t: r.point(far), q: math::quat_axis(r.point(1.0), r.range(0.0, 6.0)), s }
    }

    #[test]
    fn cutting_keeps_the_area() {
        let mut r = Rng(5);
        for _ in 0..500 {
            let tri: Vec<[f64; 2]> = (0..3).map(|_| [r.range(-1.0, 1.0), r.range(-1.0, 1.0)]).collect();
            let (a, b, c) = (r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-0.5, 0.5));
            let f = |p: &[f64; 2]| a * p[0] + b * p[1] + c;
            let (one, two) = (cut(&tri, f), cut(&tri, |p| -f(p)));
            assert!((area(&one) + area(&two) - area(&tri)).abs() < 1e-12);
            assert!(one.iter().all(|p| f(p) > -1e-12));
        }
    }

    #[test]
    fn the_distance_between_boxes_is_the_least() {
        let (mut r, mut n) = (Rng(6), 0);
        for _ in 0..600 {
            let b = [[-1.0, -0.5, -0.3], [0.6, 0.5, 0.9]];
            let (p, q) = (pose(&mut r, 2.5).matrix(), pose(&mut r, 2.5).matrix());
            let (x, y) = (Block::new(&p, &b).unwrap(), Block::new(&q, &b).unwrap());
            let o = overlap(&p, &b, &q, &b).unwrap();
            if o >= 0.0 {
                continue;
            }
            n += 1;
            let d = apart(&x, &y);
            assert!(d >= -o - 1e-9, "closer than a separating plane allows: {d} {o}");
            // going to and fro between the boxes comes down to the distance from above
            let mut at = x.world([0.0; 3]);
            let mut least = f64::MAX;
            for _ in 0..3000 {
                let to = y.closest(at);
                at = x.closest(to);
                least = least.min(len(sub(at, to)));
            }
            assert!(d <= least + 1e-9 && least - d < 2e-3, "{d} {least}");
        }
        assert!(n > 200);
    }

    #[test]
    fn the_closest_point_of_a_triangle_is_the_closest() {
        let mut r = Rng(7);
        for _ in 0..300 {
            let (t, p) = ([r.point(1.0), r.point(1.0), r.point(1.0)], r.point(2.0));
            let (q, _) = closest_on_triangle(p, t);
            let d = len(sub(p, q));
            let mut best = f64::MAX;
            for i in 0..=60 {
                for j in 0..=60 - i {
                    let (u, v) = (i as f64 / 60.0, j as f64 / 60.0);
                    let e = |k: usize| t[0][k] + (t[1][k] - t[0][k]) * u + (t[2][k] - t[0][k]) * v;
                    best = best.min(len(sub(p, [e(0), e(1), e(2)])));
                }
            }
            assert!(d <= best + 1e-12 && best - d < 0.05, "{d} {best}");
        }
    }
}
