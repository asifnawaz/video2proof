//! Checks on what the camera sees: view.frame, view.size, view.hidden, lens.focus, line.cross.
use crate::{geom::*, raster};
use film_core::{
    contract::*,
    film::{Film, Target},
    math::{self, cross, dot, len, noise, sub},
    model::{Framing, Sampling, Subject, V3},
};

/// The checks of this file.
pub fn checks() -> Vec<Box<dyn Check>> {
    vec![Box::new(InFrame), Box::new(Tall), Box::new(Uncovered), Box::new(Sharp), Box::new(SameSide)]
}

/// Declared subjects that are nodes, each with its family.
fn subjects(film: &Film) -> Vec<(&Subject, Vec<&str>)> {
    let node = |s: &'_ Subject| s.of.strip_prefix("node:").map(|id| id.to_string());
    film.intent
        .subjects
        .iter()
        .filter_map(|s| {
            let root = node(s)?;
            Some((s, film.nodes.keys().map(|k| k.as_str()).filter(|id| film.within(id, &root)).collect()))
        })
        .collect()
}
/// For which samples of the window it was impossible to judge, for each reason.
#[derive(Default)]
struct Doubt(Vec<(String, Vec<usize>)>);
impl Doubt {
    fn add(&mut self, i: usize, why: impl Into<String> + AsRef<str>) {
        match self.0.iter_mut().find(|d| d.0 == why.as_ref()) {
            Some(d) => d.1.push(i),
            None => self.0.push((why.into(), vec![i])),
        }
    }
    fn say(&self, film: &Film, of: &str, out: &mut Out) {
        for (why, at) in &self.0 {
            out.unsure(format!("{of}: {why} ({})", times(film, at)));
        }
    }
}

// ---------- view.frame ----------
static FRAME: Law = Law {
    id: "view.frame",
    title: "Subject in frame",
    law: "A declared subject is in the picture: some of it (any), or all of it (whole).",
    grade: Level::Fail,
    needs: &[Need::Camera, Need::Nodes, Need::Intent],
    params: &[Param {
        name: "margin",
        default: 0.0,
        unit: "share",
        source: "the frame itself; a margin is the number of the user, as a share of width and height, for whole only",
    }],
    proof: "What the camera sees is convex: the inner side of six planes. When all corners of a box lie beyond one of \
        them, so does everything in the box, and none of it is seen. With the true mesh, each \
        triangle is also cut to the frame, and nothing is seen when nothing is left. For whole, one drawn vertex beyond a plane is a \
        part that is not seen. The error is rounding, 1e-9 of the largest coordinate.",
    limits: "Things that cover the subject are left to view.hidden. A subject known by its bounds only passes any when \
        its bounds reach into the frame, and is UNSURE for whole when they reach out of it. An opacity of 0 is not \
        looked at.",
    fix: "turn or move the camera toward the subject, widen the lens, or give the subject a from and a to that fit",
};
struct InFrame;

