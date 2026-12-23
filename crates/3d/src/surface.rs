//! Checks on surfaces and light: depth.fight, texture.missing, light.none.
use crate::{geom::*, raster::Face, raster::Shape};
use film_core::{
    contract::*,
    film::Film,
    math,
    model::{ClipZ, Material, Sample, V3},
};
use std::{cell::OnceCell, collections::BTreeMap};

/// The checks of this file.
pub fn checks() -> Vec<Box<dyn Check>> {
    vec![Box::new(Fight), Box::new(Textures), Box::new(Dark)]
}

/// Nodes that are drawn with a material at a sample.
fn dressed<'a>(film: &'a Film, s: &'a Sample) -> impl Iterator<Item = (&'a str, &'a str, &'a Material)> + 'a {
    s.nodes.iter().flatten().filter(|n| n.1.visible && n.1.opacity > 0.0).filter_map(|(id, _)| {
        let def = film.nodes.get(id)?;
        let (name, m) = film.materials.get_key_value(def.material.as_ref()?)?;
        (def.mesh.is_some() || def.bounds.is_some()).then_some((id.as_str(), name.as_str(), m))
    })
}

// ---------- texture.missing ----------
static TEXTURE: Law = Law {
    id: "texture.missing",
    title: "Textures loaded",
    law: "Every texture of a material that is drawn did load.",
    grade: Level::Fail,
    needs: &[Need::Nodes, Need::Materials],
    params: &[],
    proof: "A plain fact in the film: the recorder saw that the picture was not there when the node was drawn.",
    limits:
        "It relies on the recorder. A texture that loaded with the wrong picture is not seen, and the node may lie \
        outside the frame.",
    fix: "wait for all textures before the first frame, and check the path of the file",
};
struct Textures;

impl Check for Textures {
    fn law(&self) -> &'static Law {
        &TEXTURE
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let mut used: BTreeMap<&str, Vec<(usize, &str)>> = BTreeMap::new();
        for (i, s) in film.samples.iter().enumerate() {
            for (node, name, m) in dressed(film, s).filter(|d| !d.2.textures.is_empty()) {
                let list = used.entry(name).or_default();
                if !m.textures.is_empty() && list.last().map(|l| l.0) != Some(i) {
                    list.push((i, node));
                }
            }
        }
        for (name, at) in used {
            out.tested();
            for t in film.materials[name].textures.iter().filter(|t| !t.loaded) {
                let hits = at.iter().map(|(i, node)| Hit {
                    i: *i,
                    measured: 1.0,
                    limit: 0.0,
                    unit: "missing",
                    bound: 0.0,
                    bbox: None,
                    message: format!(
                        "texture \"{}\" ({}) of material \"{name}\" did not load, on \"{node}\"",
                        t.name, t.slot
                    ),
                });
                let first = out.findings.len();
                report(film, out, &TEXTURE, Level::Fail, &format!("node:{}", at[0].1), hits.collect());
                out.findings[first..].iter_mut().for_each(|f| f.basis = Basis::Record);
            }
        }
        if out.tested == 0 {
            out.skip("no drawn material has a texture");
        }
    }
}

// ---------- light.none ----------
static LIGHT: Law = Law {
    id: "light.none",
    title: "Lit things have light",
    law: "While a material that needs light is drawn, something gives light, apart from moments shorter than hold, a dark start and times that are declared dark.",
    grade: Level::Fail,
    needs: &[Need::Nodes, Need::Materials, Need::Lights],
    params: &[Param {
        name: "hold",
        default: 1.0,
        unit: "s",
        source: "a shorter darkness is a fade or a blink that is meant (choice). A film that is dark whenever something lit is drawn fails at any length",
    }],
    proof:
        "Rendering equation: the light that leaves a surface is what it emits plus a share of what arrives. When no \
        light has an intensity over 0 and nothing drawn is emissive, nothing arrives, so a surface that emits nothing \
        is black.",
    limits: "A film that starts dark and in which a light comes on later is told as INFO: that is how a lamp is switched on. One lamp that points elsewhere, or is too far away, already passes. How bright the picture is, and where \
        shadows fall, is not tested. An environment map must be listed as a light of kind environment, or \
        as own_light of its material. A surface that lets light through, or has a shader of its own, may not be black: \
        UNSURE.",
    fix: "add a light or an environment map, use a material that needs no light, or declare the time as dark in the intent",
};
struct Dark;

