//! Checks on contact between things: touch.gap, touch.slide, solid.overlap, move.pop.
use crate::geom::*;
use film_core::{
    contract::*,
    film::{Film, Target},
    math::{self, dot, len, noise, sub, Path, Pose},
    model::{Contact, Mesh, Sampling, Solid, V3},
    solve::{intersect, merge, positive_spans},
};

/// The checks of this file.
pub fn checks() -> Vec<Box<dyn Check>> {
    vec![Box::new(Rests), Box::new(Stays), Box::new(Solids), Box::new(Jumps)]
}

// ---------- what a contact stands on ----------
/// The thing under a contact at one sample.
enum Base<'a> {
    /// point and unit normal
    Plane(V3, V3),
    Block(Block),
    /// a true surface that is flat: a point, its normal, and the surface
    Sheet(V3, V3, &'a Mesh, &'a [f64; 16]),
    /// any other true surface
    Mesh(&'a Mesh, &'a [f64; 16]),
}

/// The bounds of a mesh, when the mesh is exactly the box that they are.
fn as_box(m: &Mesh) -> Option<[V3; 2]> {
    if m.triangles.len() != 12 {
        return None;
    }
    let used = || m.triangles.iter().flatten().map(|k| m.positions[*k as usize]);
    let mut b = [[f64::MAX; 3], [f64::MIN; 3]];
    used().for_each(|p| (0..3).for_each(|i| (b[0][i], b[1][i]) = (b[0][i].min(p[i]), b[1][i].max(p[i]))));
    // twelve triangles between the corners, closed, with the volume of the box
    let corner = |p: V3| (0..3).all(|i| p[i] == b[0][i] || p[i] == b[1][i]);
    let six: f64 =
        m.triangles.iter().map(|t| t.map(|k| m.positions[k as usize])).map(|[p, q, r]| dot(p, math::cross(q, r))).sum();
    let volume: f64 = (0..3).map(|i| b[1][i] - b[0][i]).product();
    (volume > 0.0 && used().all(corner) && closed(m) && (six / 6.0 - volume).abs() <= 1e-9 * volume).then_some(b)
}
/// A point in the plane of a flat mesh and its unit normal, by the turn of its triangles. None when it is not flat.
fn as_sheet(m: &Mesh, world: &[f64; 16]) -> Option<(V3, V3)> {
    let at = |k: u32| math::point(world, m.positions[k as usize]);
    let normal = |t: &[u32; 3]| {
        let [a, b, c] = t.map(at);
        math::unit(math::cross(sub(b, a), sub(c, a))).map(|n| (a, n))
    };
    let (o, n) = m.triangles.iter().find_map(normal)?;
    let n = if math::det3(world) < 0.0 { math::scale(n, -1.0) } else { n };
    let flat = |k: &u32| dot(sub(at(*k), o), n).abs() <= noise(extent(&[at(*k), o]));
    m.triangles.iter().flatten().all(flat).then_some((o, n))
}

fn base<'a>(film: &'a Film, i: usize, on: &'a str) -> Result<Base<'a>, &'static str> {
    match film.target(on) {
        Ok(Target::Ground(id)) => {
            let g = &film.grounds[id];
            Ok(Base::Plane(g.point, math::unit(g.normal).ok_or("the ground has no normal")?))
        }
        Ok(Target::Node(id)) => {
            let state = film.samples[i].nodes.as_ref().and_then(|n| n.get(id)).filter(|s| s.visible);
            let state = state.ok_or("the thing below is not drawn")?;
            let def = &film.nodes[id];
            if def.solid == Solid::Box {
                let b = film.bounds(i, id).ok_or("the solid below has no bounds")?;
                return Block::new(&state.world, &b).map(Base::Block).ok_or("the matrix of the solid below has shear");
            }
            match def.mesh.as_ref().and_then(|m| film.meshes.get(m)) {
                Some(m) if m.error == 0.0 && !state.deformed && !m.triangles.is_empty() => {
                    if let Some(b) = as_box(m).and_then(|b| Block::new(&state.world, &b)) {
                        return Ok(Base::Block(b));
                    }
                    Ok(match as_sheet(m, &state.world) {
                        Some((o, n)) => Base::Sheet(o, n, m, &state.world),
                        None => Base::Mesh(m, &state.world),
                    })
                }
                _ => Err("the thing below is no solid and has no true mesh, so its surface is unknown"),
            }
        }
        _ => Err("the thing below cannot carry anything"),
    }
}