impl Check for InFrame {
    fn law(&self) -> &'static Law {
        &FRAME
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let margin = cx.param(&FRAME, "margin").clamp(0.0, 0.49);
        for (s, ids) in subjects(film) {
            let Some(want) = s.frame else { continue };
            let welds = Welds::default();
            let (mut hits, mut doubt, mut tested) = (Vec::new(), Doubt::default(), false);
            for i in (0..film.samples.len()).filter(|i| during(film, *i, s.from, s.to)) {
                let Some(eye) = Eye::new(film, i) else { continue };
                if film.samples[i].nodes.is_none() {
                    continue;
                }
                let drawn = parts(film, i, &ids);
                let hit = |measured: f64, bbox, message| Hit {
                    i,
                    measured,
                    limit: 0.0,
                    unit: "share",
                    bound: 0.0,
                    bbox,
                    message,
                };
                if drawn.is_empty() {
                    tested = true;
                    let m = format!("\"{}\" is not drawn at all", s.of);
                    hits.push(hit(1.0, None, m));
                    continue;
                }
                if drawn.iter().any(|p| p.bounds.is_none() && p.mesh.is_none()) {
                    doubt.add(i, "a part has no bounds, so its place on the screen is unknown");
                    continue;
                }
                let around = |p: &Part| p.corners().map(|c| c.to_vec()).or_else(|| p.exact()).unwrap_or_default();
                let boxes: Vec<Vec<V3>> = drawn.iter().map(around).collect();
                let all = boxes.concat();
                let eps =
                    slack(&all).max(noise(extent(&[math::Pose::of_camera(eye.camera).map_or([0.0; 3], |p| p.t)])));
                let sides: Vec<Option<usize>> = boxes.iter().map(|b| eye.beyond(b, eps)).collect();
                if sides.iter().all(|k| k.is_some()) {
                    tested = true;
                    // how far the nearest corner is from the frame
                    let gap = |(b, k): (&Vec<V3>, &Option<usize>)| {
                        let plane = eye.planes[k.unwrap_or(0)];
                        -b.iter().map(|p| plane.distance(*p)).fold(f64::MIN, f64::max)
                    };
                    let far = boxes.iter().zip(&sides).map(gap).fold(f64::MAX, f64::min) * film.header.metres_per_unit;
                    let side = SIDES[sides[0].unwrap_or(0)];
                    let m = format!("no part of \"{}\" is in the picture: it lies {far:.3} m {side}", s.of);
                    hits.push(Hit {
                        unit: "m",
                        bound: eps * film.header.metres_per_unit,
                        ..hit(far, eye.rect(&all), m)
                    });
                    continue;
                }
                if want == Framing::Any {
                    tested = true;
                    // a box can pass by a corner of the view: with true surfaces, look at each face
                    let faces: Option<Vec<raster::Shape>> =
                        drawn.iter().map(|p| p.mesh.and_then(|_| p.shape(&eye, &welds))).collect();
                    let [w, h] = film.header.size;
                    let within = |f: raster::Face| {
                        let frame = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
                        area(&f.lines().fold(frame.to_vec(), |p, e| cut(&p, |q| e[0] * q[0] + e[1] * q[1] + e[2])))
                            > 0.0
                    };
                    if faces.is_some_and(|v| !v.iter().flat_map(|s| s.faces()).any(within)) {
                        let m = format!("no part of \"{}\" is in the picture", s.of);
                        hits.push(hit(1.0, eye.rect(&all), m));
                    }
                    continue;
                }
                // whole: how far a point is out of the frame, over 0 when it is
                let over = |p: &V3| {
                    let c = eye.to_frame.clip(*p);
                    let room = 1.0 - 2.0 * margin;
                    let far = [-c[0] - room * c[3], c[0] - room * c[3], -c[1] - room * c[3], c[1] - room * c[3]];
                    // the distance to the plane times a length: the sign is what counts
                    let k = (0..4).fold(0, |m, k| if far[k] > far[m] { k } else { m });
                    let deep = [4, 5].map(|k| -eye.planes[k].distance(*p));
                    let wide = math::max_abs(&[c[0], c[1], c[2], c[3]]);
                    if deep[0].max(deep[1]) > eps {
                        (1.0, if deep[0] > deep[1] { 4 } else { 5 })
                    } else if far[k] > noise(wide) && c[3] > 0.0 {
                        (far[k] / c[3] / 2.0, k)
                    } else {
                        (0.0, k)
                    }
                };
                let worst = |v: &[V3]| v.iter().map(over).fold((0.0, 0), |m, x| if x.0 > m.0 { x } else { m });
                let shown = drawn.iter().filter_map(|p| p.exact().filter(|_| p.mesh.is_some()));
                let seen_out = shown.map(|v| worst(&v)).fold((0.0, 0), |m, x| if x.0 > m.0 { x } else { m });
                if seen_out.0 > 0.0 {
                    tested = true;
                    let edge = if margin > 0.0 { " (with the margin)" } else { "" };
                    let m = if seen_out.1 < 4 {
                        let share = seen_out.0 * 100.0;
                        format!(
                            "\"{}\" sticks out of the picture by {share:.1} percent, {}{edge}",
                            s.of, SIDES[seen_out.1]
                        )
                    } else {
                        format!("a part of \"{}\" is {}", s.of, SIDES[seen_out.1])
                    };
                    hits.push(hit(seen_out.0, eye.rect(&all), m));
                } else if drawn.iter().zip(&boxes).any(|(p, b)| p.mesh.is_none() && worst(b).0 > 0.0) {
                    doubt.add(i, "its bounds stick out of the picture, but its true surface is not in the film");
                } else {
                    tested = true;
                }
            }
            if tested {
                out.tested()
            }
            doubt.say(film, &s.of, out);
            report(film, out, &FRAME, Level::Fail, &s.of, hits);
        }
        if out.tested == 0 {
            out.skip("no node is a subject with frame any or whole while the camera runs");
        }
    }
}

