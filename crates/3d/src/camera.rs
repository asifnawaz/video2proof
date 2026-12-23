//! Checks on the camera itself: cam.near, cam.solid, cam.roll, cam.jerk.
//! cam.solid is the worked example: a law decided by the certified solver, a good and a bad film, and a property test.
use crate::geom::*;
use film_core::{
    contract::*,
    math::{self, len, noise, sub, Path, Pose},
    model::{Camera, Mat4, Sampling, Solid, V3},
    solve::{merge, positive_spans},
};

/// The checks of this file.
pub fn checks() -> Vec<Box<dyn Check>> {
    vec![Box::new(InSolid), Box::new(NearCut), Box::new(Roll), Box::new(Jerk)]
}

static SOLID: Law = Law {
    id: "cam.solid",
    title: "Camera outside solids",
    law: "The camera is never inside a solid, and does not pass through one between two frames.",
    grade: Level::Fail,
    needs: &[Need::Camera, Need::Nodes],
    params: &[Param {
        name: "depth",
        default: 0.0,
        unit: "m",
        source: "physical fact: a camera has no place inside a solid",
    }],
    proof:
        "At a sample the camera is put into the local space of the box and compared with its six faces. Between two \
        samples the signed distance to the box changes no faster than v_cam + v + w D + e (|c| + |b|), the speeds of \
        camera and box on the assumed path, so each cell of time is settled by its midpoint or split. The error of a \
        depth is rounding, 1e-9 of the largest coordinate.",
    limits: "Only nodes marked solid are tested, and only as boxes. A node whose matrix has shear is tested at the \
        samples alone. Nothing is tested across a cut.",
    fix: "move the camera path around the solid, or take the mark solid off a thing that is hollow. If the picture cuts there, declare the cut (cuts in the header, or cut(t) of the recorder)",
};

struct InSolid;

/// How deep p lies in the box, in units: the distance to the nearest face. None when it is not inside.
fn depth(world: &Mat4, bounds: &[V3; 2], p: V3) -> Option<f64> {
    let inv = math::inverse(world)?;
    let q = math::point(&inv, p);
    (0..3)
        .map(|i| {
            // a face is a plane; its distance is the local gap over the length of the row
            let r = math::row(&inv, i);
            (q[i] - bounds[0][i]).min(bounds[1][i] - q[i]) / len([r[0], r[1], r[2]])
        })
        .reduce(f64::min)
        .filter(|d| *d > 0.0)
}

/// Camera and box on the way from one sample to the next.
struct Way {
    cam: Path,
    node: Path,
    /// middle and half size of the box in the node
    mid: V3,
    half: V3,
}
impl Way {
    fn new(cams: [&Camera; 2], worlds: [&Mat4; 2], b: &[V3; 2], h: f64) -> Option<Way> {
        let cam = Path::new(Pose::of_camera(cams[0])?, Pose::of_camera(cams[1])?, h);
        let node = Path::new(Pose::split(worlds[0])?, Pose::split(worlds[1])?, h);
        let half = math::scale(sub(b[1], b[0]), 0.5);
        Some(Way { cam, node, mid: math::add(b[0], half), half })
    }
    /// Above 0 inside the box: minus the signed distance.
    fn inside(&self, u: f64) -> f64 {
        let n = self.node.at(u);
        let p = math::rotate(math::quat_inv(n.q), sub(self.cam.at(u).t, n.t));
        let half = math::hadamard(n.s, self.half).map(f64::abs);
        -math::box_distance(sub(p, math::hadamard(n.s, self.mid)), half)
    }
    /// A proven bound on the change of inside() per second (docs/DESIGN.md, section 3).
    fn lip(&self) -> f64 {
        let far = |u: f64| len(sub(self.cam.at(u).t, self.node.at(u).t));
        let reach = far(0.0).max(far(1.0));
        self.cam.v() + self.node.v() + self.node.w() * reach + self.node.e() * (len(self.mid) + len(self.half))
    }
}