/// Vertices that are looked for in a flat surface, from the lowest up.
const LOWEST: usize = 64;

/// The height of drawn parts over a face: its plane, and whether a point lies over (or under) the face itself. The least is
/// that of the bounds, which hold all of a part, the most that of the lowest true vertex over the face.
fn above(drawn: &[Part], o: V3, n: V3, over: &dyn Fn(V3) -> bool) -> Result<(f64, f64, f64), &'static str> {
    let (mut lo, mut size) = (f64::MAX, math::max_abs(&o));
    let height = |p: V3| dot(sub(p, o), n);
    let (mut exact, mut rough) = (Vec::new(), Vec::new());
    for p in drawn {
        let v = match p.exact() {
            Some(v) => {
                exact.extend(v.iter().map(|p| (height(*p), *p)));
                v
            }
            None => {
                let c = p.corners().ok_or("a part of it has no bounds")?;
                rough.extend(c.iter().map(|p| (height(*p), *p)));
                c.to_vec()
            }
        };
        size = size.max(extent(&v));
        lo = lo.min(v.iter().map(|p| height(*p)).fold(f64::MAX, f64::min));
    }
    exact.sort_by(|a, b| a.0.total_cmp(&b.0));
    let found = exact.iter().take(LOWEST).find(|p| over(p.1)).map(|p| p.0);
    if found.is_none() && (rough.is_empty() || !rough.iter().all(|p| over(p.1))) {
        return Err("it is not over the middle of the thing below, or reaches over its edge");
    }
    Ok((lo, found.unwrap_or(f64::MAX), noise(size)))
}