// ---------- view.size ----------
static SIZE: Law = Law {
    id: "view.size",
    title: "Subject large enough",
    law: "A declared subject is at least min_height of the frame tall.",
    grade: Level::Fail,
    needs: &[Need::Camera, Need::Nodes, Need::Intent],
    params: &[],
    proof: "Projection keeps convex sets convex in front of the camera, so the picture of the subject lies in the \
        rectangle around its projected corners. When that rectangle is too low, so is the subject. The true vertices \
        are used when they are in the film. The error is rounding, 1e-9 of the frame.",
    limits: "The height is that of the whole subject, also where it leaves the frame. A subject known by its bounds \
        only is measured by them, so bounds that are too large can hide a fault. A subject that reaches behind the \
        camera is taken as large.",
    fix: "move the camera closer, use a longer lens, or make the subject larger",
};
struct Tall;

impl Check for Tall {
    fn law(&self) -> &'static Law {
        &SIZE
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        for (s, ids) in subjects(film) {
            let Some(limit) = s.min_height else { continue };
            let (mut hits, mut doubt, mut tested) = (Vec::new(), Doubt::default(), false);
            for i in (0..film.samples.len()).filter(|i| during(film, *i, s.from, s.to)) {
                let Some(eye) = Eye::new(film, i) else { continue };
                let drawn = parts(film, i, &ids);
                if drawn.is_empty() {
                    continue;
                }
                let hull = |p: &Part| {
                    let true_mesh = p.mesh.and_then(|_| p.exact());
                    true_mesh.or_else(|| p.corners().map(|c| c.to_vec()))
                };
                let Some(all) = drawn.iter().map(hull).collect::<Option<Vec<_>>>().map(|v| v.concat()) else {
                    doubt.add(i, "a part has no bounds, so its size on the screen is unknown");
                    continue;
                };
                tested = true;
                let Some(r) = eye.rect(&all) else { continue };
                let share = r[3] / film.header.size[1];
                if share < limit {
                    let bound = noise(math::max_abs(&r) / film.header.size[1]);
                    let (a, b) = (share * 100.0, limit * 100.0);
                    let m = format!("\"{}\" is {a:.2} percent of the frame tall (limit {b:.2})", s.of);
                    hits.push(Hit { i, measured: share, limit, unit: "share", bound, bbox: Some(r), message: m });
                }
            }
            if tested {
                out.tested()
            }
            doubt.say(film, &s.of, out);
            report(film, out, &SIZE, Level::Fail, &s.of, hits);
        }
        if out.tested == 0 {
            out.skip("no node with min_height is drawn while the camera runs");
        }
    }
}

