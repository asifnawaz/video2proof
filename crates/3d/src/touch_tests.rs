use super::*;
use crate::scene::*;
use film_core::{model::*, testkit::*};

fn joint(name: &str, parent: Option<usize>) -> Joint {
    Joint { name: name.into(), parent, rest: math::IDENTITY, limit: None }
}
fn contact(a: &str, on: &str) -> Contact {
    Contact { a: a.into(), on: on.into(), from: 0.0, to: 1.0, offset: 0.0, gap: None, slide: None }
}
/// A foot (one joint) on a floor through 0, or on a solid deck whose top is at 0.
fn step(
    sparse: bool,
    on: &str,
    c: impl Fn(&mut Contact),
    foot: impl Fn(f64) -> V3,
    deck: impl Fn(f64) -> Mat4,
) -> Film {
    let mut m = Make::frames([100.0, 100.0], 10.0, 1.0, |_, t| Sample {
        nodes: Some([("deck".to_string(), placed(deck(t)))].into()),
        rigs: Some([("body".to_string(), vec![math::translation(foot(t))])].into()),
        ..at(t)
    });
    if sparse {
        m.header.sampling = Sampling::Sparse;
        m.samples = vec![m.samples[0].clone(), Sample { t: 1.0, ..m.samples[9].clone() }];
        m.samples[1].nodes = Some([("deck".to_string(), placed(deck(1.0)))].into());
        m.samples[1].rigs = Some([("body".to_string(), vec![math::translation(foot(1.0))])].into());
    }
    m.def(Line::Node(solid_box("deck", [[-1.0, -0.4, -1.0], [1.0, 0.0, 1.0]])));
    m.def(Line::Ground(Ground { id: "floor".into(), point: [0.0; 3], normal: [0.0, 2.0, 0.0] }));
    m.def(Line::Rig(Rig { id: "body".into(), rigid: true, joints: vec![joint("foot", None)], ext: None }));
    let mut one = contact("joint:body/foot", on);
    c(&mut one);
    m.def(Line::Intent(Intent { contacts: vec![one], ..Default::default() }));
    m.build()
}
fn still(_: f64) -> Mat4 {
    math::IDENTITY
}
const FLOOR: &str = "ground:floor";
const DECK: &str = "node:deck";

// ---------- touch.gap ----------
#[test]
fn good_touch_gap() {
    for on in [FLOOR, DECK] {
        let r = go(Rests, &step(false, on, |c| c.offset = 0.1, |t| [0.2 * t, 0.115, 0.0], still));
        assert_eq!(r.verdict, Verdict::Pass, "1.5 cm over the sole: {r:?}");
    }
    // it lifts off after its time
    let r = go(Rests, &step(false, FLOOR, |c| c.to = 0.5, |t| [0.0, (t - 0.45).max(0.0) * 9.0, 0.0], still));
    assert_eq!(r.verdict, Verdict::Pass, "{r:?}");
    // a crate on the floor, turned by a quarter
    let crate_on = |lift: f64| {
        let mut f = step(false, FLOOR, |_| {}, |_| [0.0; 3], |_| math::translation([0.0, 0.4 + lift, 0.0]));
        f.intent.contacts[0].a = DECK.into();
        go(Rests, &f).verdict
    };
    assert_eq!((crate_on(0.0), crate_on(0.03), crate_on(-0.03)), (Verdict::Pass, Verdict::Fail, Verdict::Fail));
}

#[test]
fn bad_touch_gap() {
    for on in [FLOOR, DECK] {
        // it rises by 1 cm a frame: over 2 cm from the fourth frame on, 9 cm at the last
        let film = step(false, on, |_| {}, |t| [0.0, 0.1 * t, 0.0], still);
        let r = go(Rests, &film);
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
        let f = &r.findings[0];
        assert!((f.from - 0.3).abs() < 1e-9 && f.to == 1.0 && (f.measured - 0.09).abs() < 1e-12, "{f:?}");
        assert!((go(Rests, &shifted(&film, 3)).findings[0].from - 0.6).abs() < 1e-9);
        let r = go(Rests, &step(false, on, |_| {}, |_| [0.0, -0.05, 0.0], still));
        assert!(r.verdict == Verdict::Fail && r.findings[0].message.contains("sinks"), "{r:?}");
    }
    // a limit in units, with a scene in centimetres
    let mut film = step(false, FLOOR, |c| c.gap = Some(0.5), |_| [0.0, 0.6, 0.0], still);
    film.header.metres_per_unit = 0.01;
    let f = go(Rests, &film).findings.remove(0);
    assert!((f.measured - 0.006).abs() < 1e-12 && (f.limit - 0.005).abs() < 1e-12);
}