/// Gap between a and on, in units, as a range that holds the true value: under 0 it sinks in.
/// The offset of the contact is taken off.
fn gap(film: &Film, i: usize, c: &Contact, family: &[&str]) -> Result<(f64, f64, f64), &'static str> {
    let below = base(film, i, &c.on)?;
    let flat = |x: f64, size: f64| Ok((x - c.offset, x - c.offset, noise(size)));
    if let Ok(Target::Joint { .. }) = film.target(&c.a) {
        let p = crate::view::place(film, i, &c.a).ok_or("the rig is not in the sample")?;
        return match below {
            Base::Plane(o, n) => flat(dot(sub(p, o), n), extent(&[p, o])),
            Base::Block(b) => flat(b.distance(p), extent(&[p, b.pose.t]) + math::max_abs(&b.half)),
            Base::Sheet(_, _, m, world) | Base::Mesh(m, world) => {
                let mut best = (f64::MAX, false);
                for t in &m.triangles {
                    let t = t.map(|k| math::point(world, m.positions[k as usize]));
                    let (q, inner) = closest_on_triangle(p, t);
                    let d = len(sub(p, q));
                    if d < best.0 {
                        // behind the face, when the closest point lies in it
                        let n = math::cross(sub(t[1], t[0]), sub(t[2], t[0]));
                        let mirrored = math::det3(world) < 0.0;
                        best = (d, inner && (dot(sub(p, q), n) < 0.0) != mirrored);
                    }
                }
                flat(if best.1 { -best.0 } else { best.0 }, extent(&[p, math::origin(world)]))
            }
        };
    }
    let drawn = parts(film, i, family);
    if drawn.is_empty() {
        return Err("it is not drawn");
    }
    let less = |g: (f64, f64, f64)| Ok((g.0 - c.offset, g.1 - c.offset, g.2));
    match below {
        Base::Plane(o, n) => less(above(&drawn, o, n, &|_| true)?),
        Base::Sheet(o, n, m, world) => {
            // a surface with two sides carries on the side where the thing is
            let two = match film.target(&c.on) {
                Ok(Target::Node(id)) => film.nodes[id].material.as_ref().and_then(|m| film.materials.get(m)),
                _ => None,
            };
            let turn = two.is_none_or(|m| m.double_sided) && dot(sub(middle(&drawn).unwrap_or(o), o), n) < 0.0;
            let n = if turn { math::scale(n, -1.0) } else { n };
            let inside = |p: V3| {
                let slack = noise(extent(&[p, o]));
                m.triangles.iter().any(|t| {
                    let t = t.map(|k| math::point(world, m.positions[k as usize]));
                    let up = math::unit(math::cross(sub(t[1], t[0]), sub(t[2], t[0])));
                    let side = |up: V3, k: usize| {
                        let e = sub(t[(k + 1) % 3], t[k]);
                        dot(math::cross(e, sub(p, t[k])), up) >= -slack * len(e)
                    };
                    up.is_some_and(|up| (0..3).all(|k| side(up, k)))
                })
            };
            less(above(&drawn, o, n, &inside)?)
        }
        Base::Block(b) if drawn.iter().any(|p| !p.solid) => {
            // the side of the box that the middle of the thing lies over
            let mid = middle(&drawn).ok_or("a part of it has no bounds")?;
            let (k, q) = (b.face(mid), b.local(mid));
            let mut n = [0.0; 3];
            n[k] = if q[k] < 0.0 { -1.0 } else { 1.0 };
            let o = b.world([0, 1, 2].map(|i| n[i] * b.half[i]));
            let over = |p: V3| {
                let q = b.local(p);
                (0..3).all(|i| i == k || q[i].abs() <= b.half[i] + noise(extent(&[p, o])))
            };
            less(above(&drawn, o, math::rotate(b.pose.q, n), &over)?)
        }
        Base::Block(b) => {
            let solids: Vec<&Part> = drawn.iter().collect();
            let (mut lo, mut hi, mut size) = (f64::MAX, f64::MAX, 0.0f64);
            for p in solids {
                let bounds = p.bounds.ok_or("a solid has no bounds")?;
                let a = Block::new(&p.state.world, &bounds).ok_or("its matrix has shear")?;
                let on = Block { ..b };
                let corners = |x: &Block| extent(&[x.pose.t]) + math::max_abs(&x.half) + math::max_abs(&x.mid);
                size = size.max(corners(&a)).max(corners(&b));
                // the same two boxes as matrices: turned, not scaled
                let m = |x: &Block| {
                    let t = math::add(x.pose.t, math::rotate(x.pose.q, x.mid));
                    (Pose { t, q: x.pose.q, s: [1.0; 3] }.matrix(), [x.half.map(|h| -h), x.half])
                };
                let ((ma, ba), (mb, bb)) = (m(&a), m(&on));
                let deep = overlap(&ma, &ba, &mb, &bb).ok_or("a box is flat")?;
                let d = if deep > 0.0 { -deep } else { apart(&a, &b) };
                (lo, hi) = (lo.min(d), hi.min(d));
            }
            Ok((lo - c.offset, hi - c.offset, noise(size)))
        }
        Base::Mesh(..) => {
            Err("a node is only measured on a mesh that is flat or a box; mark the thing below as a solid box, or name a ground")
        }
    }
}

/// The middle of all parts that have bounds.
fn middle(drawn: &[Part]) -> Option<V3> {
    let all: Vec<V3> = drawn.iter().filter_map(|p| p.corners()).flatten().collect();
    (!all.is_empty()).then(|| math::scale(all.iter().fold([0.0; 3], |s, p| math::add(s, *p)), 1.0 / all.len() as f64))
}

/// Contacts between things in the scene.
fn contacts(film: &Film) -> impl Iterator<Item = (&Contact, Vec<&str>)> {
    film.intent.contacts.iter().filter(|c| !c.a.starts_with("op:")).map(|c| {
        let ids = match film.target(&c.a) {
            Ok(Target::Node(id)) => film.family(id).collect(),
            _ => vec![],
        };
        (c, ids)
    })
}
fn pair(c: &Contact) -> String {
    format!("\"{}\" on \"{}\"", c.a, c.on)
}