impl Check for Dark {
    fn law(&self) -> &'static Law {
        &LIGHT
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let hold = cx.param(&LIGHT, "hold");
        let (mut hits, mut first, mut doubt, mut asked) = (Vec::new(), None, Vec::new(), 0);
        // the first sample with light on something that needs it
        let mut dawn = None;
        for (i, s) in film.samples.iter().enumerate() {
            let Some(lights) = &s.lights else { continue };
            if film.intent.dark.iter().any(|d| during(film, i, d.from, d.to)) {
                continue;
            }
            // what is black without light, and what may be
            let (needs, may): (Vec<_>, Vec<_>) = dressed(film, s)
                .filter(|d| d.2.lit && !d.2.emissive && !d.2.own_light)
                .partition(|d| !d.2.transparent && !d.2.inexact);
            if needs.is_empty() && may.is_empty() {
                continue;
            }
            asked += 1;
            let shines =
                |l: &film_core::model::Light| l.intensity > 0.0 && l.color.is_none_or(|c| c.iter().any(|x| *x > 0.0));
            if lights.iter().any(shines) || dressed(film, s).any(|d| d.2.emissive) {
                dawn.get_or_insert(i);
                out.tested();
                continue;
            }
            let Some((node, ..)) = needs.first() else {
                doubt.push(i);
                continue;
            };
            out.tested();
            first.get_or_insert(*node);
            let more = if needs.len() > 1 { format!(" and {} more are", needs.len() - 1) } else { " is".into() };
            hits.push(Hit {
                i,
                measured: 1.0,
                limit: 0.0,
                unit: "dark",
                bound: 0.0,
                bbox: None,
                message: format!("nothing gives light, so \"{node}\"{more} black"),
            });
        }
        if !doubt.is_empty() {
            let t = times(film, &doubt);
            out.unsure(format!(
                "nothing gives light, but what is drawn lets light through or has a shader of its own ({t})"
            ));
        }
        if let Some(node) = first {
            // dark whenever something lit is drawn: no fade, however short the film is
            let always = hits.len() == asked;
            let at = out.findings.len();
            let (mut night, day): (Vec<Hit>, Vec<Hit>) = hits.into_iter().partition(|h| dawn.is_some_and(|d| h.i < d));
            if let Some(d) = dawn {
                let t = film.samples[d].t;
                night.iter_mut().for_each(|h| h.message += &format!(" until a light comes on at {t:.3} s"));
            }
            report(film, out, &LIGHT, Level::Info, &format!("node:{node}"), night);
            report(film, out, &LIGHT, Level::Fail, &format!("node:{node}"), day);
            let new = out.findings.split_off(at);
            out.findings.extend(new.into_iter().filter(|f| always || f.to - f.from >= hold - 1e-9));
        }
        if out.tested == 0 && out.unsure.is_empty() {
            out.skip("no lit material is drawn while lights are recorded");
        }
    }
}

// ---------- depth.fight ----------
static FIGHT: Law = Law {
    id: "depth.fight",
    title: "Surfaces do not fight for depth",
    law: "Two surfaces that look different do not share one step of the depth buffer where they are seen.",
    grade: Level::Fail,
    needs: &[Need::Camera, Need::Nodes, Need::Meshes, Need::Materials],
    params: &[
        Param {
            name: "steps",
            default: 0.5,
            unit: "depth steps",
            source: "physical fact: closer than half a step, at least half of the pixels get the same number for both",
        },
        Param { name: "area", default: 16.0, unit: "pixels", source: "choice: a patch of 4 by 4 pixels can be seen to flicker" },
    ],
    proof: "Depth after projection is linear on the screen for each triangle, so the difference of two of them is too. \
        The part of their common area where it is under the limit is cut out exactly, as a polygon, and its rim is \
        moved in by half the diagonal of a pixel: the pixels whose middle lies in the patch cover what is left, so \
        there are at least so many. From that all parts are taken where another surface is nearer by over two steps, \
        each moved out by the same length and counted in full. So the reported number is the least that is seen. One step is 1 / (2^bits - 1) of the depth range, the same as z^2 (far - near) / \
        (near far 2^bits) at distance z.",
    limits: "Two materials that are the same in everything that the film says of them (colour, light, textures) give UNSURE: \
        where two such walls lie in one plane, nobody sees which one wins. Needs depth_bits, so nothing is said about a float depth buffer. Only true meshes with opaque materials, a \
        depth test and no depth offset. Where one of the two writes no depth or has holes, the answer is UNSURE: the order of \
        drawing decides. Two triangles with the same three corners give the same numbers and do not fight. A patch \
        that is made of triangles smaller than 2 pixels is not found. When things in front cover the patch in part, the answer may be UNSURE. A logarithmic depth buffer is not known to the format.",
    fix: "move one surface off the other, set a depth offset on the material, or raise near",
};
struct Fight;
/// Two nodes, with the area that is proven to be seen, the largest that may be, and whether both write depth without holes.
type Pair<'a> = (&'a str, &'a str, f64, f64, bool);
/// Is all that the film says about the looks of two nodes the same?
fn alike(film: &Film, a: &str, b: &str) -> bool {
    let of = |id: &str| film.nodes[id].material.as_ref().and_then(|m| film.materials.get(m));
    // drawn from one side or from both, and the extra fields of a recorder, change no colour
    let looks = |m: &Material| Material { id: String::new(), double_sided: false, ext: None, ..m.clone() };
    of(a).zip(of(b)).is_some_and(|(a, b)| looks(a) == looks(b))
}
/// Pairs of triangles that are compared in one sample.
const MOST_PAIRS: usize = 20_000_000;

