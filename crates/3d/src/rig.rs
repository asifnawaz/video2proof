//! Checks on skeletons and turning things: rig.length, rig.side, rig.limit, spin.alias.
use crate::geom::{report, times, Hit};
use film_core::{
    contract::*,
    film::Film,
    math::{self, dot, len, noise, sub, Pose},
    model::{Mat4, Rig},
};

/// The checks of this file.
pub fn checks() -> Vec<Box<dyn Check>> {
    vec![Box::new(Bones), Box::new(Sides), Box::new(Limits), Box::new(Spins)]
}

/// The first joint above k that has no parent.
fn root(rig: &Rig, k: usize) -> usize {
    let mut at = k;
    while let Some(p) = rig.joints[at].parent {
        at = p
    }
    at
}
/// World matrices of the rest pose, with the first joint at its own rest.
fn rest_pose(rig: &Rig) -> Vec<Mat4> {
    let mut all: Vec<Mat4> = Vec::with_capacity(rig.joints.len());
    for j in &rig.joints {
        let m = match j.parent {
            Some(p) => math::mul(&all[p], &j.rest),
            None => j.rest,
        };
        all.push(m)
    }
    all
}
fn rigid(film: &Film) -> impl Iterator<Item = (&str, &Rig)> {
    film.rigs.iter().filter(|r| r.1.rigid).map(|r| (r.0.as_str(), r.1))
}
/// Sample, joint, and the world matrices of the rig.
type Judge<'a> = dyn Fn(usize, usize, &[Mat4]) -> Result<Option<Hit>, &'static str> + 'a;
/// Checks each joint of a rig at each sample. judge gives a fault, or a reason why there is no answer.
fn walk(film: &Film, out: &mut Out, law: &'static Law, (id, rig): (&str, &Rig), joints: &[usize], judge: &Judge) {
    for &k in joints {
        let (mut hits, mut bad, mut why, mut any) = (Vec::new(), Vec::new(), "", false);
        for i in 0..film.samples.len() {
            let Some(world) = film.samples[i].rigs.as_ref().and_then(|r| r.get(id)) else { continue };
            match judge(i, k, world) {
                Ok(h) => {
                    any = true;
                    hits.extend(h);
                }
                Err(e) => {
                    bad.push(i);
                    why = e;
                }
            }
        }
        if any {
            out.tested();
        }
        let of = format!("joint:{id}/{}", rig.joints[k].name);
        if !bad.is_empty() {
            out.unsure(format!("{of}: {why} ({})", times(film, &bad)));
        }
        report(film, out, law, Level::Fail, &of, hits);
    }
}

// ---------- rig.length ----------
static LENGTH: Law = Law {
    id: "rig.length",
    title: "Bones keep their length",
    law: "Every bone of a rig declared rigid keeps its rest length, up to the scale of the root.",
    grade: Level::Fail,
    needs: &[Need::Rigs],
    params: &[Param {
        name: "stretch",
        default: 0.01,
        unit: "share",
        source: "choice: 1 percent of the length of the bone",
    }],
    proof:
        "A turn about a joint keeps distances, so in a rigid rig the distance from a joint to its parent is that of \
        the rest pose times the scale of the root. When the root is scaled unevenly, the factor lies between its \
        smallest and largest scale, and only a length outside that range counts. The error is rounding, 1e-9 of the \
        largest coordinate over the length.",
    limits: "Only rigs with rigid true. A bone that keeps its length and points the wrong way is left to rig.side. \
        Volume loss of the skin is not seen.",
    fix:
        "turn joints and do not move them; bound the reach of inverse kinematics; or declare the rig not rigid when it \
        should stretch",
};
struct Bones;

/// Smallest and largest scale of the root against its rest.
fn root_scale(world: &Mat4, rest: &Mat4) -> Option<(f64, f64)> {
    let m = math::mul(world, &math::inverse(rest)?);
    let s = Pose::split(&m)?.s.map(f64::abs);
    Some((s[0].min(s[1]).min(s[2]), s[0].max(s[1]).max(s[2])))
}