// ---------- touch.gap ----------
static GAP: Law = Law {
    id: "touch.gap",
    title: "Contact holds",
    law: "A declared contact neither floats above what it stands on nor sinks into it.",
    grade: Level::Fail,
    needs: &[Need::Intent],
    params: &[Param {
        name: "gap",
        default: 0.02,
        unit: "m",
        source: "choice: 2 cm, about the thickness of a sole; the gap of a contact replaces it",
    }],
    proof: "Above a plane the height of a point is a dot product. The distance to a solid box is that to its nearest \
        face, edge or corner. Two boxes that meet are as deep in each other as the least overlap over 15 axes; when \
        they are apart, the closest points are a corner and a face, or lie on an edge of each, and all are tried. Bounds hold all of a \
        node, so its lowest corner is at or under its lowest point: that proves floating, and sinking needs the true \
        mesh or a solid. A mesh below that is flat, or exactly a box, is measured the same way, where a vertex of the node \
        lies over it. In a sparse film the distance of a joint to a solid changes no faster than v + v_on + w D + \
        e (|c| + |b|), which settles the time between samples.",
    limits: "Only declared contacts. A node on a mesh that is neither flat nor a box is UNSURE, and so is one that has none \
        of its lowest 64 vertices over it; a joint on a mesh is measured to the nearest \
        triangle, so one that is deep under an open surface reads as sunk only when it lies under a face. With one \
        sample per frame nothing between frames is tested, because nobody sees it.",
    fix:
        "move the foot, or its target for inverse kinematics, onto the surface; set offset to the height of the joint \
        over the sole; or shorten the time of the contact",
};
struct Rests;

impl Check for Rests {
    fn law(&self) -> &'static Law {
        &GAP
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let metres = film.header.metres_per_unit;
        for (c, ids) in contacts(film) {
            let limit = c.gap.unwrap_or(cx.param(&GAP, "gap") / metres);
            let (mut hits, mut bad, mut why, mut any) = (Vec::new(), Vec::new(), "", false);
            let mut shown = Vec::new();
            for i in (0..film.samples.len()).filter(|i| during(film, *i, Some(c.from), Some(c.to))) {
                let (lo, hi, eps) = match gap(film, i, c, &ids) {
                    Ok(g) if g.0.is_finite() && g.1.is_finite() => g,
                    // floating is still open when only the lowest corner is known
                    Ok(g) if g.0.is_finite() && g.0 >= -limit => (g.0, g.0, g.2),
                    Ok(_) => {
                        bad.push(i);
                        why = "its bounds reach into the surface, but its true lowest point is not in the film";
                        continue;
                    }
                    Err(e) => {
                        bad.push(i);
                        why = e;
                        continue;
                    }
                };
                any = true;
                let hit = |g: f64, word: &str| Hit {
                    i,
                    measured: g.abs() * metres,
                    limit: limit * metres,
                    unit: "m",
                    bound: eps * metres,
                    bbox: None,
                    message: format!("{} {word} by {:.4} m (limit {:.4})", pair(c), g.abs() * metres, limit * metres),
                };
                if lo > limit {
                    hits.push(hit(lo, "floats"));
                    shown.push(film.samples[i].t);
                } else if hi < -limit {
                    hits.push(hit(hi, "sinks in"));
                    shown.push(film.samples[i].t);
                } else if hi > limit || lo < -limit {
                    bad.push(i);
                    why = "the distance is known too roughly to say";
                }
            }
            if any {
                out.tested();
            }
            if !bad.is_empty() {
                out.unsure(format!("{}: {why} ({})", pair(c), times(film, &bad)));
            } else if !any {
                out.unsure(format!("{}: no sample falls between {:.3} and {:.3} s", pair(c), c.from, c.to));
            }
            report(film, out, &GAP, Level::Fail, &c.a, hits);
            if film.header.sampling == Sampling::Sparse {
                between(film, c, limit, &shown, out);
            }
        }
    }
}