// ---------- view.hidden ----------
static HIDDEN: Law = Law {
    id: "view.hidden",
    title: "Subject not covered",
    law:
        "At least min_visible of the silhouette of a declared subject, as far as it is in the frame, is not behind an \
        opaque surface.",
    grade: Level::Fail,
    needs: &[Need::Camera, Need::Nodes, Need::Intent],
    params: &[Param {
        name: "sole",
        default: 0.02,
        unit: "share of the height",
        source: "Own choice: the sole of a shoe, 2 to 3 cm, is 1 to 2 percent of the height of a person. 0.2 is the most",
    }],
    proof: "A thing is left out when a plane of it has the camera and all of the subject on one side, since no line of sight \
        crosses that plane twice: a floor under a subject hides nothing of it. To stand on a floor is not to be behind it, so \
        when only the bounds of the subject are known, they may lie below a surface that looks up by the share sole of \
        their height. The frame around the subject is split into cells. In a cell that no rim of a drawn surface crosses, a \
        surface covers all or nothing, and depth is linear on the screen for each triangle, so its range in the cell \
        is known. The faces that look one way are taken as a surface of their own, so the front of a thing counts and not its back. A cell counts as hidden only when an opaque surface covers all of it and is nearer than every part \
        of the subject there. All other cells count as seen. So the reported share is the most that can be seen. \
        Cells are split, to 2048 across the subject, until the answer is settled, or until it is certain that it never will be. \
        In a cell where a few faces lie side by side, with all that covers them wholly before them, the parts of the faces are \
        cut out and their areas are added up.",
    limits: "Only true meshes, and solid boxes without a mesh, with a known opaque material can hide a subject for \
        certain. When something else may hide it, the answer is UNSURE and not PASS. A subject known by its bounds \
        only fails when the bounds are hidden wholly, and only passes when no part of them is hidden: which part of the bounds it \
        fills is not known. When nearly all of such a subject is in the lowest part of its bounds and sunk in the floor, \
        that is not found: set sole to 0 to be told. When the camera is inside the bounds of a thing without a true mesh, that thing may be anywhere in the picture. Something \
        with holes, without depth test or depth write, or with a shader of its own may hide it and may not. Textures \
        with holes count as opaque unless the material says holes or transparent. Walls of fog and depth of field are not seen.",
    fix: "move the camera or the thing in front, or let the subject be hidden by giving it a from and a to",
};
struct Uncovered;
/// The visible share as a range. Err says why there is none; None: no part is in the frame.
type Share = Result<Option<(f64, f64)>, String>;

/// Why a thing that is drawn does not hide for certain what is behind it.
fn doubtful(p: &Part) -> &'static str {
    match p.material {
        None => "whose material is not in the film",
        Some(m) if m.inexact => "which has a shader of its own",
        Some(m) if m.holes => "which has holes",
        Some(m) if !m.depth_test || !m.depth_write => "which is drawn without a depth test or leaves no depth",
        _ => "of which only the bounds are in the film",
    }
}