impl Check for Bones {
    fn law(&self) -> &'static Law {
        &LENGTH
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let limit = cx.param(&LENGTH, "stretch");
        for (id, rig) in rigid(film) {
            let rest = rest_pose(rig);
            let bone = |k: usize, m: &[Mat4]| {
                rig.joints[k].parent.map(|p| sub(math::origin(&m[k]), math::origin(&m[p]))).map_or(0.0, len)
            };
            let size = |m: &Mat4| math::max_abs(&math::origin(m));
            // a joint on top of its parent has no bone
            let has = |k: &usize| bone(*k, &rest) > 1e6 * noise(size(&rest[*k]));
            let joints: Vec<usize> = (0..rig.joints.len()).filter(has).collect();
            walk(film, out, &LENGTH, (id, rig), &joints, &|i, k, world| {
                let r = root(rig, k);
                let (lo, hi) = root_scale(&world[r], &rest[r]).ok_or("the root is flat or has shear")?;
                let (want, now) = (bone(k, &rest), bone(k, world));
                let ratio = now / want;
                let off = if ratio > hi {
                    ratio / hi - 1.0
                } else if ratio < lo {
                    1.0 - ratio / lo
                } else {
                    0.0
                };
                if !off.is_finite() {
                    return Err("its place is not a usable number");
                }
                let bound =
                    4.0 * noise(size(&world[k]).max(size(&world[rig.joints[k].parent.unwrap_or(k)]))) / (want * lo);
                Ok((off > limit).then(|| Hit {
                    i,
                    measured: off,
                    limit,
                    unit: "share",
                    bound,
                    bbox: None,
                    message: format!(
                        "the bone to \"{}\" is {:.1} percent {} than at rest (limit {:.1})",
                        rig.joints[k].name,
                        off * 100.0,
                        if ratio > hi { "longer" } else { "shorter" },
                        limit * 100.0
                    ),
                }))
            });
        }
        if out.tested == 0 {
            out.skip("no rig in the samples is declared rigid");
        }
    }
}

// ---------- rig.side ----------
static SIDE: Law = Law {
    id: "rig.side",
    title: "Joints on their own side",
    law: "Every joint of a rig declared rigid sits on the side of its parent where the rest pose has it, and is not \
        mirrored.",
    grade: Level::Fail,
    needs: &[Need::Rigs],
    params: &[Param {
        name: "off_deg",
        default: 10.0,
        unit: "deg",
        source: "choice: in a rigid rig the angle is 0; a thumb on the wrong side is off by far more",
    }],
    proof:
        "A joint of a rigid rig only turns. Its own turn does not move it, and the turn of its parent moves it with \
        the parent, so in the space of the parent it stays at its rest place: the angle between the two directions is \
        0. A turn also keeps the sign of the determinant, so a joint whose sign against its parent differs from the \
        rest pose is a mirror image: no turn makes a right hand from a left one. The error of the angle is rounding.",
    limits:
        "Only rigs with rigid true. It finds a thumb, finger or limb that is mounted on the wrong side or mirrored \
        after the rest pose. A hand that is wrong in the rest pose itself, or a skin bound to the wrong joints, looks \
        right to it. A thumb bent too far is left to rig.limit.",
    fix: "keep the translation of the joint at rest and only turn it; do not scale by -1 to make the other hand, but \
        build a mirrored rig with its own rest pose",
};
struct Sides;