/// Half the diagonal of a pixel: every place on the screen has the middle of a pixel at most this far away.
const REACH: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// The part of a polygon that lies in a face, whose sides are first moved out by some pixels.
fn inside(poly: Vec<[f64; 2]>, g: &Face, out: f64) -> Vec<[f64; 2]> {
    g.lines().fold(poly, |p, e| if p.len() < 3 { vec![] } else { cut(&p, |q| e[0] * q[0] + e[1] * q[1] + e[2] + out) })
}
fn meet(a: &[f64; 4], b: &[f64; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}
fn middle(p: &[[f64; 2]]) -> [f64; 2] {
    let n = p.len().max(1) as f64;
    p.iter().fold([0.0; 2], |m, q| [m[0] + q[0] / n, m[1] + q[1] / n])
}

struct Drawn<'a> {
    id: &'a str,
    material: &'a str,
    /// may fight: a true opaque mesh with a depth test and without depth offset
    able: bool,
    /// it writes its depth, everywhere
    plain: bool,
    /// it has no depth test, so it may lie over anything
    over: bool,
    part: Part<'a>,
    /// what surely holds all of it on the screen, and in depth: enough to leave most things alone
    around: ([f64; 4], (f64, f64)),
    /// the corners of a box around it in the world
    hull: Option<[V3; 8]>,
    /// its faces, worked out when something comes near it
    exact: OnceCell<Exact>,
}
/// The faces of a node, their box on the screen, and their range of depth.
#[derive(Default)]
struct Exact {
    shape: Shape,
    rect: [f64; 4],
    near: (f64, f64),
}
impl Drawn<'_> {
    fn exact(&self, eye: &Eye, welds: &Welds) -> &Exact {
        self.exact.get_or_init(|| {
            let shape = self.part.shape(eye, welds).unwrap_or_default();
            let mut rect = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            let mut near = (f64::MAX, f64::MIN);
            for f in shape.faces() {
                rect = [
                    rect[0].min(f.rect()[0]),
                    rect[1].min(f.rect()[1]),
                    rect[2].max(f.rect()[2]),
                    rect[3].max(f.rect()[3]),
                ];
                near = (near.0.min(f.range().0), near.1.max(f.range().1));
            }
            Exact { shape, rect, near }
        })
    }
}
/// Can the two come within so much depth of each other somewhere on the screen? Boxes and ranges of depth, side by side.
fn close(a: &([f64; 4], (f64, f64)), b: &([f64; 4], (f64, f64)), limit: f64) -> bool {
    meet(&a.0, &b.0) && a.1 .0 - limit <= b.1 .1 && b.1 .0 - limit <= a.1 .1
}