impl Check for InSolid {
    fn law(&self) -> &'static Law {
        &SOLID
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let metres = film.header.metres_per_unit;
        let limit = cx.param(&SOLID, "depth") / metres;
        for id in film.nodes.iter().filter(|n| n.1.solid == Solid::Box).map(|n| n.0) {
            let state = |i: usize| {
                let s = film.samples[i].nodes.as_ref()?.get(id).filter(|s| s.visible)?;
                Some((film.samples[i].camera.as_ref()?, &s.world, film.bounds(i, id)?))
            };
            let mut spans: Vec<(f64, f64)> = Vec::new();
            let mut open: Vec<(f64, f64)> = Vec::new();
            // depth, time, sample, and whether a sample shows it
            let mut seen: Vec<(f64, f64, usize, bool)> = Vec::new();
            let (mut size, mut tested) = (0.0f64, false);
            for i in 0..film.samples.len() {
                let Some((cam, world, bounds)) = state(i) else { continue };
                let Some(pose) = Pose::of_camera(cam) else { continue };
                tested = true;
                size = size.max(math::max_abs(&pose.t)).max(math::max_abs(&math::corners(world, &bounds).concat()));
                let (t, end) = film.hold(i);
                if let Some(d) = depth(world, &bounds, pose.t).filter(|d| *d > limit + noise(size)) {
                    // a frame lasts to the next one; in a sparse film the way there is looked at below
                    let last = i + 1 == film.samples.len();
                    spans.push((t, if last || film.header.sampling == Sampling::Frames { end } else { t }));
                    seen.push((d, t, i, true));
                }
                let next = if i + 1 < film.samples.len() && !film.cut_after(i) { state(i + 1) } else { None };
                let Some((cam2, world2, bounds2)) = next else { continue };
                if bounds != bounds2 {
                    continue; // the box changes shape: only its samples count
                }
                let h = end - t;
                let Some(way) = Way::new([cam, cam2], [world, world2], &bounds, h) else { continue };
                let f = |x: f64| way.inside((x - t) / h) - limit;
                let (tol, eps) = (1e-3 / film.header.fps, noise(size));
                let small = 1e-7 * size.max(1e-3);
                let mut r = positive_spans(&f, way.lip(), t, end, tol, small, eps);
                // a path that grazes the box stays open for longer than an edge: look closer there. A camera that
                // slides exactly on a face cannot be settled by any tolerance
                let mut left = Vec::new();
                for o in merge(std::mem::take(&mut r.open), eps) {
                    if o.1 - o.0 > 3.0 * tol && f((o.0 + o.1) / 2.0).abs() > 10.0 * eps {
                        let fine = positive_spans(&f, way.lip(), o.0, o.1, tol / 100.0, small, eps);
                        r.yes.extend(fine.yes);
                        left.extend(fine.open);
                    } else {
                        left.push(o);
                    }
                }
                for s in &r.yes {
                    let mid = (s.0 + s.1) / 2.0;
                    seen.push((f(mid) + limit, mid, i, false));
                }
                // the edges of a span are always open; anything else that is open is a doubt
                let at_yes = |o: &(f64, f64)| r.yes.iter().any(|y| o.0 <= y.1 + tol && o.1 >= y.0 - tol);
                let at_sample = |o: &(f64, f64)| seen.iter().any(|s| s.3 && s.1 >= o.0 - tol && s.1 <= o.1 + tol);
                let edge = |o: &(f64, f64)| o.1 - o.0 <= 3.0 * tol && (at_yes(o) || at_sample(o));
                open.extend(merge(left, eps).into_iter().filter(|o| !edge(o)));
                spans.extend(r.yes);
            }
            if tested {
                out.tested();
            }
            for (from, to) in merge(open, 2.5e-3 / film.header.fps) {
                out.unsure(format!(
                    "the camera touches solid \"{id}\" from {from:.3} to {to:.3} s; inside or not cannot be settled"
                ));
            }
            for (from, to) in merge(spans, 2.5e-3 / film.header.fps) {
                let mine = seen.iter().filter(|s| s.1 >= from - 1e-9 && s.1 <= to + 1e-9);
                let Some(worst) = mine.clone().max_by(|a, b| a.0.total_cmp(&b.0)) else { continue };
                // a sample that shows it is better evidence than the way between two
                let shown = mine.clone().filter(|s| s.3).max_by(|a, b| a.0.total_cmp(&b.0));
                let (d, at, i, _) = *shown.unwrap_or(worst);
                let first = mine.map(|s| s.2).min().unwrap_or(i);
                let how = if shown.is_some() { "is inside" } else { "passes through" };
                out.push(Finding {
                    check: SOLID.id,
                    level: Level::Fail,
                    from,
                    to,
                    line: film.lines[first],
                    seen: vec![Seen { id: format!("node:{id}"), t: at, bbox: None }],
                    measured: d * metres,
                    limit: limit * metres,
                    unit: "m",
                    bound: noise(size) * metres,
                    basis: if shown.is_some() { Basis::Sample } else { Basis::Between },
                    message: format!(
                        "the camera {how} solid \"{id}\", {:.3} m from its nearest face at {at:.3} s",
                        d * metres
                    ),
                    waived: None,
                });
            }
        }
        if out.tested == 0 {
            out.skip("no node is marked solid");
        }
    }
}

// ---------- cam.near ----------
static NEAR: Law = Law {
    id: "cam.near",
    title: "Nothing cut by the near plane",
    law: "The near plane does not cut the surface of a subject inside the picture.",
    grade: Level::Fail,
    needs: &[Need::Camera, Need::Nodes, Need::Meshes],
    params: &[Param {
        name: "cut",
        default: 0.01,
        unit: "share",
        source: "choice: a hole with a rim of 1 percent of the frame height is seen",
    }],
    proof: "A triangle with corners on both sides of the near plane is drawn on one side of a line only. The line is \
        straight in clip space, and its part in the frame is cut out exactly. Nothing drawn can lie before the near \
        plane, so nothing covers the hole. In a closed mesh the inner side of the line is inside the body, so the front \
        of the body is missing there, whichever way the cut triangle faces; in an open mesh only triangles that are \
        drawn count. The lengths of all such lines of a node are added up.",
    limits: "Only true meshes. A subject known by its bounds only is UNSURE when they reach the near plane inside the \
        picture. When the camera is so deep in a thing that the \
        rim lies outside the picture, only cam.solid finds it. Things that are no subject are INFO, since a wall may be cut on purpose. In an open mesh, \
        faces that look away count only on a material with two sides.",
    fix: "move the camera back, or make near smaller",
};
struct NearCut;