impl Check for Sides {
    fn law(&self) -> &'static Law {
        &SIDE
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let limit = cx.param(&SIDE, "off_deg");
        for (id, rig) in rigid(film) {
            let joints: Vec<usize> = (0..rig.joints.len()).filter(|k| rig.joints[*k].parent.is_some()).collect();
            walk(film, out, &SIDE, (id, rig), &joints, &|i, k, world| {
                let (j, p) = (&rig.joints[k], rig.joints[k].parent.unwrap_or(0));
                let (name, over) = (&j.name, &rig.joints[p].name);
                let at = Pose::split(&world[p]).ok_or("its parent is flat or has shear")?;
                let (now, rest) = (math::det3(&world[k]) * math::det3(&world[p]), math::det3(&j.rest));
                if now == 0.0 || rest == 0.0 || !now.is_finite() {
                    return Err("it is flat");
                }
                let hit = |measured, limit, unit, bound, message| Hit {
                    i,
                    measured,
                    limit,
                    unit,
                    bound,
                    bbox: None,
                    message,
                };
                if (now < 0.0) != (rest < 0.0) {
                    let m = format!("\"{name}\" is a mirror image of its rest pose, against its parent \"{over}\"");
                    return Ok(Some(hit(1.0, 0.0, "mirrored", 0.0, m)));
                }
                let offset = sub(math::origin(&world[k]), at.t);
                let here = math::rotate(math::quat_inv(at.q), offset);
                let there = math::hadamard(at.s, math::origin(&j.rest));
                let size = math::max_abs(&at.t).max(math::max_abs(&math::origin(&world[k])));
                let least = len(here).min(len(there));
                if least <= 1e6 * noise(size) {
                    return Ok(None); // on top of its parent: there is no side
                }
                let angle = len(math::cross(here, there)).atan2(dot(here, there)).to_degrees();
                // Pose::split allows columns that are off square by 1e-5
                let bound = (4.0 * noise(size) / least + 2e-5).to_degrees();
                Ok((angle > limit).then(|| {
                    let m = format!(
                        "\"{name}\" sits {angle:.0} degrees away from where \"{over}\" holds it at rest (limit {limit:.0})"
                    );
                    hit(angle, limit, "deg", bound, m)
                }))
            });
        }
        if out.tested == 0 {
            out.skip("no rig in the samples is declared rigid and has a joint with a parent");
        }
    }
}

// ---------- rig.limit ----------
static LIMIT: Law = Law {
    id: "rig.limit",
    title: "Joints within their limits",
    law: "A joint stays inside its declared limit.",
    grade: Level::Fail,
    needs: &[Need::Rigs],
    params: &[Param {
        name: "slack",
        default: 0.1,
        unit: "deg",
        source: "choice: rounding of tools; the limit is the user's",
    }],
    proof: "The rotation away from rest is inverse(rest) x inverse(parent) x joint. Every rotation is one twist about \
        the declared axis followed by one swing whose axis is square to it, and the two are unique unless the swing is \
        180 degrees. Both angles are compared with the declared numbers. The error is under 0.002 degree, from the \
        1e-5 that a matrix may be off square.",
    limits: "Only declared limits. A joint without a parent has nothing to turn against. A twist is known up to whole \
        turns, so 350 degrees reads as -10. The limits of a hand are those that you write for each finger and thumb; \
        there is no table of human joints here.",
    fix: "clamp the joint, or correct the axis: it is given in the space of the joint at rest",
};
struct Limits;

/// Twist about axis and swing off it, in degrees.
fn twist_swing(q: math::Quat, axis: [f64; 3]) -> (f64, f64) {
    let v = [q[0], q[1], q[2]];
    let along = dot(v, axis);
    let across = len(sub(v, math::scale(axis, along)));
    let twist = 2.0 * along.atan2(q[3]).to_degrees();
    let twist = if twist > 180.0 {
        twist - 360.0
    } else if twist <= -180.0 {
        twist + 360.0
    } else {
        twist
    };
    (twist, 2.0 * across.atan2(q[3].hypot(along)).to_degrees())
}