/// A joint on a solid box in a sparse film: the faults that lie wholly between two samples.
fn between(film: &Film, c: &Contact, limit: f64, shown: &[f64], out: &mut Out) {
    if !c.a.starts_with("joint:") {
        return;
    }
    let metres = film.header.metres_per_unit;
    let block = |i: usize| match base(film, i, &c.on) {
        Ok(Base::Block(b)) => Some(b),
        _ => None,
    };
    for i in 0..film.samples.len().saturating_sub(1) {
        let (t, h) = (film.samples[i].t, film.samples[i + 1].t - film.samples[i].t);
        let window = intersect(&[(t, t + h)], &[(c.from, c.to)]);
        if window.is_empty() || film.cut_after(i) {
            continue;
        }
        let (Some(a), Some(b)) = (block(i), block(i + 1)) else { continue };
        let (Some(p), Some(q)) = (crate::view::place(film, i, &c.a), crate::view::place(film, i + 1, &c.a)) else {
            continue;
        };
        let path = Path::new(a.pose, b.pose, h);
        // middle and half size change in a straight line, as the scale does
        let f = |x: f64| {
            let u = (x - t) / h;
            let part = |v: V3, w: V3| math::lerp(v, w, u);
            let now = Block { pose: path.at(u), mid: part(a.mid, b.mid), half: part(a.half, b.half) };
            (now.distance(math::lerp(p, q, u)) - c.offset).abs() - limit
        };
        let reach = len(sub(p, a.pose.t)).max(len(sub(q, b.pose.t)));
        let shape = len(sub(b.mid, a.mid)) / h + len(sub(b.half, a.half)) / h;
        let lip = len(sub(q, p)) / h + path.v() + path.w() * reach + shape;
        let size = extent(&[p, q, a.pose.t, b.pose.t]) + math::max_abs(&a.half).max(math::max_abs(&b.half));
        let tol = 1e-3 / film.header.fps;
        for w in window {
            let r = positive_spans(&f, lip, w.0, w.1, tol, 1e-7 * size.max(1e-3), noise(size));
            for s in merge(r.yes, 2.0 * tol) {
                // a span that a sample shows was told above
                if shown.iter().any(|x| *x >= s.0 - 2.0 * tol && *x <= s.1 + 2.0 * tol) {
                    continue;
                }
                let steps = (0..=32).map(|k| s.0 + (s.1 - s.0) * k as f64 / 32.0);
                let at = steps.fold(s.0, |m, x| if f(x) > f(m) { x } else { m });
                let g = (f(at) + limit) * metres;
                out.push(Finding {
                    check: GAP.id,
                    level: Level::Fail,
                    from: s.0,
                    to: s.1,
                    line: film.lines[i],
                    seen: vec![Seen { id: c.a.clone(), t: at, bbox: None }],
                    measured: g,
                    limit: limit * metres,
                    unit: "m",
                    bound: noise(size) * metres,
                    basis: Basis::Between,
                    message: format!("{} is off by {g:.4} m between two samples, at {at:.3} s", pair(c)),
                    waived: None,
                });
            }
        }
    }
}

// ---------- touch.slide ----------
static SLIDE: Law = Law {
    id: "touch.slide",
    title: "Contact does not slide",
    law: "A declared contact does not slide from where it landed, in the space of what it stands on.",
    grade: Level::Fail,
    needs: &[Need::Intent],
    params: &[Param {
        name: "slide",
        default: 0.02,
        unit: "m",
        source: "choice: 2 cm over the whole contact; the slide of a contact replaces it",
    }],
    proof: "The place is written in the space of the thing below, so riding on a moving deck is no slide. The distance \
        from the landing place is measured along the surface, exactly, at each sample. A node is followed at the \
        middle of the lowest corners it landed with. In a stiff movement the length moved is a convex function of the \
        place, so when the middle moved by d, one of those corners moved by at least d.",
    limits: "Only declared contacts. The landing place is that of the first sample in the time of the contact, and of \
        the first one after a cut. A wheel or a ball that rolls does move its axle: do not declare it as one contact. \
        A turn on the spot is not found.",
    fix: "lock the foot in the space of the floor for the time of the contact, or match the speed of the body to the steps",
};
struct Stays;