/// Length of the rim that the near plane leaves on a part, as a share of the frame height.
fn rim(eye: &Eye, p: &Part, closed: bool) -> f64 {
    let Some(m) = p.mesh else { return 0.0 };
    let clip: Vec<[f64; 4]> = m.positions.iter().map(|q| eye.to_frame.clip(math::point(&p.state.world, *q))).collect();
    let mirrored = math::det3(&p.state.world) < 0.0;
    let two_sides = closed || p.material.is_some_and(|m| m.double_sided);
    let wide = eye.to_frame.size[0] / eye.to_frame.size[1];
    let mut sum = 0.0;
    for t in &m.triangles {
        let v = t.map(|k| clip[k as usize]);
        let d = v.map(|c| eye.past_near(&c));
        let front = d.map(|d| d >= 0.0);
        if front == [true; 3] || front == [false; 3] {
            continue;
        }
        let flat = |c: &[f64; 4]| [c[0], c[1], c[3]];
        let left = math::dot(flat(&v[0]), math::cross(flat(&v[1]), flat(&v[2]))) > 0.0;
        if left == mirrored && !two_sides {
            continue;
        }
        // the two points where the edges meet the near plane
        let mut line: Vec<[f64; 4]> = Vec::with_capacity(2);
        for k in 0..3 {
            let (a, b, u, w) = (v[k], v[(k + 1) % 3], d[k], d[(k + 1) % 3]);
            if (u >= 0.0) != (w >= 0.0) {
                let s = u / (u - w);
                line.push([0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * s));
            }
        }
        let [a, b] = [line[0], line[1]];
        // the part of it inside the four sides
        let sides = |c: &[f64; 4]| [c[3] + c[0], c[3] - c[0], c[3] + c[1], c[3] - c[1]];
        let ends: Vec<(f64, f64)> = sides(&a).into_iter().zip(sides(&b)).collect();
        let Some((x, y)) = film_core::solve::all_positive_linear(&ends, 0.0, 1.0) else { continue };
        let at = |s: f64| {
            let c = [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * s);
            [c[0] / c[3] / 2.0 * wide, c[1] / c[3] / 2.0]
        };
        let (p, q) = (at(x), at(y));
        let l = (p[0] - q[0]).hypot(p[1] - q[1]);
        if l.is_finite() {
            sum += l
        }
    }
    sum
}

impl Check for NearCut {
    fn law(&self) -> &'static Law {
        &NEAR
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let limit = cx.param(&NEAR, "cut");
        let subjects: Vec<_> =
            film.intent.subjects.iter().filter_map(|s| Some((s, s.of.strip_prefix("node:")?))).collect();
        for id in film.nodes.keys() {
            let mine: Vec<_> = subjects.iter().filter(|s| film.within(id, s.1)).collect();
            let mut hits = [Vec::new(), Vec::new()];
            let (mut any, mut bad, mut closed) = (false, Vec::new(), None);
            for i in 0..film.samples.len() {
                let Some(eye) = Eye::new(film, i) else { continue };
                let Some(p) = parts(film, i, &[id]).pop().filter(|p| p.state.opacity > 0.0) else { continue };
                let subject = mine.iter().any(|s| during(film, i, s.0.from, s.0.to));
                // most things do not reach the near plane at all
                let far = p.corners().is_some_and(|c| {
                    let eps = slack(&c);
                    c.iter().all(|q| eye.planes[4].distance(*q) > eps) || eye.beyond(&c, eps).is_some()
                });
                any |= far || p.mesh.is_some();
                if far {
                    continue;
                }
                if p.mesh.is_none() {
                    if subject {
                        bad.push(i)
                    }
                    continue;
                }
                let whole = *closed.get_or_insert_with(|| p.mesh.is_some_and(crate::geom::closed));
                let cut = rim(&eye, &p, whole);
                if cut >= limit {
                    let share = cut * 100.0;
                    hits[subject as usize].push(Hit {
                        i,
                        measured: cut,
                        limit,
                        unit: "share",
                        bound: 1e-7,
                        bbox: None,
                        message: format!(
                            "the near plane cuts \"{id}\" open along {share:.1} percent of the frame height, {:.3} m \
                             before the camera",
                            eye.camera.near * film.header.metres_per_unit
                        ),
                    });
                }
            }
            if any {
                out.tested()
            }
            if !bad.is_empty() {
                let t = times(film, &bad);
                out.unsure(format!(
                    "node:{id}: its bounds reach the near plane, but its true surface is not in the film ({t})"
                ));
            }
            let [other, own] = hits;
            report(film, out, &NEAR, Level::Info, &format!("node:{id}"), other);
            report(film, out, &NEAR, Level::Fail, &format!("node:{id}"), own);
        }
    }
}