#[test]
fn a_fault_between_two_samples_is_found_and_is_info() {
    // the deck, 0.4 m thick, turns by 179 degrees about its own middle. Both samples show the foot on it, and half way
    // the deck stands upright with the foot in its middle, 0.2 m deep
    let turn = |t: f64| {
        let q = math::quat_axis([0.0, 0.0, 1.0], (179.0 * t).to_radians());
        math::Pose { t: [0.0, -0.2, 0.0], q, s: [1.0; 3] }.matrix()
    };
    let mut film = step(true, DECK, |_| {}, |_| [0.0; 3], turn);
    film.nodes.get_mut("deck").unwrap().bounds = Some([[-1.0, -0.2, -1.0], [1.0, 0.2, 1.0]]);
    let r = go(Rests, &film);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Info, 1), "{r:?}");
    let f = &r.findings[0];
    assert_eq!(f.basis, Basis::Between);
    // the depth is 0.2 (1 - |cos|) of the angle, which is over 2 cm from acos 0.9 on
    let edge = 0.9f64.acos().to_degrees() / 179.0;
    assert!((f.from - edge).abs() < 2e-3 && (f.to - (180.0 / 179.0 - edge)).abs() < 2e-3, "{f:?} {edge}");
    assert!((f.measured - 0.2).abs() < 2e-3, "{f:?}");
}

#[test]
fn a_joint_on_a_mesh() {
    let on_mesh = |y: f64| {
        let mut f = step(false, DECK, |_| {}, |_| [0.3, y, 0.2], still);
        let b = f.nodes["deck"].bounds.unwrap();
        f.meshes.insert("deck".into(), cube("deck", b));
        let deck = f.nodes.get_mut("deck").unwrap();
        (deck.solid, deck.mesh) = (Solid::No, Some("deck".into()));
        let r = go(Rests, &f);
        (r.verdict, r.findings.first().map_or(0.0, |f| f.measured))
    };
    assert_eq!(on_mesh(0.01).0, Verdict::Pass);
    let (up, down) = (on_mesh(0.07), on_mesh(-0.07));
    assert!(up.0 == Verdict::Fail && (up.1 - 0.07).abs() < 1e-12);
    assert!(down.0 == Verdict::Fail && (down.1 - 0.07).abs() < 1e-12);
}