impl Check for Limits {
    fn law(&self) -> &'static Law {
        &LIMIT
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let slack = cx.param(&LIMIT, "slack");
        for (id, rig) in &film.rigs {
            let joints: Vec<usize> = (0..rig.joints.len()).filter(|k| rig.joints[*k].limit.is_some()).collect();
            walk(film, out, &LIMIT, (id, rig), &joints, &|i, k, world| {
                let j = &rig.joints[k];
                let (Some(limit), Some(p)) = (&j.limit, j.parent) else {
                    return Err("it has a limit but no parent to turn against");
                };
                let axis = math::unit(limit.axis).ok_or("the axis of its limit has no length")?;
                let up = math::mul(&world[p], &j.rest);
                let away = math::inverse(&up).map(|m| math::mul(&m, &world[k])).and_then(|m| Pose::split(&m));
                let away = away.ok_or("it is flat or has shear")?;
                if away.s.iter().any(|s| *s < 0.0) {
                    return Err("it is mirrored, so it has no rotation from rest");
                }
                let (twist, swing) = twist_swing(away.q, axis);
                if !(twist.is_finite() && swing.is_finite()) {
                    return Err("its rotation is not a usable number");
                }
                let hit = |measured: f64, limit: f64, message| Hit {
                    i,
                    measured,
                    limit,
                    unit: "deg",
                    bound: 2e-3,
                    bbox: None,
                    message,
                };
                if swing > limit.swing_deg + slack {
                    let m = format!("\"{}\" swings {swing:.1} degrees (limit {:.1})", j.name, limit.swing_deg);
                    return Ok(Some(hit(swing, limit.swing_deg + slack, m)));
                }
                // near a half turn of swing the twist can be anything
                if swing > 179.0 {
                    return Err("it swings by half a turn, and then its twist is not defined");
                }
                let [a, b] = limit.twist_deg;
                // the whole turn that brings the twist closest to the range
                let over = |t: f64| (a - t).max(t - b);
                let near = [twist, twist - 360.0, twist + 360.0].into_iter().fold(twist, |m, t| {
                    if over(t) < over(m) {
                        t
                    } else {
                        m
                    }
                });
                Ok((over(near) > slack).then(|| {
                    let m =
                        format!("\"{}\" turns to {twist:.1} degrees about its axis (limits {a:.1} to {b:.1})", j.name);
                    hit(near, if near > b { b + slack } else { a - slack }, m)
                }))
            });
        }
        if out.tested == 0 {
            out.skip("no joint in the samples has a limit");
        }
    }
}

// ---------- spin.alias ----------
static SPIN: Law = Law {
    id: "spin.alias",
    title: "Spins turn the right way",
    law:
        "A declared spin moves by less than half a repeat from one frame to the next, so it does not look still, slow \
        or backwards.",
    grade: Level::Fail,
    needs: &[Need::Intent],
    params: &[],
    proof:
        "A shape that looks the same after 1/fold of a turn moves by fold x turns / fps repeats a frame. The eye joins \
        each frame to the nearest look-alike. That is the true one only when the step is under half a repeat (sampling \
        theorem); at half it is undecided, and above it another one is nearer. No rounding matters: it is one product \
        and one division.",
    limits: "Arithmetic on the declared numbers: whether the thing does turn at that speed is not tested. Motion blur \
        makes the effect weaker in a real video.",
    fix: "turn slower, use fewer spokes, or break the symmetry with one spoke that looks different",
};
struct Spins;

impl Check for Spins {
    fn law(&self) -> &'static Law {
        &SPIN
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        for s in &film.intent.spins {
            out.tested();
            let step = s.fold as f64 * s.turns_per_second.abs() / film.header.fps;
            if step < 0.5 {
                continue;
            }
            let (from, to) = (s.from.unwrap_or(0.0).max(0.0), s.to.unwrap_or(f64::MAX).min(film.header.duration));
            if from >= to {
                continue;
            }
            let first = (0..film.samples.len()).rfind(|i| film.samples[*i].t <= from).unwrap_or(0);
            // what the eye sees: the nearest repeat
            let seen = step - step.round();
            let looks = if seen.abs() < 1e-6 {
                "still"
            } else if (seen.abs() - 0.5).abs() < 1e-6 {
                "to flip to and fro"
            } else if seen < 0.0 {
                "to turn backwards"
            } else {
                "to turn too slowly"
            };
            out.push(Finding {
                check: SPIN.id,
                level: Level::Fail,
                from,
                to,
                line: film.lines[first],
                seen: vec![Seen { id: s.of.clone(), t: from, bbox: None }],
                measured: step,
                limit: 0.5,
                unit: "repeats a frame",
                bound: 0.0,
                basis: Basis::Record,
                message: format!(
                    "\"{}\" moves {step:.2} repeats a frame ({} fold, {} turns a second at {} fps) and seems {looks}",
                    s.of, s.fold, s.turns_per_second, film.header.fps
                ),
                waived: None,
            });
        }
        if out.tested == 0 {
            out.skip("no spin is declared");
        }
    }
}

#[cfg(test)]
#[path = "rig_tests.rs"]
mod tests;