/// A thing that is drawn, and whether it has no depth test, so that it may lie over anything.
type Over<'a> = (&'a Exact, bool);
/// Pixels of the fight between two nodes: proven to be seen, and largest that may be seen. A patch counts with the area
/// that is left when its rim is moved in by REACH. The pixels whose middle lies in the patch cover all of that, so there
/// are at least so many of them, and a sliver between the middles of pixels counts nothing.
fn fight<'a>(
    a: &'a Exact,
    b: &'a Exact,
    // everything that is drawn and whose box meets this one
    over: &dyn Fn(&[f64; 4]) -> Vec<Over<'a>>,
    step: f64,
    steps: f64,
    size: [f64; 2],
) -> (f64, f64) {
    let (mut sure, mut may) = (0.0, 0.0);
    let limit = steps * step;
    let near = |f: &Face, o: &Exact| {
        meet(f.rect(), &o.rect) && f.range().1 + limit >= o.near.0 && f.range().0 - limit <= o.near.1
    };
    let mine: Vec<Face> = a.shape.faces().filter(|f| near(f, b)).collect();
    let yours: Vec<Face> = b.shape.faces().filter(|f| near(f, a)).collect();
    if mine.len().saturating_mul(yours.len()) > MOST_PAIRS {
        return (0.0, f64::INFINITY);
    }
    for f in &mine {
        for g in &yours {
            if !meet(f.rect(), g.rect()) || f.range().0 - limit > g.range().1 || g.range().0 - limit > f.range().1 {
                continue;
            }
            // the same corners give the same numbers
            if f.pts.len() == g.pts.len() && f.pts.iter().all(|p| g.pts.contains(p)) {
                continue;
            }
            let frame = [[0.0, 0.0], [size[0], 0.0], size, [0.0, size[1]]];
            let d = [0, 1, 2].map(|i| f.plane()[i] - g.plane()[i]);
            // where the gap is under the limit, moved in by REACH along the slope
            let band = limit - d[0].hypot(d[1]) * REACH;
            let mut p = inside(inside(frame.to_vec(), f, -REACH), g, -REACH);
            for s in [1.0, -1.0] {
                p = cut(&p, |q| band + s * (d[0] * q[0] + d[1] * q[1] + d[2]));
            }
            let patch = area(&p);
            if p.len() < 3 || patch <= 0.0 || patch.is_nan() {
                continue;
            }
            let (mut hidden, mut covered) = (0.0, false);
            let m = middle(&p);
            for (o, on_top) in over(f.rect()) {
                for h in o.shape.faces().filter(|h| meet(h.rect(), f.rect())) {
                    if on_top {
                        hidden += area(&inside(p.clone(), &h, REACH));
                        continue;
                    }
                    if !h.plane()[0].is_finite() {
                        // seen from its side: count all of it when it may be nearer
                        hidden += if h.range().1 > f.range().0 { area(&inside(p.clone(), &h, REACH)) } else { 0.0 };
                        continue;
                    }
                    // what lies in front by over two steps, moved out by REACH
                    let e = [0, 1, 2].map(|i| h.plane()[i] - f.plane()[i]);
                    let front = |q: &[f64; 2]| e[0] * q[0] + e[1] * q[1] + e[2] - 2.0 * step;
                    let slope = e[0].hypot(e[1]) * REACH;
                    hidden += area(&cut(&inside(p.clone(), &h, REACH), |q| front(q) + slope));
                    covered |= o.shape.sure && h.holds(m[0], m[1]) && front(&m) > 0.0;
                }
            }
            sure += (patch - hidden).max(0.0);
            // the middle of the patch stands for it when it is hidden for certain
            may += if covered { 0.0 } else { patch };
        }
    }
    (sure, may)
}