/// A boot of 20 cm on a floor that is a plane, a thin box or a patch, all true meshes. It sinks from half the time on.
fn boot(floor: &str, deep: f64, far: f64) -> Film {
    let mut m = Make::frames([100.0, 100.0], 10.0, 1.0, |_, t| Sample {
        nodes: Some(
            [
                ("boot".to_string(), at_place(far, if t < 0.5 { 0.1 } else { 0.1 - deep }, 0.0)),
                // a plane that stands upright by itself and is laid down by its matrix, as in three.js
                (
                    "floor".to_string(),
                    placed(
                        math::Pose {
                            t: [0.0; 3],
                            q: math::quat_axis([1.0, 0.0, 0.0], -std::f64::consts::FRAC_PI_2),
                            s: [1.0; 3],
                        }
                        .matrix(),
                    ),
                ),
            ]
            .into(),
        ),
        ..at(t)
    });
    body(&mut m, "boot", half(0.1));
    if floor == "box" {
        body(&mut m, "floor", [[-5.0, -5.0, -0.3], [5.0, 5.0, 0.0]]);
    } else {
        let positions = vec![
            [-5.0, 5.0, 0.0],
            [5.0, 5.0, 0.0],
            [-5.0, -5.0, 0.0],
            [5.0, -5.0, if floor == "hill" { 0.5 } else { 0.0 }],
        ];
        m.def(Line::Mesh(Mesh {
            id: "floor".into(),
            positions,
            triangles: vec![[0, 2, 1], [2, 3, 1]],
            error: 0.0,
            ext: None,
        }));
        m.def(Line::Material(paint("floor")));
        m.def(Line::Node(NodeDef { mesh: Some("floor".into()), material: Some("floor".into()), ..node("floor") }));
    }
    m.def(Line::Intent(Intent { contacts: vec![contact("node:boot", "node:floor")], ..Default::default() }));
    m.build()
}
#[test]
fn a_node_on_a_mesh_floor() {
    for floor in ["plane", "box"] {
        for (deep, word) in [(0.06, "sinks in"), (-0.06, "floats")] {
            let f = boot(floor, deep, 0.0);
            let r = go(Rests, &f);
            assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{floor}: {r:?}");
            assert!((r.findings[0].from - 0.5).abs() < 1e-9 && (r.findings[0].measured - 0.06).abs() < 1e-6, "{r:?}");
            assert!(r.findings[0].message.contains(word), "{r:?}");
            // up and down is no slide
            assert_eq!(go(Stays, &f).verdict, Verdict::Pass, "{floor}");
        }
        assert_eq!(go(Rests, &boot(floor, 0.0, 0.0)).verdict, Verdict::Pass);
    }
    // beside the plane nothing is known of what it stands on, and it floats beside the box
    assert_eq!(go(Rests, &boot("plane", 0.0, 9.0)).verdict, Verdict::Unsure);
    assert_eq!(go(Rests, &boot("box", 0.0, 9.0)).verdict, Verdict::Fail);
    assert_eq!(go(Rests, &boot("hill", 0.06, 0.0)).verdict, Verdict::Unsure);
    // over the ground it does slide
    let mut f = boot("plane", 0.0, 0.0);
    for (i, s) in f.samples.iter_mut().enumerate() {
        s.nodes.as_mut().unwrap().insert("boot".into(), at_place(0.0, 0.1, 0.01 * i as f64));
    }
    let r = go(Stays, &f);
    assert!(r.verdict == Verdict::Fail && (r.findings[0].measured - 0.09).abs() < 1e-9, "{r:?}");
}

/// Three kinds of contact at random. The slow way measures the height over a turned plane by Pythagoras from three
/// points on it, and the distance to a box by a search over its six sides.
#[test]
fn prop_touch_gap() {
    let (mut r, mut bad, mut good, mut left_out) = (Rng(61), 0, 0, 0);
    for round in 0..900 {
        let kind = round % 3;
        let pose = turned(&mut r, 2.0);
        let (world, b) = (pose.matrix(), [[-1.0, -0.4, -1.0], [1.0, 0.0, 1.0]]);
        let (n, o) = (math::unit(r.point(1.0)).unwrap(), r.point(2.0));
        let limit = 0.3;
        // height over the plane from its distance to a far point below it: |p - o - s n|^2 = h'^2 + ..
        let height = |p: V3| {
            let (up, down) = (math::add(o, n), sub(o, n));
            let (x, y) = (len(sub(p, up)), len(sub(p, down)));
            (y * y - x * x) / 4.0
        };
        let point = if kind == 1 {
            let q = [0, 1, 2].map(|i| r.range(b[0][i] - 0.5, b[1][i] + 0.5));
            math::point(&world, q)
        } else {
            math::add(o, r.point(0.8))
        };
        let truth = match kind {
            0 => height(point),
            1 => {
                // search each side with steps that get finer around the best
                let mut best = f64::MAX;
                for side in 0..6 {
                    let (i, j, k) = (side / 2, (side / 2 + 1) % 3, (side / 2 + 2) % 3);
                    let (mut mid, mut half) = ([0.5, 0.5], 0.5);
                    for _ in 0..25 {
                        let mut near = (f64::MAX, mid);
                        for a in -4..=4 {
                            for c in -4..=4 {
                                let uv = [mid[0] + half * a as f64 / 4.0, mid[1] + half * c as f64 / 4.0]
                                    .map(|x| x.clamp(0.0, 1.0));
                                let mut q = [0.0; 3];
                                q[i] = b[side % 2][i];
                                q[j] = b[0][j] + (b[1][j] - b[0][j]) * uv[0];
                                q[k] = b[0][k] + (b[1][k] - b[0][k]) * uv[1];
                                let d = len(sub(math::point(&world, q), point));
                                if d < near.0 {
                                    near = (d, uv)
                                }
                            }
                        }
                        (mid, half) = (near.1, half * 0.5);
                        best = best.min(near.0);
                    }
                }
                let q = math::point(&math::inverse(&world).unwrap(), point);
                if (0..3).all(|i| q[i] > b[0][i] && q[i] < b[1][i]) {
                    -best
                } else {
                    best
                }
            }
            _ => math::corners(&world, &b).iter().map(|p| height(*p)).fold(f64::MAX, f64::min),
        };
        if (truth.abs() - limit).abs() < 1e-5 {
            left_out += 1;
            continue;
        }
        let on = if kind == 1 { DECK } else { FLOOR };
        let mut film = step(false, on, |c| c.gap = Some(limit), |_| point, |_| world);
        film.grounds.insert("floor".into(), Ground { id: "floor".into(), point: o, normal: math::scale(n, 3.0) });
        if kind == 2 {
            film.intent.contacts[0].a = DECK.into()
        }
        let got = go(Rests, &film);
        assert_eq!(
            got.verdict,
            if truth.abs() > limit { Verdict::Fail } else { Verdict::Pass },
            "round {round}: {truth} {got:?}"
        );
        if truth.abs() > limit {
            assert!((got.findings[0].measured - truth.abs()).abs() < 1e-5, "{truth} {got:?}");
            bad += 1
        } else {
            good += 1
        }
    }
    println!("touch.gap: {bad} off, {good} in touch, {left_out} left out near the limit");
    assert!(bad > 200 && good > 200 && left_out < 10);
}