impl Check for Stays {
    fn law(&self) -> &'static Law {
        &SLIDE
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let metres = film.header.metres_per_unit;
        for (c, _) in contacts(film) {
            let limit = c.slide.unwrap_or(cx.param(&SLIDE, "slide") / metres);
            let (mut hits, mut bad, mut why, mut any) = (Vec::new(), Vec::new(), "", false);
            // the followed point in the space of a node, and the landing place in the space of what is below
            let mut landed: Option<(usize, V3, V3, usize)> = None;
            for i in (0..film.samples.len()).filter(|i| during(film, *i, Some(c.from), Some(c.to))) {
                let below = match base(film, i, &c.on) {
                    Ok(b) => b,
                    Err(e) => {
                        bad.push(i);
                        why = e;
                        continue;
                    }
                };
                let world = match film.target(&c.a) {
                    Ok(Target::Node(id)) => film.samples[i].nodes.as_ref().and_then(|n| n.get(id)).map(|s| s.world),
                    _ => crate::view::place(film, i, &c.a).map(math::translation),
                };
                let Some(world) = world else {
                    bad.push(i);
                    why = "it is not in the sample";
                    continue;
                };
                // from the space below to the world, and the normal of the surface (or none for a mesh)
                let (inside, normal): (Pose, Option<V3>) = match &below {
                    Base::Plane(o, n) => (Pose { t: *o, q: [0.0, 0.0, 0.0, 1.0], s: [1.0; 3] }, Some(*n)),
                    Base::Block(b) => (b.pose, None),
                    Base::Sheet(_, _, _, m) | Base::Mesh(_, m) => match Pose::split(m) {
                        Some(p) => (p, if let Base::Sheet(_, n, ..) = &below { Some(*n) } else { None }),
                        None => {
                            bad.push(i);
                            why = "the matrix of the thing below has shear";
                            continue;
                        }
                    },
                };
                let back = |p: V3| {
                    let q = math::rotate(math::quat_inv(inside.q), sub(p, inside.t));
                    [0, 1, 2].map(|k| q[k] / inside.s[k])
                };
                let new_shot = landed.is_some_and(|l| (l.0..i).any(|k| film.cut_after(k)));
                if landed.is_none() || new_shot {
                    let foot = footprint(film, i, c, &below);
                    let p = math::point(&world, foot);
                    let axis = match &below {
                        Base::Block(b) => b.face(p),
                        _ => 3,
                    };
                    landed = Some((i, foot, back(p), axis));
                    any = true;
                    continue;
                }
                let Some((_, foot, place, axis)) = landed else { continue };
                let p = math::point(&world, foot);
                let mut d = math::hadamard(sub(back(p), place), inside.s);
                if axis < 3 {
                    d[axis] = 0.0
                }
                if let Some(n) = normal {
                    // d is written along the axes of the thing below
                    let n = math::rotate(math::quat_inv(inside.q), n);
                    d = sub(d, math::scale(n, dot(d, n)))
                }
                any = true;
                if len(d) > limit {
                    hits.push(Hit {
                        i,
                        measured: len(d) * metres,
                        limit: limit * metres,
                        unit: "m",
                        bound: 4.0 * noise(extent(&[p, inside.t])) * metres,
                        bbox: None,
                        message: format!(
                            "{} slid {:.4} m from where it landed (limit {:.4})",
                            pair(c),
                            len(d) * metres,
                            limit * metres
                        ),
                    });
                }
            }
            if any {
                out.tested();
            }
            if !bad.is_empty() {
                out.unsure(format!("{}: {why} ({})", pair(c), times(film, &bad)));
            } else if !any {
                out.unsure(format!("{}: no sample falls between {:.3} and {:.3} s", pair(c), c.from, c.to));
            }
            report(film, out, &SLIDE, Level::Fail, &c.a, hits);
        }
    }
}

/// The middle of the lowest corners of a node, in its own space. The origin for a joint, or without bounds.
fn footprint(film: &Film, i: usize, c: &Contact, below: &Base) -> V3 {
    let Ok(Target::Node(id)) = film.target(&c.a) else { return [0.0; 3] };
    let state = film.samples[i].nodes.as_ref().and_then(|n| n.get(id));
    let (Some(state), Some(b)) = (state, film.bounds(i, id)) else { return [0.0; 3] };
    let local = math::corners(&math::IDENTITY, &b);
    let world = math::corners(&state.world, &b);
    let middle = math::scale(world.iter().fold([0.0; 3], |s, p| math::add(s, *p)), 1.0 / 8.0);
    let height = |p: V3| match below {
        Base::Plane(o, n) => dot(sub(p, *o), *n),
        Base::Sheet(o, n, ..) => {
            let up = |q: V3| dot(sub(q, *o), *n);
            up(p) * if up(middle) < 0.0 { -1.0 } else { 1.0 }
        }
        Base::Block(b) => {
            let k = b.face(middle);
            b.local(p)[k] * if b.local(middle)[k] < 0.0 { -1.0 } else { 1.0 }
        }
        Base::Mesh(..) => 0.0,
    };
    let h = world.map(height);
    let (lo, hi) = h.iter().fold((f64::MAX, f64::MIN), |s, x| (s.0.min(*x), s.1.max(*x)));
    let low: Vec<V3> = (0..8).filter(|k| h[*k] <= lo + 0.01 * (hi - lo)).map(|k| local[k]).collect();
    math::scale(low.iter().fold([0.0; 3], |s, p| math::add(s, *p)), 1.0 / low.len().max(1) as f64)
}