// ---------- cam.roll ----------
static ROLL: Law = Law {
    id: "cam.roll",
    title: "Camera level",
    law: "The camera stays level within max_roll_deg.",
    grade: Level::Fail,
    needs: &[Need::Camera, Need::Intent],
    params: &[Param {
        name: "steep_deg",
        default: 10.0,
        unit: "deg",
        source: "choice: a camera this close to straight up or down has no level",
    }],
    proof:
        "The roll is the angle between the right-hand axis of the camera and the horizontal: asin(right . up). It is \
        0 exactly when the horizon runs level through the middle of the picture. The error is that of a view matrix \
        that may be off square by 1e-4, under 0.012 degree.",
    limits: "Only when level is declared. Lines that lean because of perspective are not roll.",
    fix: "set the roll of the camera to 0, or give look_at the true up direction",
};
struct Roll;

impl Check for Roll {
    fn law(&self) -> &'static Law {
        &ROLL
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let Some(level) = &film.intent.level else { return out.skip("no level is declared") };
        let Some(up) = math::unit(film.header.up) else { return };
        let steep = cx.param(&ROLL, "steep_deg");
        let (mut hits, mut bad, mut id) = (Vec::new(), Vec::new(), "");
        for i in 0..film.samples.len() {
            let Some(camera) = &film.samples[i].camera else { continue };
            let Some(pose) = Pose::of_camera(camera) else { continue };
            let lean = |axis: V3| math::dot(math::rotate(pose.q, axis), up).clamp(-1.0, 1.0).asin().to_degrees();
            if lean([0.0, 0.0, -1.0]).abs() > 90.0 - steep {
                bad.push(i);
                continue;
            }
            out.tested();
            let roll = lean([1.0, 0.0, 0.0]).abs();
            if roll > level.max_roll_deg {
                id = &camera.id;
                hits.push(Hit {
                    i,
                    measured: roll,
                    limit: level.max_roll_deg,
                    unit: "deg",
                    bound: 0.012,
                    bbox: None,
                    message: format!("the camera leans by {roll:.2} degrees (limit {:.2})", level.max_roll_deg),
                });
            }
        }
        if !bad.is_empty() {
            let t = times(film, &bad);
            out.unsure(format!(
                "the camera looks within {steep:.0} degrees of straight up or down, where level means nothing ({t})"
            ));
        }
        report(film, out, &ROLL, Level::Fail, &format!("camera:{id}"), hits);
    }
}

// ---------- cam.jerk ----------
static JERK: Law = Law {
    id: "cam.jerk",
    title: "Smooth camera",
    law: "The camera does not change its acceleration at a stroke.",
    grade: Level::Info,
    needs: &[Need::Camera],
    params: &[
        Param { name: "move", default: 20.0, unit: "m/s2", source: "choice: twice the pull of gravity" },
        Param { name: "turn", default: 360.0, unit: "deg/s2", source: "choice" },
    ],
    proof: "Third differences of the place, and second differences of the turning speed, at samples. No law fixes a \
        limit for smooth movement, so this is INFO: at most the three largest jumps of each kind are listed.",
    limits: "Only for one sample per frame, and only within a shot. A shake made on purpose is listed too.",
    fix: "ease in and out with a curve whose second derivative does not jump, such as a quintic",
};
struct Jerk;