// ---------- touch.slide ----------
#[test]
fn good_touch_slide() {
    // the foot goes with the deck, which drives and turns
    let drive =
        |t: f64| math::Pose { t: [3.0 * t, 0.0, -t], q: math::quat_axis([0.0, 1.0, 0.0], t), s: [1.0; 3] }.matrix();
    let foot = |t: f64| math::point(&drive(t), [0.5, 0.0, 0.25]);
    let r = go(Stays, &step(false, DECK, |_| {}, foot, drive));
    assert_eq!(r.verdict, Verdict::Pass, "{r:?}");
    assert_eq!(
        go(Stays, &step(false, FLOOR, |_| {}, |t| [0.0, t, 0.0], still)).verdict,
        Verdict::Pass,
        "up is no slide"
    );
    // a new place after a cut is a new landing
    let mut film = step(false, FLOOR, |_| {}, |t| [if t < 0.5 { 0.0 } else { 2.0 }, 0.0, 0.0], still);
    assert_eq!(go(Stays, &film).verdict, Verdict::Fail);
    film.header.cuts = vec![0.5];
    assert_eq!(go(Stays, &film).verdict, Verdict::Pass);
}

#[test]
fn bad_touch_slide() {
    // the foot slides by 3 cm a frame, 27 cm in all; over 2 cm from the second frame on
    for on in [FLOOR, DECK] {
        let film = step(false, on, |_| {}, |t| [0.18 * t, 0.0, 0.24 * t], still);
        let r = go(Stays, &film);
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
        let f = &r.findings[0];
        assert!((f.measured - 0.27).abs() < 1e-12 && (f.from - 0.1).abs() < 1e-9 && f.to == 1.0, "{f:?}");
        assert!((go(Stays, &shifted(&film, 3)).findings[0].from - 0.4).abs() < 1e-9);
    }
    // standing still in the world while the deck drives off is a slide of the deck's way
    let r = go(Stays, &step(false, DECK, |c| c.slide = Some(0.5), |_| [0.0; 3], |t| math::translation([t, 0.0, 0.0])));
    assert!(r.verdict == Verdict::Fail && (r.findings[0].measured - 0.9).abs() < 1e-12, "{r:?}");
    // a crate that slides
    let mut film = step(false, FLOOR, |_| {}, |_| [0.0; 3], |t| math::translation([0.1 * t, 0.4, 0.0]));
    film.intent.contacts[0].a = DECK.into();
    let r = go(Stays, &film);
    assert!(r.verdict == Verdict::Fail && (r.findings[0].measured - 0.09).abs() < 1e-12, "{r:?}");
}