// ---------- solid.overlap ----------
static OVERLAP: Law = Law {
    id: "solid.overlap",
    title: "Solids apart",
    law: "Two solids do not enter each other.",
    grade: Level::Fail,
    needs: &[Need::Nodes],
    params: &[Param {
        name: "depth",
        default: 0.005,
        unit: "m",
        source: "choice: 5 mm, so that things that rest on each other pass",
    }],
    proof: "Two boxes meet when they overlap along each of 15 axes: 6 face normals and 9 cross products of edges. The \
        least of these overlaps is the shortest way to pull them apart, since those axes are all the face normals of \
        the difference of the two boxes. The error is rounding, 1e-9 of the largest coordinate.",
    limits: "Only nodes marked solid, and only as boxes. Two nodes in one family tree are a built thing and are not \
        compared; a root that holds the whole scene does not count as a family. With one sample per frame a thing that \
        flies through another between two frames is not found.",
    fix: "move one of them, or take the mark solid off a thing that is hollow",
};
struct Solids;

/// The root of a node, below roots that hold every node of the film.
fn root<'a>(film: &'a Film, id: &'a str) -> &'a str {
    let mut chain = vec![id];
    while let Some(p) = film.nodes[chain[chain.len() - 1]].parent.as_deref() {
        chain.push(p)
    }
    while chain.len() > 1 && film.nodes.keys().all(|k| film.within(k, chain[chain.len() - 1])) {
        chain.pop();
    }
    chain[chain.len() - 1]
}

impl Check for Solids {
    fn law(&self) -> &'static Law {
        &OVERLAP
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let metres = film.header.metres_per_unit;
        let limit = cx.param(&OVERLAP, "depth") / metres;
        let ids: Vec<(&str, &str)> =
            film.nodes.iter().filter(|n| n.1.solid == Solid::Box).map(|n| (n.0.as_str(), root(film, n.0))).collect();
        let mut hits: std::collections::BTreeMap<(usize, usize), Vec<Hit>> = Default::default();
        let mut compared = std::collections::BTreeSet::new();
        for i in 0..film.samples.len() {
            let Some(states) = &film.samples[i].nodes else { continue };
            // rectangles along the axes of the world settle most pairs
            let boxes: Vec<_> = ids
                .iter()
                .enumerate()
                .filter_map(|(k, (id, _))| {
                    let s = states.get(*id).filter(|s| s.visible)?;
                    let b = film.bounds(i, id)?;
                    let c = math::corners(&s.world, &b);
                    let ends = [0, 1, 2]
                        .map(|a| c.iter().map(|p| p[a]).fold((f64::MAX, f64::MIN), |s, x| (s.0.min(x), s.1.max(x))));
                    Some((k, &s.world, b, ends, extent(&c)))
                })
                .collect();
            for (n, a) in boxes.iter().enumerate() {
                for b in &boxes[n + 1..] {
                    if ids[a.0].1 == ids[b.0].1 {
                        continue;
                    }
                    compared.insert((a.0, b.0));
                    if (0..3).any(|k| a.3[k].1 - b.3[k].0 <= limit || b.3[k].1 - a.3[k].0 <= limit) {
                        continue;
                    }
                    let Some(d) = overlap(a.1, &a.2, b.1, &b.2).filter(|d| *d > limit) else { continue };
                    hits.entry((a.0, b.0)).or_default().push(Hit {
                        i,
                        measured: d * metres,
                        limit: limit * metres,
                        unit: "m",
                        bound: noise(a.4.max(b.4)) * metres,
                        bbox: None,
                        message: format!(
                            "solids \"{}\" and \"{}\" are {:.4} m into each other (limit {:.4})",
                            ids[a.0].0,
                            ids[b.0].0,
                            d * metres,
                            limit * metres
                        ),
                    });
                }
            }
        }
        compared.iter().for_each(|_| out.tested());
        for ((a, b), list) in hits {
            let from = out.findings.len();
            report(film, out, &OVERLAP, Level::Fail, &format!("node:{}", ids[a].0), list);
            for f in &mut out.findings[from..] {
                f.seen.push(Seen { id: format!("node:{}", ids[b].0), ..f.seen[0].clone() });
            }
        }
        if out.tested == 0 {
            out.skip("there are no two solids of different families in one sample");
        }
    }
}