impl Check for Jerk {
    fn law(&self) -> &'static Law {
        &JERK
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        if film.header.sampling == Sampling::Sparse {
            return out.skip("needs one sample per frame");
        }
        let (fps, metres) = (film.header.fps, film.header.metres_per_unit);
        let poses: Vec<Option<Pose>> =
            film.samples.iter().map(|s| s.camera.as_ref().and_then(Pose::of_camera)).collect();
        let mut jumps: [Vec<(f64, usize)>; 2] = Default::default();
        for i in 3..poses.len() {
            if (i - 3..i).any(|k| film.cut_after(k)) {
                continue;
            }
            let [Some(a), Some(b), Some(c), Some(d)] = [poses[i - 3], poses[i - 2], poses[i - 1], poses[i]] else {
                continue;
            };
            out.tested();
            // a'' at c minus a'' at b
            let third = [0, 1, 2].map(|k| d.t[k] - 3.0 * c.t[k] + 3.0 * b.t[k] - a.t[k]);
            jumps[0].push((len(third) * fps * fps * metres, i - 1));
            let speed = |p: &Pose, q: &Pose| {
                let (axis, angle) = math::turn(p.q, q.q);
                math::rotate(p.q, math::scale(axis, angle.to_degrees()))
            };
            let (u, v, w) = (speed(&a, &b), speed(&b, &c), speed(&c, &d));
            jumps[1].push((len([0, 1, 2].map(|k| w[k] - 2.0 * v[k] + u[k])) * fps * fps, i - 1));
        }
        let kinds = [("move", "m/s2", "movement"), ("turn", "deg/s2", "turning")];
        for ((name, unit, word), mut list) in kinds.into_iter().zip(jumps) {
            let limit = cx.param(&JERK, name);
            list.retain(|j| j.0 > limit);
            list.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            let mut told: Vec<usize> = Vec::new();
            for (size, i) in list {
                // one kink shows in three differences in a row
                if told.len() == 3 || told.iter().any(|k| k.abs_diff(i) < 3) {
                    continue;
                }
                told.push(i);
                let text =
                    format!("the {word} of the camera jumps by {size:.0} {unit} in acceleration (limit {limit:.0})");
                let hit = Hit { i, measured: size, limit, unit, bound: 0.0, bbox: None, message: text };
                let id = film.samples[i].camera.as_ref().map_or("", |c| &c.id);
                report(film, out, &JERK, Level::Info, &format!("camera:{id}"), vec![hit]);
            }
        }
        if out.tested == 0 {
            out.skip("needs four frames in one shot");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::*;
    use film_core::{film::Film, model::*, testkit::*};

    const WALL: [V3; 2] = [[-2.0, 0.0, -0.05], [2.0, 3.0, 0.05]];
    fn look(eye: V3) -> Camera {
        camera(eye, math::add(eye, [0.0, 0.0, -1.0]), 50.0, 1.0)
    }
    fn film(sparse: bool, cam: impl Fn(f64) -> V3) -> Film {
        let mut m = Make::frames([1000.0, 1000.0], 10.0, 1.0, |_, t| Sample {
            camera: Some(look(cam(t))),
            nodes: Some([("wall".to_string(), placed(math::IDENTITY))].into()),
            ..at(t)
        });
        if sparse {
            m.header.sampling = Sampling::Sparse;
        }
        m.def(Line::Node(solid_box("wall", WALL)));
        m.build()
    }

    #[test]
    fn good_cam_solid() {
        for sparse in [true, false] {
            assert_eq!(go(InSolid, &film(sparse, |t| [0.0, 1.0, 5.0 - 4.0 * t])).verdict, Verdict::Pass);
            // through the open side beside the wall
            assert_eq!(go(InSolid, &film(sparse, |t| [2.5, 1.0, 5.0 - 10.0 * t])).verdict, Verdict::Pass);
        }
        let mut m = Make::frames([10.0, 10.0], 10.0, 1.0, |_, t| Sample { camera: Some(look([0.0; 3])), ..at(t) });
        assert_eq!(go(InSolid, &m.build()).verdict, Verdict::Skip, "no solid");
        // a cut may jump over a wall
        m.def(Line::Node(solid_box("wall", WALL)));
        for (i, s) in m.samples.iter_mut().enumerate() {
            s.camera = Some(look([0.0, 1.0, if i < 5 { 1.0 } else { -1.0 }]));
            s.nodes = Some([("wall".to_string(), placed(math::IDENTITY))].into());
        }
        assert_eq!(go(InSolid, &m.build()).verdict, Verdict::Fail);
        m.header.cuts = vec![0.5];
        assert_eq!(go(InSolid, &m.build()).verdict, Verdict::Pass);
    }

    #[test]
    fn bad_cam_solid() {
        // the camera stops inside the wall
        for sparse in [true, false] {
            let r = go(InSolid, &film(sparse, |t| [0.0, 1.0, (2.0 - 4.0 * t).max(0.02)]));
            assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
            let f = &r.findings[0];
            assert_eq!(f.basis, Basis::Sample);
            assert!((f.measured - 0.03).abs() < 1e-9 && f.to == 1.0, "{f:?}");
        }
        // it flies through between two frames: 1 unit a frame, a wall of 0.1 units, no frame inside
        let r = go(InSolid, &film(false, |t| [0.0, 1.0, 5.55 - 10.0 * t]));
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1));
        let f = &r.findings[0];
        assert_eq!(f.basis, Basis::Between);
        assert!((f.from - 0.55).abs() < 2e-4 && (f.to - 0.56).abs() < 2e-4, "{f:?}");
        assert_eq!(
            go(InSolid, &film(true, |t| [0.0, 1.0, 5.55 - 10.0 * t])).verdict,
            Verdict::Info,
            "sparse: not a proof"
        );
    }

    #[test]
    fn sliding_on_a_face_is_one_doubt() {
        let r = go(InSolid, &film(false, |t| [0.0, 3.0, t - 0.5]));
        assert_eq!((r.verdict, r.unsure.len()), (Verdict::Unsure, 1), "{:?}", r.unsure);
    }

    /// Random paths of a camera and a turning, growing box, looked at again in 2000 steps by a second method:
    /// eight corners, three edges, and a dot product with each.
    #[test]
    fn prop_cam_solid() {
        let (mut r, mut hit, mut miss, mut left_out) = (Rng(33), 0, 0, 0);
        for round in 0..1000 {
            let pose = |r: &mut Rng| {
                let s = [0; 3].map(|_| r.range(0.5, 1.5));
                Pose { t: r.point(1.0), q: math::quat_axis(r.point(1.0), r.range(0.0, 6.0)), s }
            };
            let b = [r.point(2.0), r.point(2.0)];
            let b =
                [[0, 1, 2].map(|i: usize| b[0][i].min(b[1][i]) - 0.05), [0, 1, 2].map(|i: usize| b[0][i].max(b[1][i]))];
            let (n0, n1, c0, c1) = (pose(&mut r), pose(&mut r), r.point(2.0), r.point(2.0));
            let fps = 10.0;
            let mut m = Make::frames([10.0, 10.0], fps, 0.2, |k, t| Sample {
                camera: Some(look(if k == 0 { c0 } else { c1 })),
                nodes: Some([("box".to_string(), placed(if k == 0 { n0 } else { n1 }.matrix()))].into()),
                ..at(t)
            });
            m.def(Line::Node(solid_box("box", b)));
            let got = go(InSolid, &m.build());
            // the slow way. Rotation by turning the start by a share of the whole turn about one world axis
            let (axis, angle) = math::turn(n0.q, n1.q);
            let axis = math::rotate(n0.q, axis);
            let gap = |u: f64| {
                let mix = |a: V3, b: V3| [0, 1, 2].map(|i| (1.0 - u) * a[i] + u * b[i]);
                let (t, s, c) = (mix(n0.t, n1.t), mix(n0.s, n1.s), mix(c0, c1));
                let place = |p: V3| {
                    let v = math::rotate(n0.q, [p[0] * s[0], p[1] * s[1], p[2] * s[2]]);
                    // Rodrigues' formula
                    let (sn, cs) = (angle * u).sin_cos();
                    let k = math::dot(axis, v) * (1.0 - cs);
                    let x = math::cross(axis, v);
                    [0, 1, 2].map(|i| t[i] + v[i] * cs + x[i] * sn + axis[i] * k)
                };
                let o = place(b[0]);
                let ends = [[b[1][0], b[0][1], b[0][2]], [b[0][0], b[1][1], b[0][2]], [b[0][0], b[0][1], b[1][2]]];
                ends.iter()
                    .map(|e| {
                        let edge = sub(place(*e), o);
                        let along = math::dot(sub(c, o), edge) / len(edge);
                        along.min(len(edge) - along)
                    })
                    .fold(f64::MAX, f64::min)
            };
            let best = (0..=2000).map(|k| gap(k as f64 / 2000.0)).fold(f64::MIN, f64::max);
            if best.abs() < 0.01 {
                left_out += 1; // 2000 steps could miss it
                continue;
            }
            assert_eq!(
                got.verdict,
                if best > 0.0 { Verdict::Fail } else { Verdict::Pass },
                "round {round}: {best} {got:?}"
            );
            if best > 0.0 {
                hit += 1
            } else {
                miss += 1
            }
            // every moment inside lies in a finding, and every moment of a finding is inside
            let last = 1.0 / fps;
            for k in 1..400 {
                let u = k as f64 / 400.0;
                let g = gap(u);
                // a span is proven on all of itself, and its ends are found to a thousandth of a frame
                let said =
                    |slack: f64| got.findings.iter().any(|f| f.from - slack <= u * last && u * last <= f.to + slack);
                // the first frame is held on screen to the second one
                let held = gap(0.0) > 1e-6;
                if g > 1e-3 {
                    assert!(said(2.0 * last / 1000.0), "round {round}: inside at {u}, not reported")
                } else if g < -1e-3 && !held {
                    assert!(!said(0.0), "round {round}: outside at {u}, but reported")
                }
            }
        }
        println!("cam.solid: {hit} paths through the box, {miss} beside it, {left_out} left out near the surface");
        assert!(hit > 150 && miss > 150 && left_out < 50);
    }

    #[test]
    fn scale_and_time() {
        let f = film(false, |t| [0.0, 1.0, 5.55 - 10.0 * t]);
        let (a, b, c) = (go(InSolid, &f), go(InSolid, &scaled(&f, 3.0)), go(InSolid, &shifted(&f, 7)));
        assert_eq!((a.verdict, b.verdict), (Verdict::Fail, Verdict::Fail));
        assert!((a.findings[0].from + 0.7 - c.findings[0].from).abs() < 2e-4 && c.findings.len() == 1);
        // in centimetres the same scene reports the same metres
        let mut cm = f.clone();
        cm.header.metres_per_unit = 0.01;
        assert!((go(InSolid, &cm).findings[0].measured * 100.0 - a.findings[0].measured).abs() < 1e-9);
    }

    /// a cube of 10 cm, and a camera that comes closer by 10 cm a frame; near is 0.1
    fn close(subjects_: bool, mesh: bool, end: f64) -> Film {
        let mut m = Make::frames([1000.0, 1000.0], 10.0, 1.0, |_, t| Sample {
            camera: Some(camera([0.0, 0.0, 1.0 + end - t], [0.0, 0.0, -9.0], 90.0, 1.0)),
            nodes: Some([("die".to_string(), placed(math::IDENTITY))].into()),
            ..at(t)
        });
        if mesh {
            body(&mut m, "die", half(0.05));
        } else {
            m.def(Line::Mesh(Mesh { error: 0.01, ..cube("die", half(0.05)) }));
            m.def(Line::Node(NodeDef { mesh: Some("die".into()), bounds: Some(half(0.06)), ..node("die") }));
        }
        if subjects_ {
            promise(&mut m, vec![subject("node:die")]);
        }
        m.build()
    }

    #[test]
    fn good_cam_near() {
        let r = go(NearCut, &close(true, true, 0.1));
        assert_eq!(r.verdict, Verdict::Pass, "stops 15 cm before the cube: {r:?}");
        assert_eq!(go(NearCut, &close(true, false, 0.1)).verdict, Verdict::Pass);
        // cut, but beside the picture
        let mut m = Make::frames([1000.0, 1000.0], 10.0, 0.1, |_, t| Sample {
            camera: Some(camera([0.3, 0.0, 0.1], [0.3, 0.0, -9.0], 90.0, 1.0)),
            nodes: Some([("die".to_string(), placed(math::IDENTITY))].into()),
            ..at(t)
        });
        body(&mut m, "die", half(0.05));
        promise(&mut m, vec![subject("node:die")]);
        assert_eq!(go(NearCut, &m.build()).verdict, Verdict::Pass);
    }

    #[test]
    fn bad_cam_near() {
        // at 0.9 s the near plane stands in the middle of the cube: a rim of 4 x 0.1 in a picture 0.2 high
        let r = go(NearCut, &close(true, true, 0.0));
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
        let f = &r.findings[0];
        assert!((f.from - 0.9).abs() < 1e-9 && (f.measured - 2.0).abs() < 1e-6, "{f:?}");
        assert_eq!(go(NearCut, &close(false, true, 0.0)).verdict, Verdict::Info, "no subject");
        assert_eq!(go(NearCut, &close(true, false, 0.0)).verdict, Verdict::Unsure, "only an outline is known");
        let mut cm = close(true, true, 0.0);
        cm.header.metres_per_unit = 0.01;
        assert_eq!(go(NearCut, &cm).findings[0].measured, f.measured, "a share has no unit");
        assert!((go(NearCut, &shifted(&close(true, true, 0.0), 3)).findings[0].from - 1.2).abs() < 1e-9);
    }

    /// Turned boxes close to the camera. The slow way walks along the line in which each face plane meets the near
    /// plane and counts the steps that lie in the face and in the picture.
    #[test]
    fn prop_cam_near() {
        let (mut r, mut bad, mut good, mut left_out) = (Rng(41), 0, 0, 0);
        for round in 0..600 {
            let (eye, to) = (r.point(0.4), r.point(3.0));
            let (fov, aspect) = (r.range(30.0, 90.0), r.range(0.5, 2.0));
            let Some(_) = math::look_at(eye, to, [0.0, 1.0, 0.0]) else { continue };
            let (view, pose) = (axes(eye, to, fov, aspect), turned(&mut r, 0.4));
            let b = half(r.range(0.05, 0.4));
            let world = pose.matrix();
            let mut m = Make::frames([1000.0 * aspect, 1000.0], 10.0, 0.1, |_, t| Sample {
                camera: Some(camera(eye, to, fov, aspect)),
                nodes: Some([("die".to_string(), placed(world))].into()),
                ..at(t)
            });
            body(&mut m, "die", b);
            promise(&mut m, vec![subject("node:die")]);
            let got = go(NearCut, &m.build());
            // the near plane is n . p = d
            let (n, near) = (view.ahead, 0.1);
            let d = math::dot(n, eye) + near;
            let mut rim = 0.0;
            for face in 0..6 {
                let (i, side) = (face / 2, face % 2);
                let fnormal = math::unit(math::column(&world, i)).unwrap();
                let middle = math::point(&world, [0, 1, 2].map(|k| if k == i { b[side][k] } else { 0.0 }));
                let along = math::cross(n, fnormal);
                let Some(along) = math::unit(along) else { continue };
                // a point on both planes: from the middle of the face, in the face, toward the near plane
                let down = math::cross(fnormal, along);
                let s = (d - math::dot(n, middle)) / math::dot(n, down);
                let start = math::add(middle, math::scale(down, s));
                let (reach, steps) = (1.0, 20000);
                for k in 0..steps {
                    let p = math::add(start, math::scale(along, reach * (2.0 * (k as f64 + 0.5) / steps as f64 - 1.0)));
                    let v = sub(p, pose.t);
                    let on = (0..3).filter(|k| *k != i).all(|k| {
                        let axis = math::unit(math::column(&world, k)).unwrap();
                        math::dot(v, axis).abs() <= b[1][k] * pose.s[k]
                    });
                    let q = view.see(p);
                    if on && q[0].abs() <= 1.0 && q[1].abs() <= 1.0 {
                        rim += 2.0 * reach / steps as f64 / (2.0 * near * view.tall);
                    }
                }
            }
            if rim > 0.0 && (rim - 0.01).abs() < 0.012 {
                left_out += 1;
                continue;
            }
            let want = if rim > 0.01 { Verdict::Fail } else { Verdict::Pass };
            assert_eq!(got.verdict, want, "round {round}: {rim} {got:?}");
            if rim > 0.01 {
                bad += 1;
                let told = got.findings[0].measured;
                assert!((told - rim).abs() < 0.05, "round {round}: {told} {rim}");
            } else {
                good += 1
            }
        }
        println!("cam.near: {bad} boxes cut open, {good} not, {left_out} left out near the limit");
        assert!(bad > 80 && good > 80 && left_out < 90);
    }

    fn leaning(yaw: f64, pitch: f64, roll: f64) -> Camera {
        let q = |a: V3, d: f64| math::quat_axis(a, d.to_radians());
        let turn = math::quat_mul(q([0.0, 1.0, 0.0], yaw), q([1.0, 0.0, 0.0], pitch));
        let q = math::quat_mul(turn, q([0.0, 0.0, 1.0], roll));
        let world = Pose { t: [1.0, 2.0, 3.0], q, s: [1.0; 3] }.matrix();
        Camera { view: math::inverse(&world).unwrap(), ..look([0.0; 3]) }
    }
    fn level(max: f64, f: impl Fn(f64) -> Camera) -> Film {
        let mut m = Make::frames([1600.0, 900.0], 10.0, 1.0, |_, t| Sample { camera: Some(f(t)), ..at(t) });
        m.def(Line::Intent(Intent {
            level: Some(film_core::model::Level { max_roll_deg: max }),
            ..Default::default()
        }));
        m.build()
    }

    #[test]
    fn good_cam_roll() {
        let r = go(Roll, &level(1.0, |t| leaning(200.0 * t, 60.0 * t - 30.0, 0.9)));
        assert_eq!(r.verdict, Verdict::Pass, "{r:?}");
        assert_eq!(go(Roll, &level(1.0, |_| leaning(20.0, 85.0, 0.0))).verdict, Verdict::Unsure, "straight up");
    }

    #[test]
    fn bad_cam_roll() {
        // the camera leans 10 degrees a second, over 5 degrees after half a second
        let film = level(5.0, |t| leaning(0.0, 0.0, 10.0 * t + 0.5));
        let r = go(Roll, &film);
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1));
        let f = &r.findings[0];
        assert!((f.from - 0.5).abs() < 1e-9 && f.to == 1.0 && (f.measured - 9.5).abs() < 1e-9, "{f:?}");
        assert!((go(Roll, &shifted(&film, 5)).findings[0].from - 1.0).abs() < 1e-9);
    }

    /// The camera is made from yaw, pitch and roll, for which the lean has a closed form: sin(lean) = sin(roll) cos(pitch).
    #[test]
    fn prop_cam_roll() {
        let (mut r, mut bad, mut good, mut left_out) = (Rng(42), 0, 0, 0);
        for _ in 0..2000 {
            let (yaw, pitch, roll) = (r.range(-180.0, 180.0), r.range(-75.0, 75.0), r.range(-40.0, 40.0));
            let max = r.range(0.5, 30.0);
            // the right axis starts level and is turned about the line of sight, whose lean is the pitch
            let truth = (roll.to_radians().sin() * pitch.to_radians().cos()).asin().to_degrees().abs();
            if (truth - max).abs() < 0.02 {
                left_out += 1;
                continue;
            }
            let v = go(Roll, &level(max, |_| leaning(yaw, pitch, roll))).verdict;
            assert_eq!(v, if truth > max { Verdict::Fail } else { Verdict::Pass }, "{yaw} {pitch} {roll} {max}");
            if truth > max {
                bad += 1
            } else {
                good += 1
            }
        }
        println!("cam.roll: {bad} leaning, {good} level, {left_out} left out near the limit");
        assert!(bad > 400 && good > 400 && left_out < 20);
    }

    #[test]
    fn jerk_lists_the_kink_and_not_the_glide() {
        let glide = |t: f64| [0.0, 1.0, 5.0 - 2.0 * t * t];
        assert_eq!(go(Jerk, &film(false, glide)).verdict, Verdict::Pass);
        // the speed jumps from 0 to 5 m/s at 0.5 s: 50 m/s2 at 10 frames a second
        let r = go(Jerk, &film(false, |t| [0.0, 1.0, 5.0 - 5.0 * (t - 0.5).max(0.0)]));
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Info, 1), "{r:?}");
        assert!((r.findings[0].measured - 50.0).abs() < 1e-6 && (r.findings[0].from - 0.4).abs() < 0.11);
        assert_eq!(go(Jerk, &film(true, glide)).verdict, Verdict::Skip);
    }
}