/// A deck on a random way and a foot that walks a path written in the space of the deck, so the slide is known.
#[test]
fn prop_touch_slide() {
    let (mut r, mut bad, mut good, mut left_out) = (Rng(62), 0, 0, 0);
    for _ in 0..1200 {
        let ways: Vec<math::Pose> = (0..10).map(|_| turned(&mut r, 3.0)).collect();
        let k = ways[0].s;
        let path: Vec<V3> = {
            let mut at = [r.range(-0.5, 0.5), 0.0, r.range(-0.5, 0.5)];
            let pace = r.range(0.0, 0.03);
            (0..10)
                .map(|_| {
                    at = [at[0] + r.range(-pace, pace), r.range(-0.01, 0.0), at[2] + r.range(-pace, pace)];
                    at
                })
                .collect()
        };
        // a deck does not change its size on the way
        let world = |i: usize| math::Pose { s: k, ..ways[i] }.matrix();
        let truth = path.iter().map(|p| (p[0] - path[0][0]).hypot(p[2] - path[0][2]) * k[0]).fold(0.0, f64::max);
        let limit = 0.03;
        if (truth - limit).abs() < 1e-7 {
            left_out += 1;
            continue;
        }
        let frame = |t: f64| (t * 10.0).round() as usize;
        let foot = |t: f64| math::point(&world(frame(t)), path[frame(t)]);
        let got = go(Stays, &step(false, DECK, |c| c.slide = Some(limit), foot, |t| world(frame(t))));
        assert_eq!(got.verdict, if truth > limit { Verdict::Fail } else { Verdict::Pass }, "{truth} {got:?}");
        if truth > limit {
            let most = got.findings.iter().map(|f| f.measured).fold(0.0, f64::max);
            assert!((most - truth).abs() < 1e-7);
            bad += 1
        } else {
            good += 1
        }
    }
    println!("touch.slide: {bad} slid, {good} stayed, {left_out} left out near the limit");
    assert!(bad > 200 && good > 200 && left_out < 5);
}