// ---------- move.pop ----------
static POP: Law = Law {
    id: "move.pop",
    title: "No jumps",
    law: "A node does not jump, appear or vanish in the picture from one frame to the next with no cut.",
    grade: Level::Info,
    needs: &[Need::Camera, Need::Nodes],
    params: &[
        Param { name: "jump", default: 0.1, unit: "share of the diagonal", source: "choice" },
        Param {
            name: "size",
            default: 0.02,
            unit: "share of the frame area",
            source: "choice: smaller things may blink",
        },
    ],
    proof:
        "At samples: a jump is longer than the diagonal of the thing itself and longer than the share of the frame, \
        both seen through the second camera, so a camera that whips does not count. No law says that a jump is wrong, \
        so this is INFO.",
    limits: "Fast things that are small jump by nature. Things that fade in from opacity 0 do not count. Only for one \
        sample per frame. A thing behind another is still reported.",
    fix: "interpolate over more frames, fade it in, or list a cut at that time",
};
struct Jumps;

impl Check for Jumps {
    fn law(&self) -> &'static Law {
        &POP
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        if film.header.sampling == Sampling::Sparse {
            return out.skip("needs one sample per frame");
        }
        let (jump, least) = (cx.param(&POP, "jump"), cx.param(&POP, "size"));
        let [w, h] = film.header.size;
        let mut hits: std::collections::BTreeMap<&str, Vec<Hit>> = Default::default();
        for i in 1..film.samples.len() {
            let (a, b) = (&film.samples[i - 1], &film.samples[i]);
            let (Some(na), Some(nb), Some(eye)) = (&a.nodes, &b.nodes, Eye::new(film, i)) else { continue };
            if film.cut_after(i - 1) || a.nodes == b.nodes {
                continue;
            }
            for id in film.nodes.keys() {
                let drawn = |k: usize, n: &std::collections::BTreeMap<String, film_core::model::NodeState>| {
                    let s = n.get(id).filter(|s| s.visible && s.opacity > 0.5)?;
                    Some(math::corners(&s.world, &film.bounds(k, id)?))
                };
                let middle = |c: &[V3; 8]| math::lerp(c[0], c[7], 0.5);
                let (p, q) = (drawn(i - 1, na), drawn(i, nb));
                let was = |n: &std::collections::BTreeMap<String, film_core::model::NodeState>| {
                    n.get(id).is_some_and(|s| s.visible)
                };
                let hit =
                    |measured, limit, unit, bbox, message| Hit { i, measured, limit, unit, bound: 0.0, bbox, message };
                match (p, q) {
                    (Some(p), Some(q)) => {
                        let (m, n) = (middle(&p), middle(&q));
                        if len(sub(m, n)) <= len(sub(q[7], q[0])) {
                            continue;
                        }
                        let (Some(x), Some(y)) = (eye.to_frame.pixel(m), eye.to_frame.pixel(n)) else { continue };
                        let inside = |z: [f64; 2]| z[0] >= 0.0 && z[0] <= w && z[1] >= 0.0 && z[1] <= h;
                        let d = (x[0] - y[0]).hypot(x[1] - y[1]) / w.hypot(h);
                        if d > jump && (inside(x) || inside(y)) {
                            let share = d * 100.0;
                            let text = format!("\"{id}\" jumps {share:.0} percent of the diagonal in one frame");
                            hits.entry(id).or_default().push(hit(d, jump, "share", eye.rect(&q), text));
                        }
                    }
                    (Some(c), None) | (None, Some(c)) if was(na) != was(nb) => {
                        let Some(r) = eye.rect(&c) else { continue };
                        let span = |a: f64, l: f64, m: f64| ((a + l).min(m) - a.max(0.0)).max(0.0);
                        let area = span(r[0], r[2], w) * span(r[1], r[3], h) / (w * h);
                        if area > least {
                            let word = if was(nb) { "appears" } else { "vanishes" };
                            let text = format!("\"{id}\" {word} at once, {:.0} percent of the frame", area * 100.0);
                            hits.entry(id).or_default().push(hit(area, least, "share", Some(r), text));
                        }
                    }
                    _ => {}
                }
            }
        }
        out.tested();
        for (id, list) in hits {
            report(film, out, &POP, Level::Info, &format!("node:{id}"), list);
        }
    }
}

#[cfg(test)]
#[path = "touch_tests.rs"]
mod tests;