impl Uncovered {
    /// quick: whether any of it is in the frame at all does not matter when nothing is in front of it.
    fn share(film: &Film, i: usize, ids: &[&str], (limit, sole): (f64, f64), welds: &Welds, quick: bool) -> Share {
        let Some(eye) = Eye::new(film, i) else { return Ok(None) };
        let own = parts(film, i, ids);
        // its faces are only needed when something comes before it, so first only their numbers are looked at
        let good = |p: &Part| {
            let c = p.corners().map(|c| c.to_vec()).or_else(|| p.exact());
            c.is_some_and(|c| c.iter().all(|p| eye.to_frame.clip(*p).iter().all(|x| x.abs() <= 1e99)))
        };
        let faces = || own.iter().map(|p| p.shape(&eye, welds)).collect::<Option<Vec<_>>>();
        let mut shapes = if quick && own.iter().all(good) { None } else { Some(faces()) };
        if let Some(None) = shapes {
            return Err("a part has no bounds, or its numbers are too large".into());
        }
        let rect = |p: &Part| p.corners().and_then(|c| eye.rect(&c));
        // the part of the frame that the subject reaches; None: all of it
        let mine = own.iter().map(rect).collect::<Option<Vec<_>>>();
        let all: Vec<&str> = film.nodes.keys().map(|k| k.as_str()).filter(|id| !ids.contains(id)).collect();
        let (mut others, mut whose) = (Vec::new(), Vec::new());
        // the thing itself fills an unknown part of its bounds
        let boxed = own.iter().any(|p| p.mesh.is_none() || p.material.is_some_and(|m| m.holes));
        let stand = math::unit(film.header.up).filter(|_| boxed).map(|up| (up, sole.min(1.0 - limit)));
        // a known thing can only be left out when all of the subject is known to be on the far side of it
        let sight = Sight::new(&eye);
        let points: Option<Vec<V3>> = own
            .iter()
            .map(|p| p.corners().map(|c| c.to_vec()).or_else(|| p.exact()))
            .collect::<Option<Vec<_>>>()
            .map(|v| v.concat());
        let flat = |o: V3, n: V3, eps: f64| {
            own.iter().any(|p| match p.mesh {
                Some(m) => m.triangles.iter().any(|t| {
                    let h = |k: u32| dot(sub(math::point(&p.state.world, m.positions[k as usize]), o), n);
                    t.iter().all(|k| h(*k) <= eps)
                }),
                // bounds with a height stand on the plane, and their other sides are nearer
                None => p.bounds.is_some_and(|b| (0..3).any(|k| b[0][k] == b[1][k])),
            })
        };
        for p in parts(film, i, &all) {
            if p.see_through() {
                continue;
            }
            // something is somewhere in these bounds, and the camera is in there with it
            if let (None, false, Some(b), Some(Sight::To(c))) = (p.mesh, p.solid && !p.meshed, p.bounds, &sight) {
                let q = math::inverse(&p.state.world).map(|m| math::point(&m, *c));
                if q.is_some_and(|q| (0..3).all(|k| b[0][k] <= q[k] && q[k] <= b[1][k])) {
                    return Err(format!(
                        "the camera is inside the bounds of \"{}\", {}, so that may be in front of it",
                        p.id,
                        doubtful(&p)
                    ));
                }
            }
            if let (Some(a), Some(mine)) = (rect(&p), &mine) {
                let meet = |b: &[f64; 4]| {
                    a[0] <= b[0] + b[2] && b[0] <= a[0] + a[2] && a[1] <= b[1] + b[3] && b[1] <= a[1] + a[3]
                };
                if !mine.iter().any(meet) {
                    continue;
                }
            }
            if let (Some(s), Some(points)) = (&sight, &points) {
                if out_of_the_way(&p, s, points, &flat, stand) {
                    continue;
                }
            }
            match p.shape(&eye, welds) {
                Some(s) => {
                    others.push(s);
                    whose.push(p);
                }
                None => return Err(format!("\"{}\" has no bounds, and it may be in front of it", p.id)),
            }
        }
        if others.is_empty() && shapes.is_none() {
            return Ok(Some((1.0, 1.0)));
        }
        let Some(shapes) = shapes.get_or_insert_with(faces) else {
            return Err("a part has no bounds, or its numbers are too large".into());
        };
        let settled = |s: &raster::Seen| {
            let (lo, hi) = s.share();
            if boxed {
                // some of it seen and some of it hidden, or some that may be either: it stays open for good
                hi <= 0.0 || lo >= 1.0 || (s.seen.0 > 0.0 && s.hidden.0 > 0.0) || s.either > 0.0
            } else {
                hi < limit || lo >= limit || s.stuck(limit)
            }
        };
        let Some(seen) = raster::look(shapes, &others, film.header.size, &settled, (!boxed).then_some(limit), !boxed)
        else {
            return Ok(None);
        };
        let (lo, hi) = seen.share();
        // what is drawn without a depth test shows through whatever is in front of it
        if lo < limit && own.iter().any(|p| p.material.is_some_and(|m| !m.depth_test || m.inexact)) {
            return Err("it is drawn without a depth test or by a shader of its own, so it may show through".into());
        }
        // the thing itself fills an unknown part of its bounds: only all or nothing says something about it
        let known = if boxed { hi <= 0.0 || lo >= 1.0 } else { hi < limit || lo >= limit };
        if known {
            return Ok(Some((lo, hi)));
        }
        let own_doubt =
            if own.iter().any(|p| p.mesh.is_none()) { "only its bounds are in the film" } else { "it has holes" };
        // the one that keeps the answer open: a thing that may hide it, or one that does hide a part of it
        let unknown = seen.maybe.filter(|k| !others[*k].sure);
        Err(match (unknown, boxed, seen.hider.or(seen.maybe)) {
            (Some(k), ..) => format!("\"{}\", {}, may be in front of it", whose[k].id, doubtful(&whose[k])),
            (_, true, Some(k)) => format!(
                "{own_doubt}, and \"{}\" is in front of a part of that, so how much of the thing itself is seen is not known",
                whose[k].id
            ),
            (_, true, None) => format!("{own_doubt}, and what is seen of it cannot be told"),
            _ => format!("the share that is seen is too close to {:.0} percent to tell", limit * 100.0),
        })
    }
}