impl Check for Fight {
    fn law(&self) -> &'static Law {
        &FIGHT
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let Some(bits) = film.header.depth_bits else { return out.skip("needs depth_bits in the header") };
        let (steps, least) = (cx.param(&FIGHT, "steps"), cx.param(&FIGHT, "area"));
        let range = if film.header.clip_z == Some(ClipZ::NegOneOne) { 2.0 } else { 1.0 };
        let step = range / (2f64.powi(bits.min(64) as i32) - 1.0);
        let ids: Vec<&str> = film.nodes.keys().map(|k| k.as_str()).collect();
        let mut hits: BTreeMap<(&str, &str), Vec<Hit>> = BTreeMap::new();
        let mut doubts: BTreeMap<(&str, &str, bool), Vec<usize>> = BTreeMap::new();
        // answers of a sample, which hold as long as nothing moves
        let mut last: Option<(usize, Vec<Pair>)> = None;
        let welds = Welds::default();
        let mut compared = false;
        for i in 0..film.samples.len() {
            let Some(eye) = Eye::new(film, i) else { continue };
            let same = last.as_ref().is_some_and(|(k, _)| {
                let (a, b) = (&film.samples[*k], &film.samples[i]);
                a.camera == b.camera && a.nodes == b.nodes
            });
            if !same {
                let mut all = Vec::new();
                for p in parts(film, i, &ids).into_iter().filter(|p| !p.see_through()) {
                    let material = film.nodes[p.id].material.as_deref();
                    let able = p.mesh.is_some() && p.material.is_some_and(|m| !m.depth_offset && m.depth_test);
                    let over = p.material.is_some_and(|m| !m.depth_test);
                    // the box of the mesh itself: bounds that were written down may be a little too small
                    let hull = p.mesh.and_then(|m| film.mesh_bounds.get(&m.id)).copied().or(p.bounds);
                    let hull = hull.map(|b| math::corners(&p.state.world, &b));
                    // numbers that are not finite, or far too large, draw nothing
                    let good = |c: &V3| eye.to_frame.clip(*c).iter().all(|x| x.abs() <= 1e100);
                    if hull.is_some_and(|h| !h.iter().all(good)) {
                        continue;
                    }
                    let every = ([f64::MIN, f64::MIN, f64::MAX, f64::MAX], (f64::MIN, f64::MAX));
                    let around = hull.and_then(|h| eye.span(&h)).map_or(every, |(r, z)| {
                        // rounding, and the edge that a cut at the far or the near plane makes
                        let e = 1e-6 * (1.0 + r[2] - r[0] + r[3] - r[1]);
                        ([r[0] - e, r[1] - e, r[2] + e, r[3] + e], (z.0 - 1e-12, z.1 + 1e-12))
                    });
                    all.push(Drawn {
                        id: p.id,
                        material: material.unwrap_or(""),
                        able,
                        plain: p.hides(),
                        over,
                        part: p,
                        around,
                        hull,
                        exact: OnceCell::new(),
                    });
                }
                let (apart, limit) = (Apart::new(&eye), steps * step);
                let mut found = Vec::new();
                for (n, a) in all.iter().enumerate().filter(|a| a.1.able) {
                    for b in all[n + 1..].iter().filter(|b| b.able && b.material != a.material) {
                        compared = true;
                        if !close(&a.around, &b.around, limit) {
                            continue;
                        }
                        // most neighbours have a plane between them: a thing on a floor, two things side by side
                        let free = |(k, (p, q)): (&Apart, (&[V3; 8], &[V3; 8]))| k.by(p, q, limit);
                        if apart.as_ref().zip(a.hull.as_ref().zip(b.hull.as_ref())).is_some_and(free) {
                            continue;
                        }
                        let (x, y) = (a.exact(&eye, &welds), b.exact(&eye, &welds));
                        if !close(&(x.rect, x.near), &(y.rect, y.near), limit) {
                            continue;
                        }
                        let over = |r: &[f64; 4]| -> Vec<(&Exact, bool)> {
                            all.iter()
                                .filter(|o| meet(&o.around.0, r))
                                .map(|o| (o.exact(&eye, &welds), o.over))
                                .filter(|(e, _)| meet(&e.rect, r))
                                .collect()
                        };
                        let (sure, may) = fight(x, y, &over, step, steps, film.header.size);
                        if may >= least || sure >= least {
                            found.push((a.id, b.id, sure, may, a.plain && b.plain));
                        }
                    }
                }
                last = Some((i, found));
            }
            for (a, b, sure, _, plain) in last.iter().flat_map(|l| &l.1) {
                if *sure < least || !plain || alike(film, a, b) {
                    doubts.entry((a, b, *plain)).or_default().push(i);
                    continue;
                }
                hits.entry((a, b)).or_default().push(Hit {
                    i,
                    measured: *sure,
                    limit: least,
                    unit: "pixels",
                    bound: 1e-6 * sure.max(1.0),
                    bbox: None,
                    message: format!(
                        "\"{a}\" and \"{b}\" lie in one depth step on at least {sure:.0} pixels and will flicker (limit {least:.0})"
                    ),
                });
            }
        }
        if compared {
            out.tested();
        } else {
            out.skip("no two true opaque meshes with different materials are drawn together");
        }
        for ((a, b, plain), at) in doubts {
            let t = times(film, &at);
            let why = if plain {
                "other things may cover the place"
            } else {
                "one of them writes no depth or has holes, so the order of drawing may settle it"
            };
            let why = if alike(film, a, b) {
                "their materials look the same in the film, so it may not be seen"
            } else {
                why
            };
            out.unsure(format!("\"{a}\" and \"{b}\" share a depth step, but {why} ({t})"));
        }
        for ((a, b), list) in hits {
            let first = out.findings.len();
            report(film, out, &FIGHT, Level::Fail, &format!("node:{a}"), list);
            for f in &mut out.findings[first..] {
                f.seen.push(Seen { id: format!("node:{b}"), ..f.seen[0].clone() });
            }
        }
    }
}

#[cfg(test)]
#[path = "surface_tests.rs"]
mod tests;