// ---------- solid.overlap ----------
fn two(b: [V3; 2], change: impl Fn(&mut Make), f: impl Fn(f64) -> [Mat4; 2]) -> Film {
    let mut m = Make::frames([100.0, 100.0], 10.0, 1.0, |_, t| {
        let [x, y] = f(t);
        Sample { nodes: Some([("a".to_string(), placed(x)), ("b".to_string(), placed(y))].into()), ..at(t) }
    });
    m.def(Line::Node(solid_box("a", b)));
    m.def(Line::Node(solid_box("b", b)));
    change(&mut m);
    m.build()
}
fn to(x: f64) -> Mat4 {
    math::translation([x, 0.0, 0.0])
}
#[test]
fn good_solid_overlap() {
    let r = go(Solids, &two(half(0.5), |_| {}, |t| [to(0.0), to(1.0 + t)]));
    assert_eq!((r.verdict, r.tested), (Verdict::Pass, 1), "they touch and part: {r:?}");
    // two that belong together, and a root that holds all
    let family = |m: &mut Make| {
        let Line::Node(n) = &mut m.defs[1] else { panic!() };
        n.parent = Some("a".into());
        m.def(Line::Node(node("other")));
    };
    assert_eq!(go(Solids, &two(half(0.5), family, |_| [to(0.0), to(0.3)])).verdict, Verdict::Skip);
}
#[test]
fn bad_solid_overlap() {
    // b comes closer by 5 cm a frame, and they touch at 0.4 s
    let film = two(half(0.5), |_| {}, |t| [to(0.0), to(1.2 - 0.5 * t)]);
    let r = go(Solids, &film);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
    let f = &r.findings[0];
    assert!((f.from - 0.5).abs() < 1e-9 && (f.measured - 0.25).abs() < 1e-12 && f.seen.len() == 2, "{f:?}");
    assert!((go(Solids, &shifted(&film, 3)).findings[0].from - 0.8).abs() < 1e-9);
    let scene = |m: &mut Make| {
        for l in &mut m.defs {
            if let Line::Node(n) = l {
                n.parent = Some("scene".into())
            }
        }
        m.def(Line::Node(node("scene")));
    };
    assert_eq!(
        go(Solids, &two(half(0.5), scene, |_| [to(0.0), to(0.3)])).verdict,
        Verdict::Fail,
        "a root is no family"
    );
}
/// Random turned boxes. The slow way tries 3000 directions over the sphere and walks downhill from the best ones to
/// the direction of least overlap.
#[test]
fn prop_solid_overlap() {
    let (mut r, mut bad, mut good, mut left_out) = (Rng(63), 0, 0, 0);
    let ball: Vec<V3> = (0..3000)
        .map(|k| {
            let z = 1.0 - (2 * k + 1) as f64 / 3000.0;
            let (s, c) = (k as f64 * 2.399963229728653).sin_cos();
            let w = (1.0 - z * z).sqrt();
            [w * c, w * s, z]
        })
        .collect();
    for round in 0..300 {
        let b = [[-0.5, -0.3, -0.7], [0.6, 0.4, 0.2]];
        let (p, q) = (turned(&mut r, 0.7).matrix(), turned(&mut r, 0.7).matrix());
        let (x, y) = (math::corners(&p, &b), math::corners(&q, &b));
        let deep = |n: V3| {
            let top = |c: &[V3; 8], s: f64| c.iter().map(|p| s * dot(*p, n)).fold(f64::MIN, f64::max);
            top(&x, 1.0) + top(&y, -1.0)
        };
        let mut starts: Vec<(f64, V3)> = ball.iter().map(|n| (deep(*n), *n)).collect();
        starts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut truth = f64::MAX;
        for (mut d, mut n) in starts.into_iter().take(40) {
            let mut size = 0.05;
            while size > 1e-7 {
                let near = (0..12).map(|_| math::unit(math::add(n, math::scale(r.point(1.0), size))).unwrap());
                let best = near.map(|m| (deep(m), m)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                if best.0 < d {
                    (d, n) = best
                } else {
                    size *= 0.6
                }
            }
            truth = truth.min(d);
        }
        let limit = 0.05;
        if (truth - limit).abs() < 1e-3 {
            left_out += 1;
            continue;
        }
        let got = with(Solids, &two(b, |_| {}, |_| [p, q]), "[check.\"solid.overlap\"]\ndepth = 0.05\n");
        assert_eq!(
            got.verdict,
            if truth > limit { Verdict::Fail } else { Verdict::Pass },
            "round {round}: {truth} {got:?}"
        );
        if truth > limit {
            let told = got.findings[0].measured;
            assert!(told <= truth + 1e-9 && truth - told < 1e-3, "round {round}: {told} {truth}");
            bad += 1
        } else {
            good += 1
        }
    }
    println!("solid.overlap: {bad} into each other, {good} apart, {left_out} left out near the limit");
    assert!(bad > 120 && good > 60 && left_out < 10);
}

// ---------- move.pop ----------
#[test]
fn pops_are_listed_and_steady_movement_is_not() {
    let film = |f: &dyn Fn(f64) -> NodeState| {
        let mut m = Make::frames([1000.0, 1000.0], 10.0, 1.0, |_, t| Sample {
            camera: Some(camera([0.0, 0.0, 10.0], [0.0; 3], 60.0, 1.0)),
            nodes: Some([("die".to_string(), f(t))].into()),
            ..at(t)
        });
        body(&mut m, "die", half(1.0));
        m.build()
    };
    assert_eq!(go(Jumps, &film(&|t| at_place(4.0 * t, 0.0, 0.0))).verdict, Verdict::Pass);
    let jump = film(&|t| at_place(if t < 0.5 { -2.5 } else { 2.5 }, 0.0, 0.0));
    let r = go(Jumps, &jump);
    assert!(r.verdict == Verdict::Info && r.findings.len() == 1 && r.findings[0].from == 0.5, "{r:?}");
    let r = go(Jumps, &film(&|t| NodeState { visible: t < 0.7, ..at_place(0.0, 0.0, 0.0) }));
    assert!(r.verdict == Verdict::Info && r.findings[0].message.contains("vanishes"), "{r:?}");
    let mut cut = jump;
    cut.header.cuts = vec![0.5];
    assert_eq!(go(Jumps, &cut).verdict, Verdict::Pass);
}