impl Check for Uncovered {
    fn law(&self) -> &'static Law {
        &HIDDEN
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        for (s, ids) in subjects(film) {
            let Some(limit) = s.min_visible else { continue };
            let sole = cx.param(&HIDDEN, "sole").clamp(0.0, 0.2);
            let (mut hits, mut doubt, mut tested) = (Vec::new(), Doubt::default(), false);
            let welds = Welds::default();
            let mut last: Option<(usize, Share)> = None;
            for i in (0..film.samples.len()).filter(|i| during(film, *i, s.from, s.to)) {
                // a still picture has the answer of the one before
                let same = last.as_ref().filter(|(k, _)| {
                    let (a, b) = (&film.samples[*k], &film.samples[i]);
                    a.camera == b.camera && a.nodes == b.nodes
                });
                let got = same
                    .map_or_else(|| Uncovered::share(film, i, &ids, (limit, sole), &welds, tested), |l| l.1.clone());
                last = Some((i, got.clone()));
                match got {
                    Err(why) => doubt.add(i, why),
                    Ok(None) => {}
                    Ok(Some((_, hi))) if hi < limit => {
                        tested = true;
                        let corners: Vec<V3> =
                            parts(film, i, &ids).iter().filter_map(|p| p.corners()).flatten().collect();
                        let bbox = Eye::new(film, i).and_then(|e| e.rect(&corners));
                        let (a, b) = (hi * 100.0, limit * 100.0);
                        let m = format!("at most {a:.1} percent of \"{}\" is seen (limit {b:.1})", s.of);
                        hits.push(Hit { i, measured: hi, limit, unit: "share", bound: 1e-9, bbox, message: m });
                    }
                    Ok(Some(_)) => tested = true,
                }
            }
            if tested {
                out.tested()
            }
            doubt.say(film, &s.of, out);
            report(film, out, &HIDDEN, Level::Fail, &s.of, hits);
        }
        if out.tested == 0 {
            out.skip("no node with min_visible is in the frame");
        }
    }
}

// ---------- lens.focus ----------
static FOCUS: Law = Law {
    id: "lens.focus",
    title: "Subject in focus",
    law: "A subject declared sharp has a part that is in focus.",
    grade: Level::Fail,
    needs: &[Need::Camera, Need::Nodes, Need::Intent],
    params: &[Param {
        name: "blur",
        default: 1.0 / 1500.0,
        unit: "share of the diagonal",
        source: "Carl Zeiss, Camera Lens News 1 (1997): 1/1000 of the format diagonal is the usual tolerance, and for the 35 mm format only 1/1500 is deemed tolerable. The stricter one is used",
    }],
    proof: "Thin lens: a point at depth S has a blur circle of |S - F| / S x f^2 / (N (F - f)), with F the focus \
        distance, f the focal length and N the f-number. It shrinks steadily toward F from both sides, so the sharpest \
        place in the bounds is the depth nearest to F. When even that is too soft, all of the subject is.",
    limits:
        "Only the sharpest depth in the bounds is judged, so a face can be soft while an ear is sharp: declare the \
        face. Without lens in the camera nothing is tested. Shift, breathing and other faults of a lens are left out.",
    fix: "put the focus distance on the subject, or use a higher f-number",
};
struct Sharp;

impl Check for Sharp {
    fn law(&self) -> &'static Law {
        &FOCUS
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let limit = cx.param(&FOCUS, "blur");
        let mm = film.header.metres_per_unit * 1000.0;
        for (s, ids) in subjects(film).into_iter().filter(|s| s.0.sharp) {
            let (mut hits, mut doubt, mut tested) = (Vec::new(), Doubt::default(), false);
            for i in (0..film.samples.len()).filter(|i| during(film, *i, s.from, s.to)) {
                let Some(eye) = Eye::new(film, i) else { continue };
                let Some(lens) = &eye.camera.lens else { continue };
                let hull = |p: &Part| p.corners().map(|c| c.to_vec()).or_else(|| p.exact());
                let drawn = parts(film, i, &ids);
                if drawn.is_empty() {
                    continue;
                }
                let Some(all) = drawn.iter().map(hull).collect::<Option<Vec<_>>>().map(|v| v.concat()) else {
                    doubt.add(i, "a part has no bounds, so its distance is unknown");
                    continue;
                };
                let ends =
                    all.iter().map(|p| eye.depth(*p)).fold((f64::MAX, f64::MIN), |e, d| (e.0.min(d), e.1.max(d)));
                let near = eye.camera.near.max(0.0);
                if ends.1 <= near {
                    continue; // behind the camera: view.frame speaks of that
                }
                let focus = lens.focus * mm;
                if !(lens.focal_mm > 0.0 && lens.f_number > 0.0 && lens.sensor_height_mm > 0.0 && focus > lens.focal_mm)
                {
                    doubt.add(i, "the lens has no sharp plane: focus must be farther than the focal length");
                    continue;
                }
                tested = true;
                let best = focus.clamp(ends.0.max(near) * mm, ends.1 * mm);
                let circle = (best - focus).abs() / best * lens.focal_mm * lens.focal_mm
                    / (lens.f_number * (focus - lens.focal_mm));
                let [w, h] = film.header.size;
                let share = circle / (lens.sensor_height_mm * (w / h).hypot(1.0));
                if share > limit {
                    let m = format!(
                        "\"{}\" is out of focus: focus at {:.3} m, its nearest part to that at {:.3} m, blur circle 1/{:.0} \
                         of the diagonal (limit 1/{:.0})",
                        s.of,
                        focus / 1000.0,
                        best / 1000.0,
                        1.0 / share,
                        1.0 / limit
                    );
                    // depths carry a rounding error of 1e-9 of the largest coordinate
                    let bound = share * 1e-6;
                    hits.push(Hit {
                        i,
                        measured: share,
                        limit,
                        unit: "share",
                        bound,
                        bbox: eye.rect(&all),
                        message: m,
                    });
                }
            }
            if tested {
                out.tested()
            }
            doubt.say(film, &s.of, out);
            report(film, out, &FOCUS, Level::Fail, &s.of, hits);
        }
        if out.tested == 0 {
            out.skip("no subject is declared sharp while the camera has a lens");
        }
    }
}

// ---------- line.cross ----------
static LINE: Law = Law {
    id: "line.cross",
    title: "Line of action kept",
    law: "A cut keeps the camera on its side of the declared line of action.",
    grade: Level::Fail,
    needs: &[Need::Camera, Need::Intent],
    params: &[Param {
        name: "neutral_deg",
        default: 10.0,
        unit: "deg",
        source: "choice: a camera within 10 degrees of the line is on neither side",
    }],
    proof: "The side of the line is the sign of (up x (b - a)) . (eye - a), and seen from above its angle to the line \
        is asin of that over the two lengths. Two signs on the two sides of a cut, both beyond the neutral angle, are \
        two sides. The error is rounding, under 1e-6 degree.",
    limits: "Only cuts are judged; a camera may cross the line in one shot. Two cuts by way of a neutral shot pass. \
        Heights are left out. In a sparse film the camera may have moved since its last sample, so a finding is INFO.",
    fix: "move the second camera to the side of the first, cut by way of a neutral shot, or list the cut in crosses",
};
struct SameSide;

/// Where a node or joint is at a sample.
pub fn place(film: &Film, i: usize, r: &str) -> Option<V3> {
    match film.target(r).ok()? {
        Target::Node(id) => Some(math::origin(&film.samples[i].nodes.as_ref()?.get(id)?.world)),
        Target::Joint { rig, joint } => Some(math::origin(film.samples[i].rigs.as_ref()?.get(rig)?.get(joint)?)),
        _ => None,
    }
}

impl Check for SameSide {
    fn law(&self) -> &'static Law {
        &LINE
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let limit = cx.param(&LINE, "neutral_deg");
        let Some(up) = math::unit(film.header.up) else { return };
        // degrees from the line, with the sign of the side. Err: no angle
        let side = |i: usize, a: &str, b: &str| -> Result<f64, &'static str> {
            let camera = film.samples[i].camera.as_ref().ok_or("there is no camera")?;
            let eye = math::Pose::of_camera(camera).ok_or("the camera has no place")?.t;
            let (a, b) = (place(film, i, a), place(film, i, b));
            let (a, b) =
                (a.ok_or("an end of the line is not in the film")?, b.ok_or("an end of the line is not in the film")?);
            let level = |v: V3| sub(v, math::scale(up, dot(v, up)));
            let (line, arm) = (level(sub(b, a)), level(sub(eye, math::lerp(a, b, 0.5))));
            let eps = 1e3 * noise(extent(&[a, b, eye]));
            if len(line) <= eps || len(arm) <= eps {
                return Err("seen from above, the line has no length or the camera is on its middle");
            }
            Ok((dot(cross(up, line), arm) / (len(line) * len(arm))).clamp(-1.0, 1.0).asin().to_degrees())
        };
        for axis in &film.intent.axes {
            let of = format!("{} to {}", axis.a, axis.b);
            for i in 1..film.samples.len() {
                let t = film.samples[i].t;
                let slack = 0.5 / film.header.fps;
                if !film.cut_after(i - 1) || t < axis.from - slack || t > axis.to + slack {
                    continue;
                }
                let before = film.samples[i - 1].t;
                if axis.crosses.iter().any(|c| *c > before - 0.02 * slack && *c <= t + slack) {
                    continue; // this cut may change side
                }
                match (side(i - 1, &axis.a, &axis.b), side(i, &axis.a, &axis.b)) {
                    (Ok(x), Ok(y)) => {
                        out.tested();
                        let least = x.abs().min(y.abs());
                        if x * y >= 0.0 || least <= limit {
                            continue;
                        }
                        let word = |x: f64| if x > 0.0 { "left" } else { "right" };
                        out.push(Finding {
                            check: LINE.id,
                            level: Level::Fail,
                            from: t,
                            to: if film.header.sampling == Sampling::Frames { film.hold(i).1 } else { t },
                            line: film.lines[i],
                            seen: [&axis.a, &axis.b].map(|r| Seen { id: r.clone(), t, bbox: None }).to_vec(),
                            measured: least,
                            limit,
                            unit: "deg",
                            bound: 1e-6,
                            basis: if film.header.sampling == Sampling::Frames {
                                Basis::Sample
                            } else {
                                Basis::Between
                            },
                            message: format!(
                                "the cut at {t:.3} s takes the camera over the line from {of}: {:.1} degrees {} of it \
                                 before, {:.1} degrees {} after",
                                x.abs(),
                                word(x),
                                y.abs(),
                                word(y)
                            ),
                            waived: None,
                        });
                    }
                    (Err(e), _) | (_, Err(e)) => out.unsure(format!("the cut at {t:.3} s, line from {of}: {e}")),
                }
            }
        }
        if out.tested == 0 {
            out.skip("no cut falls in the time of a declared line of action");
        }
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
