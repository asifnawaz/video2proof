use super::*;
use crate::scene::*;
use film_core::{model::*, testkit::*};

/// A cube with half size k, seen from 10 m by a square picture of 90 degrees.
fn seen(k: f64, mesh: bool, s: Subject, f: impl Fn(f64) -> NodeState) -> Film {
    let mut m = Make::frames([1000.0, 1000.0], 10.0, 2.0, |_, t| Sample {
        camera: Some(camera([0.0, 0.0, 10.0], [0.0; 3], 90.0, 1.0)),
        nodes: Some([("die".to_string(), f(t))].into()),
        ..at(t)
    });
    if mesh {
        body(&mut m, "die", half(k));
    } else {
        m.def(Line::Node(NodeDef { bounds: Some(half(k)), ..node("die") }));
    }
    promise(&mut m, vec![s]);
    m.build()
}
fn framed(how: Framing) -> Subject {
    Subject { frame: Some(how), ..subject("node:die") }
}

// ---------- view.frame ----------
#[test]
fn good_view_frame() {
    for mesh in [true, false] {
        for how in [Framing::Any, Framing::Whole] {
            let r = go(InFrame, &seen(1.0, mesh, framed(how), |t| at_place(3.0 * t, 0.0, 0.0)));
            assert_eq!(r.verdict, Verdict::Pass, "{r:?}");
        }
    }
    // it leaves, but only after the time of the promise
    let s = Subject { to: Some(1.0), ..framed(Framing::Any) };
    assert_eq!(go(InFrame, &seen(1.0, true, s, |t| at_place(9.0 * t, 0.0, 0.0))).verdict, Verdict::Pass);
    let s = subject("node:die");
    assert_eq!(go(InFrame, &seen(1.0, true, s, |t| at_place(90.0 * t, 0.0, 0.0))).verdict, Verdict::Skip);
}

#[test]
fn bad_view_frame() {
    // the right edge of the view is x = 10 - z. The cube goes right by 1 m a frame: its far left edge is out when
    // x - 1 > 11, first at 1.2 s; its near right edge is out when x + 1 > 9, first at 0.8 s. It starts at 0.5
    for (how, from) in [(Framing::Any, 1.2), (Framing::Whole, 0.8)] {
        let film = seen(1.0, true, framed(how), |t| at_place(10.0 * t + 0.5, 0.0, 0.0));
        let r = go(InFrame, &film);
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{how:?} {r:?}");
        let f = &r.findings[0];
        assert!((f.from - from).abs() < 1e-9 && (f.to - 2.0).abs() < 1e-9, "{how:?} {f:?}");
        assert!((go(InFrame, &shifted(&film, 5)).findings[0].from - from - 0.5).abs() < 1e-9);
        assert_eq!(go(InFrame, &scaled(&film, 2.0)).findings[0].from, f.from);
    }
    // only the outline is known: out for certain, or not known
    let any = go(InFrame, &seen(1.0, false, framed(Framing::Any), |t| at_place(10.0 * t + 0.5, 0.0, 0.0)));
    assert!(any.verdict == Verdict::Fail && (any.findings[0].from - 1.2).abs() < 1e-9);
    let whole = go(InFrame, &seen(1.0, false, framed(Framing::Whole), |_| at_place(8.5, 0.0, 0.0)));
    assert_eq!(whole.verdict, Verdict::Unsure);
    // the user asks for a margin of 10 percent: x + 1 may reach 0.8 of 9
    let film = seen(1.0, true, framed(Framing::Whole), |_| at_place(6.5, 0.0, 0.0));
    assert_eq!(go(InFrame, &film).verdict, Verdict::Pass);
    assert_eq!(with(InFrame, &film, "[check.\"view.frame\"]\nmargin = 0.1\n").verdict, Verdict::Fail);
    // behind the camera, and not drawn
    let r = go(InFrame, &seen(1.0, true, framed(Framing::Any), |_| at_place(0.0, 0.0, 15.0)));
    assert!(r.verdict == Verdict::Fail && r.findings[0].message.contains("behind the camera"), "{r:?}");
    let gone = |_| NodeState { visible: false, ..at_place(0.0, 0.0, 0.0) };
    assert_eq!(go(InFrame, &seen(1.0, true, framed(Framing::Any), gone)).verdict, Verdict::Fail);
}

/// Turned boxes at random places. The slow way throws points onto the six sides and projects each with dot products.
#[test]
fn prop_view_frame() {
    let (mut r, mut n, mut left_out) = (Rng(51), [0; 4], 0);
    for round in 0..1200 {
        let (eye, to) = (r.point(3.0), r.point(3.0));
        let (fov, aspect) = (r.range(25.0, 90.0), r.range(0.5, 2.0));
        if len(cross(sub(to, eye), [0.0, 1.0, 0.0])) < 0.2 {
            continue;
        }
        let (view, pose, b) = (axes(eye, to, fov, aspect), turned(&mut r, 6.0), half(r.range(0.1, 1.5)));
        let world = pose.matrix();
        // steps over every side; how far each point is inside the picture (over 0) or outside
        let (mut most, mut least, steps) = (f64::MIN, f64::MAX, 60);
        for side in 0..6 {
            for i in 0..=steps {
                for j in 0..=steps {
                    let uv = [i, j].map(|k| (k as f64 / steps as f64 * 2.0 - 1.0) * b[1][0]);
                    let mut p = [0.0; 3];
                    p[side / 2] = b[side % 2][0];
                    p[(side / 2 + 1) % 3] = uv[0];
                    p[(side / 2 + 2) % 3] = uv[1];
                    let v = sub(math::point(&world, p), eye);
                    let (d, x, y) = (dot(v, view.ahead), dot(v, view.right), dot(v, view.up));
                    let inside = (view.wide * d - x.abs()).min(view.tall * d - y.abs()).min(d - 0.1);
                    most = most.max(inside);
                    least = least.min(inside);
                }
            }
        }
        let film = |how| {
            let mut m = Make::frames([1000.0 * aspect, 1000.0], 10.0, 0.1, |_, t| Sample {
                camera: Some(camera(eye, to, fov, aspect)),
                nodes: Some([("die".to_string(), placed(world))].into()),
                ..at(t)
            });
            body(&mut m, "die", b);
            promise(&mut m, vec![framed(how)]);
            m.build()
        };
        for (k, how, value) in [(0, Framing::Any, most), (2, Framing::Whole, least)] {
            // a face can reach into the picture between two steps
            if value.abs() < if how == Framing::Any { 0.1 } else { 1e-6 } {
                left_out += 1;
                continue;
            }
            // the camera inside the box sees no side of it: only faces that look away
            let v = math::point(&math::inverse(&world).unwrap(), eye);
            if math::max_abs(&v) < b[1][0] + 0.15 / pose.s[0] {
                left_out += 1;
                continue;
            }
            let got = go(InFrame, &film(how));
            let want = if value > 0.0 { Verdict::Pass } else { Verdict::Fail };
            assert_eq!(got.verdict, want, "round {round} {how:?} {value} {got:?}");
            n[k + (value > 0.0) as usize] += 1;
        }
    }
    println!(
        "view.frame: any {} out, {} in; whole {} out, {} in; {left_out} left out near the edge",
        n[0], n[1], n[2], n[3]
    );
    assert!(n.iter().all(|n| *n > 80) && left_out < 250, "{n:?} {left_out}");
}

// ---------- view.size ----------
fn tall(k: f64) -> Subject {
    Subject { min_height: Some(k), ..subject("node:die") }
}
#[test]
fn good_view_size() {
    // the front of the cube is 2 m high at 9 m, in a picture 18 m high there: 1/9
    for mesh in [true, false] {
        let r = go(Tall, &seen(1.0, mesh, tall(0.111), |_| at_place(0.0, 0.0, 0.0)));
        assert_eq!(r.verdict, Verdict::Pass, "{r:?}");
    }
    let gone = |_| NodeState { visible: false, ..at_place(0.0, 0.0, 0.0) };
    assert_eq!(go(Tall, &seen(1.0, true, tall(0.1), gone)).verdict, Verdict::Skip);
}
#[test]
fn bad_view_size() {
    // it goes away by 10 m/s: 2 / (2 (9 + 10 t)) under 1/12 from 3/10 s on; that frame is on the limit, so 0.4 s
    let film = seen(1.0, true, tall(1.0 / 12.0 - 1e-6), |t| at_place(0.0, 0.0, -10.0 * t));
    let r = go(Tall, &film);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
    let f = &r.findings[0];
    assert!((f.from - 0.4).abs() < 1e-9 && (f.measured - 1.0 / 28.0).abs() < 1e-9, "{f:?}");
    let two = go(Tall, &scaled(&film, 2.0));
    assert_eq!((two.verdict, two.findings[0].measured), (Verdict::Fail, f.measured));
    assert!((go(Tall, &shifted(&film, 2)).findings[0].from - 0.6).abs() < 1e-9);
}
/// The slow way projects steps along the twelve edges with dot products.
#[test]
fn prop_view_size() {
    let (mut r, mut bad, mut good, mut left_out) = (Rng(52), 0, 0, 0);
    for _ in 0..1500 {
        let (pose, b) = (turned(&mut r, 4.0), half(r.range(0.1, 1.5)));
        let (world, limit) = (pose.matrix(), r.range(0.02, 0.5));
        let view = axes([0.0, 0.0, 10.0], [0.0; 3], 90.0, 1.0);
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        for axis in 0..3 {
            for corner in 0..4 {
                for k in 0..=20 {
                    let mut p = [0.0; 3];
                    p[axis] = b[0][0] + (b[1][0] - b[0][0]) * k as f64 / 20.0;
                    p[(axis + 1) % 3] = b[corner % 2][0];
                    p[(axis + 2) % 3] = b[corner / 2][0];
                    let y = view.see(math::point(&world, p))[1];
                    lo = lo.min(y);
                    hi = hi.max(y);
                }
            }
        }
        let share = (hi - lo) / 2.0;
        if (share - limit).abs() < 1e-9 {
            left_out += 1;
            continue;
        }
        let got = go(Tall, &seen(b[1][0], true, tall(limit), |_| placed(world)));
        assert_eq!(got.verdict, if share < limit { Verdict::Fail } else { Verdict::Pass }, "{share} {limit}");
        if share < limit {
            bad += 1
        } else {
            good += 1
        }
    }
    println!("view.size: {bad} too small, {good} large enough, {left_out} left out");
    assert!(bad > 300 && good > 300 && left_out < 5);
}

// ---------- view.hidden ----------
/// The cube at 0 and a wall 1 m before it whose left edge is at x = edge(t).
fn walled(min: f64, edge: impl Fn(f64) -> f64, change: impl Fn(&mut Make)) -> Film {
    let mut m = Make::frames([1000.0, 1000.0], 10.0, 1.0, |_, t| Sample {
        camera: Some(camera([0.0, 0.0, 10.0], [0.0; 3], 60.0, 1.0)),
        nodes: Some(
            [("die".to_string(), at_place(0.0, 0.0, 0.0)), ("wall".to_string(), at_place(edge(t), 0.0, 5.0))].into(),
        ),
        ..at(t)
    });
    body(&mut m, "die", half(1.0));
    body(&mut m, "wall", [[0.0, -3.0, -0.1], [3.0, 3.0, 0.1]]);
    promise(&mut m, vec![Subject { min_visible: Some(min), ..subject("node:die") }]);
    change(&mut m);
    m.build()
}
fn wall_is(m: &mut Make, f: impl Fn(&mut Material)) {
    for l in &mut m.defs {
        if let Line::Material(x) = l {
            if x.id == "wall" {
                f(x)
            }
        }
    }
}

#[test]
fn good_view_hidden() {
    let plain = |_: &mut Make| {};
    assert_eq!(go(Uncovered, &walled(1.0, |_| 2.0, plain)).verdict, Verdict::Pass, "beside it");
    assert_eq!(go(Uncovered, &walled(0.49, |_| 0.0, plain)).verdict, Verdict::Pass, "half of it is seen");
    let glass = go(Uncovered, &walled(1.0, |_| -1.5, |m| wall_is(m, |w| w.transparent = true)));
    assert_eq!(glass.verdict, Verdict::Pass, "glass hides nothing");
    // leaves with an alpha test, a wall cut by a clipping plane, a wall that writes no depth, a shader: they may hide it
    type Change = fn(&mut Material);
    let odd: [(&str, Change); 4] = [
        ("holes", |w| w.holes = true),
        ("depth_write", |w| w.depth_write = false),
        ("depth_test", |w| w.depth_test = false),
        ("inexact", |w| w.inexact = true),
    ];
    for (why, f) in odd {
        let r = go(Uncovered, &walled(0.5, |_| -1.5, |m| wall_is(m, f)));
        assert_eq!(r.verdict, Verdict::Unsure, "{why}: {r:?}");
    }
    // the cube itself is drawn over everything
    let over = |edge: f64| {
        let die = |m: &mut Make| {
            for l in &mut m.defs {
                match l {
                    Line::Material(x) if x.id == "die" => (x.depth_test, x.depth_write) = (false, false),
                    _ => {}
                }
            }
        };
        go(Uncovered, &walled(0.5, |_| edge, die)).verdict
    };
    assert_eq!((over(-1.5), over(2.0)), (Verdict::Unsure, Verdict::Pass));
    // the wall stands behind the cube
    let mut film = walled(1.0, |_| -1.5, plain);
    for s in &mut film.samples {
        s.nodes.as_mut().unwrap().insert("wall".into(), at_place(-1.5, 0.0, -3.0));
    }
    assert_eq!(go(Uncovered, &film).verdict, Verdict::Pass);
}

/// A person known by its bounds only, 1.8 m tall, on a floor at the height y, seen from a little above.
fn standing(y: f64, slope: f64, box_floor: bool) -> Film {
    let turn = math::Pose { q: [0.0, 0.0, (slope / 2.0).sin(), (slope / 2.0).cos()], t: [0.0, y, 0.0], s: [1.0; 3] };
    let mut m = Make::frames([1000.0, 1000.0], 10.0, 1.0, |_, t| Sample {
        camera: Some(camera([0.0, 2.6, 6.0], [0.0, 0.9, 0.0], 40.0, 1.0)),
        nodes: Some(
            [("die".to_string(), at_place(0.0, 0.0, 0.0)), ("floor".to_string(), placed(turn.matrix()))].into(),
        ),
        ..at(t)
    });
    body(&mut m, "die", [[-0.3, 0.0, -0.2], [0.3, 1.8, 0.2]]);
    let low = if box_floor { -0.3 } else { 0.0 };
    body(&mut m, "floor", [[-9.0, low, -9.0], [9.0, 0.0, 9.0]]);
    promise(&mut m, vec![Subject { min_visible: Some(0.5), ..subject("node:die") }]);
    let mut film = m.build();
    let die = film.nodes.get_mut("die").unwrap();
    (die.mesh, die.bounds) = (None, Some([[-0.3, 0.0, -0.2], [0.3, 1.8, 0.2]]));
    film
}

#[test]
fn a_floor_is_not_in_front_of_who_stands_on_it() {
    for box_floor in [false, true] {
        // on it, a rounding error of single precision in it, and with the soles in it
        for y in [0.0, 1.5e-8, 0.02, 0.035] {
            let r = go(Uncovered, &standing(y, 0.0, box_floor));
            assert_eq!((r.verdict, r.unsure.len()), (Verdict::Pass, 0), "{y}: {r:?}");
        }
        // to the ankles and deeper is no longer standing on it, and then only the bounds are known
        for y in [0.04, 0.5] {
            let r = go(Uncovered, &standing(y, 0.0, box_floor));
            assert_eq!(r.verdict, Verdict::Unsure, "{y}: {r:?}");
            assert!(r.unsure[0].contains("\"floor\" is in front of a part of that"), "{r:?}");
        }
        // and wholly under it is a fault as before
        assert_eq!(go(Uncovered, &standing(2.0, 0.0, box_floor)).verdict, Verdict::Fail);
        let strict = "[check.\"view.hidden\"]\nsole = 0.0";
        assert_eq!(with(Uncovered, &standing(0.02, 0.0, box_floor), strict).verdict, Verdict::Unsure);
        // who asks for all of it is not given 98 percent
        let mut all = standing(0.02, 0.0, box_floor);
        all.intent.subjects[0].min_visible = Some(1.0);
        assert_eq!(go(Uncovered, &all).verdict, Verdict::Unsure);
        assert_eq!(with(Uncovered, &standing(1.5e-8, 0.0, box_floor), strict).verdict, Verdict::Pass, "rounding");
    }
    // a wall that goes through its side is nothing to stand on
    let wall = standing(0.0, std::f64::consts::FRAC_PI_2, true);
    let mut film = wall.clone();
    for s in &mut film.samples {
        let w = math::Pose { t: [0.0, 1.0, 0.19], q: [0.0, 0.0, 0.0, 1.0], s: [1.0; 3] };
        s.nodes.as_mut().unwrap().insert("floor".into(), placed(w.matrix()));
    }
    film.nodes.get_mut("floor").unwrap().bounds = Some([[-1.0, -2.0, 0.0], [0.0, 2.0, 0.1]]);
    film.nodes.get_mut("floor").unwrap().mesh = None;
    film.nodes.get_mut("floor").unwrap().solid = Solid::Box;
    assert_eq!(go(Uncovered, &film).verdict, Verdict::Unsure);
}

#[test]
fn bad_view_hidden() {
    // the front of the cube fills 2 m at 9 m, and the near face of the wall is at 4.9 m. Its left edge x covers the
    // front from x 9 / 4.9 on, so with x = 0.5 - t the seen share is (1 + 9 x / 4.9) / 2: under 0.3 from x = -0.218
    let plain = |_: &mut Make| {};
    let film = walled(0.3, |t| 0.45 - t, plain);
    let r = go(Uncovered, &film);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
    let f = &r.findings[0];
    assert!((f.from - 0.7).abs() < 1e-9 && f.to == 1.0, "{f:?}");
    assert!(f.measured < 0.3 && f.measured >= (1.0 - 0.45 * 9.0 / 4.9) / 2.0 - 1e-9, "{f:?}");
    assert!((go(Uncovered, &shifted(&film, 3)).findings[0].from - 1.0).abs() < 1e-9);
    assert_eq!(go(Uncovered, &scaled(&film, 0.5)).verdict, Verdict::Fail);
    // a wall whose paint is unknown may be glass
    let unknown = walled(
        0.3,
        |_| -1.5,
        |m| {
            for l in &mut m.defs {
                if let Line::Node(n) = l {
                    if n.id == "wall" {
                        n.material = None
                    }
                }
            }
        },
    );
    assert_eq!(go(Uncovered, &unknown).verdict, Verdict::Unsure);
    // a subject known by its outline: wholly hidden is certain, half hidden is not
    let outline = |edge: f64| {
        let mut f = walled(0.3, |_| edge, plain);
        f.nodes.get_mut("die").unwrap().mesh = None;
        f.nodes.get_mut("die").unwrap().bounds = Some(half(1.0));
        go(Uncovered, &f).verdict
    };
    assert_eq!((outline(-1.5), outline(0.0), outline(2.0)), (Verdict::Fail, Verdict::Unsure, Verdict::Pass));
}

/// A thing of 1.8 m on a floor, seen from a place, with the view turned by a parallel or a perspective camera.
fn on_floor(eye: V3, foot: f64, own_mesh: bool, min: f64, change: impl Fn(&mut Make)) -> Film {
    let mut m = Make::frames([1000.0, 1000.0], 10.0, 0.5, |_, t| Sample {
        camera: Some(camera(eye, [0.0, 0.9, 0.0], 50.0, 1.0)),
        nodes: Some(
            [("die".to_string(), at_place(t, 0.0, 0.0)), ("floor".to_string(), at_place(0.0, 0.0, 0.0))].into(),
        ),
        ..at(t)
    });
    let b = [[-0.3, foot, -0.2], [0.3, 1.8, 0.2]];
    body(&mut m, "die", b);
    if !own_mesh {
        m.defs.retain(|l| !matches!(l, Line::Node(n) if n.id == "die"));
        m.def(Line::Node(NodeDef { bounds: Some(b), material: Some("die".into()), ..node("die") }));
    }
    let positions = vec![[-20.0, 0.0, -20.0], [20.0, 0.0, -20.0], [20.0, 0.0, 20.0], [-20.0, 0.0, 20.0]];
    m.def(Line::Mesh(Mesh {
        id: "floor".into(),
        positions,
        triangles: vec![[0, 2, 1], [0, 3, 2]],
        error: 0.0,
        ext: None,
    }));
    m.def(Line::Material(paint("floor")));
    m.def(Line::Node(NodeDef { mesh: Some("floor".into()), material: Some("floor".into()), ..node("floor") }));
    promise(&mut m, vec![Subject { min_visible: Some(min), ..subject("node:die") }]);
    change(&mut m);
    m.build()
}
#[test]
fn a_floor_hides_nothing_of_what_stands_on_it() {
    let plain = |_: &mut Make| {};
    for mesh in [true, false] {
        for foot in [0.0, 0.001] {
            let r = go(Uncovered, &on_floor([0.0, 1.2, 6.0], foot, mesh, 1.0 - 0.01 * mesh as u8 as f64, plain));
            assert_eq!(r.verdict, Verdict::Pass, "{mesh} {foot} {r:?}");
        }
    }
    // from under the floor nothing is seen of it: the floor has one side in this film, and then two
    let two = |m: &mut Make| {
        m.defs.iter_mut().for_each(|l| {
            if let Line::Material(x) = l {
                x.double_sided = true
            }
        })
    };
    let r = go(Uncovered, &on_floor([0.0, -3.0, 6.0], 0.0, true, 0.5, two));
    assert_eq!(r.verdict, Verdict::Fail, "{r:?}");
}
#[test]
fn what_cannot_be_told_has_its_true_reason_and_ends_early() {
    let plain = |_: &mut Make| {};
    let says = |f: &Film, part: &str| {
        let r = go(Uncovered, f);
        assert_eq!(r.verdict, Verdict::Unsure, "{r:?}");
        assert!(r.unsure.len() == 1 && r.unsure[0].contains(part), "{part}: {:?}", r.unsure);
    };
    says(
        &on_floor([0.0, 1.2, 6.0], -0.06, false, 0.5, plain),
        "only its bounds are in the film, and \"floor\" is in front of a part",
    );
    let leaves = |m: &mut Make| wall_is(m, |w| w.holes = true);
    says(&walled(0.5, |_| -1.5, leaves), "\"wall\", which has holes, may be in front of it");
    let own = |m: &mut Make| {
        m.defs.iter_mut().for_each(|l| match l {
            Line::Material(x) if x.id == "die" => x.holes = true,
            _ => {}
        })
    };
    says(&walled(0.5, |_| 0.0, own), "it has holes, and \"wall\" is in front");
    // the camera stands in a cloud that is known by its bounds only
    let mut fog = walled(0.5, |_| 2.0, plain);
    fog.nodes.insert("fog".into(), NodeDef { bounds: Some(half(30.0)), material: Some("wall".into()), ..node("fog") });
    for s in &mut fog.samples {
        s.nodes.as_mut().unwrap().insert("fog".into(), at_place(0.0, 0.0, 0.0));
    }
    says(&fog, "the camera is inside the bounds of \"fog\"");
}

/// The early ways out against the slow way: all things kept, and all cells split to the end.
#[test]
fn prop_the_short_way_gives_the_answer_of_the_long_way() {
    let (mut r, mut told, mut open, mut dropped) = (Rng(530), 0, 0, 0);
    for round in 0..250 {
        let eye_at = [r.range(-3.0, 3.0), r.range(0.3, 3.0), 9.0];
        let n = 1 + r.below(4);
        let mut m = Make::frames([400.0, 400.0], 10.0, 0.1, |_, t| Sample {
            camera: Some(camera(eye_at, [0.0; 3], 40.0, 1.0)),
            nodes: Some(Default::default()),
            ..at(t)
        });
        let parallel = round % 4 == 0;
        for k in 0..=n {
            let id = format!("b{k}");
            let up = |p: &mut math::Pose| {
                if r.below(2) == 0 {
                    p.q = [0.0, 0.0, 0.0, 1.0]
                }
            };
            let mut p = turned(&mut Rng(1000 * round + k as u64), 1.6);
            let mut up = up;
            up(&mut p);
            if k > 0 {
                p.t[2] += r.range(-3.0, 4.0);
            }
            let size = half(r.range(0.3, 1.1));
            body(&mut m, &id, size);
            if r.below(3) == 0 {
                // known by its bounds only
                m.defs.retain(|l| !matches!(l, Line::Node(n) if n.id == id));
                m.def(Line::Node(NodeDef { bounds: Some(size), material: Some(id.clone()), ..node(&id) }));
            }
            m.samples[0].nodes.as_mut().unwrap().insert(id, placed(p.matrix()));
        }
        // most stand on a floor
        if r.below(3) > 0 {
            body(&mut m, "floor", [[-9.0, -0.1, -9.0], [9.0, 0.0, 9.0]]);
            m.samples[0].nodes.as_mut().unwrap().insert("floor".into(), at_place(0.0, -r.range(0.0, 2.0), 0.0));
        }
        let limit = r.range(0.05, 0.95);
        promise(&mut m, vec![Subject { min_visible: Some(limit), ..subject("node:b0") }]);
        if parallel {
            let c = m.samples[0].camera.as_mut().unwrap();
            c.proj = [0.25, 0.0, 0.0, 0.0, 0.0, 0.25, 0.0, 0.0, 0.0, 0.0, -0.02, 0.0, 0.0, 0.0, -1.0, 1.0];
        }
        let film = m.build();
        let got = go(Uncovered, &film);
        let eye = Eye::new(&film, 0).unwrap();
        let all: Vec<&str> = film.nodes.keys().map(|k| k.as_str()).collect();
        let shapes = |own: bool| -> Vec<raster::Shape> {
            let keep: Vec<&str> = all.iter().copied().filter(|k| (*k == "b0") == own).collect();
            parts(&film, 0, &keep).iter().map(|p| p.shape(&eye, &Welds::default()).unwrap()).collect()
        };
        let Some(long) = raster::look(&shapes(true), &shapes(false), film.header.size, &|_| false, None, true) else {
            assert_ne!(got.verdict, Verdict::Fail);
            continue;
        };
        let (lo, hi) = long.share();
        let mesh = film.nodes["b0"].mesh.is_some();
        // the short way may only know more: it leaves out what cannot be in front, and never says the opposite
        match got.verdict {
            Verdict::Pass => {
                assert!(if mesh { hi >= limit } else { hi > 0.99 }, "round {round}: {lo} {hi} {limit} {got:?}")
            }
            Verdict::Fail => {
                assert!(if mesh { lo < limit } else { lo < 0.01 }, "round {round}: {lo} {hi} {limit} {got:?}")
            }
            _ => assert!(
                if mesh { lo < limit && hi >= limit } else { lo < 1.0 && hi > 0.0 },
                "round {round}: {lo} {hi} {limit} {got:?}"
            ),
        }
        if got.verdict == Verdict::Unsure {
            open += 1
        } else {
            told += 1
        }
        let (sight, mine) = (Sight::new(&eye).unwrap(), parts(&film, 0, &["b0"])[0].corners().unwrap());
        for p in parts(&film, 0, &all).iter().filter(|p| p.id != "b0") {
            if !out_of_the_way(p, &sight, &mine, &|_, _, _| true, None) {
                continue;
            }
            dropped += 1;
            // alone, it hides nothing
            let one = raster::look(
                &shapes(true),
                &[p.shape(&eye, &Welds::default()).unwrap()],
                film.header.size,
                &|_| false,
                None,
                true,
            )
            .unwrap();
            assert!(one.hidden.0 == 0.0, "round {round}: {} {one:?}", p.id);
        }
    }
    println!("view.hidden, short way: {told} told, {open} open, {dropped} things left out");
    assert!(told > 100 && open > 20 && dropped > 100, "{told} {open} {dropped}");
}

/// Random boxes before a random box. The slow way shoots a ray through each of 200 x 200 places of the picture and
/// takes the nearest box by the three slabs.
#[test]
fn prop_view_hidden() {
    let (mut r, mut bad, mut good, mut left_out, mut worst, mut wide, mut early) =
        (Rng(53), 0, 0, 0, 0.0f64, 0.0f64, 0);
    for round in 0..350 {
        let eye = [r.range(-3.0, 3.0), r.range(-3.0, 3.0), 9.0];
        let view = axes(eye, [0.0; 3], 40.0, 1.0);
        let n = 1 + r.below(4);
        let mut boxes = vec![(turned(&mut r, 1.5).matrix(), half(r.range(0.4, 1.2)))];
        for _ in 0..n {
            let mut p = turned(&mut r, 1.6);
            p.t[2] += r.range(-2.0, 5.0);
            boxes.push((p.matrix(), half(r.range(0.2, 0.9))));
        }
        let (mut all, mut open, steps) = (0, 0, 200);
        for i in 0..steps {
            for j in 0..steps {
                let xy = [i, j].map(|k| (k as f64 + 0.5) / steps as f64 * 2.0 - 1.0);
                let ray = view.ray(xy[0], xy[1]);
                let hits: Vec<Option<f64>> = boxes.iter().map(|(w, b)| enter(eye, ray, w, b)).collect();
                if let Some(own) = hits[0] {
                    all += 1;
                    open += hits[1..].iter().flatten().all(|h| *h > own) as usize;
                }
            }
        }
        let limit = r.range(0.05, 0.95);
        let share = open as f64 / all.max(1) as f64;
        // the count of rays is off by about the rim of what is seen
        if all < 300 || (share - limit).abs() < 0.03 {
            left_out += 1;
            continue;
        }
        let mut m = Make::frames([800.0, 800.0], 10.0, 0.1, |_, t| Sample {
            camera: Some(camera(eye, [0.0; 3], 40.0, 1.0)),
            nodes: Some(boxes.iter().enumerate().map(|(k, b)| (format!("b{k}"), placed(b.0))).collect()),
            ..at(t)
        });
        for (k, b) in boxes.iter().enumerate() {
            body(&mut m, &format!("b{k}"), b.1);
        }
        promise(&mut m, vec![Subject { min_visible: Some(limit), ..subject("node:b0") }]);
        let film = m.build();
        let got = go(Uncovered, &film);
        assert_eq!(
            got.verdict,
            if share < limit { Verdict::Fail } else { Verdict::Pass },
            "round {round}: {share} {limit} {got:?}"
        );
        // and the range holds the truth when it is asked to the end
        if round % 5 == 0 {
            let eye = Eye::new(&film, 0).unwrap();
            let shape = |k: usize| parts(&film, 0, &[&format!("b{k}")])[0].shape(&eye, &Welds::default()).unwrap();
            let others: Vec<_> = (1..boxes.len()).map(shape).collect();
            let seen = raster::look(&[shape(0)], &others, [800.0, 800.0], &|_| false, None, true).unwrap().share();
            // areas that are added up against cells alone, which only ever count whole cells: the ranges have to meet
            let slow = raster::look(&[shape(0)], &others, [800.0, 800.0], &|_| false, None, false).unwrap().share();
            assert!(seen.0 <= slow.1 && slow.0 <= seen.1, "round {round}: {seen:?} {slow:?}");
            wide = wide.max(slow.1 - slow.0);
            // to be asked for a share or more may end the work early, and only when it is so
            for k in 1..20 {
                let yes = k as f64 / 20.0;
                let short =
                    raster::look(&[shape(0)], &others, [800.0, 800.0], &|_| false, Some(yes), true).unwrap().share();
                assert!(short.0 <= seen.1 && (short == seen || short.0 >= yes), "round {round}: {short:?} {seen:?}");
                early += (short != seen) as usize;
            }
            assert!(seen.0 - 0.02 <= share && share <= seen.1 + 0.02 && seen.1 - seen.0 < 0.02, "{seen:?} {share}");
            worst = worst.max(seen.1 - seen.0);
        }
        if share < limit {
            bad += 1
        } else {
            good += 1
        }
    }
    println!("view.hidden: {bad} hidden, {good} seen, {left_out} left out near the limit; widest range {worst:.4}, by cells alone {wide:.4}; {early} ended early");
    assert!(worst < wide / 2.0, "{worst} {wide}");
    assert!(early > 200 && bad > 60 && good > 150 && left_out < 40, "{bad} {good} {left_out}");
}

/// A ball as a mesh of n by 2 n steps.
fn ball(m: &mut Make, id: &str, radius: f64, n: usize) {
    let mut mesh = Mesh { id: id.into(), positions: vec![], triangles: vec![], error: 0.0, ext: None };
    for i in 0..=n {
        for j in 0..=2 * n {
            let (a, b) = (std::f64::consts::PI * i as f64 / n as f64, std::f64::consts::PI * j as f64 / n as f64);
            // the seam closes on itself exactly
            let b = if j == 2 * n { 0.0 } else { b };
            mesh.positions.push([radius * a.sin() * b.cos(), radius * a.cos(), -radius * a.sin() * b.sin()]);
        }
    }
    for i in 0..n {
        for j in 0..2 * n {
            let k = (i * (2 * n + 1) + j) as u32;
            let below = k + 2 * n as u32 + 1;
            mesh.triangles.extend([[k, below, below + 1], [k, below + 1, k + 1]]);
        }
    }
    m.def(Line::Mesh(mesh));
    m.def(Line::Material(paint(id)));
    m.def(Line::Node(NodeDef { mesh: Some(id.into()), material: Some(id.into()), ..node(id) }));
}

/// A small ball right before a large one hides a disc of it. A ball of radius r at distance d shows a disc whose
/// half angle has the sine r / d, so its half width in the picture is r / sqrt(d^2 - r^2).
#[test]
fn a_ball_before_a_ball_in_all_depth_conventions() {
    let disc = |r: f64, d: f64| r * r / (d * d - r * r);
    let truth = 1.0 - disc(0.5, 6.0) / disc(1.0, 10.0);
    for clip_z in [ClipZ::NegOneOne, ClipZ::ZeroOne, ClipZ::Reversed] {
        let film = |limit: f64| {
            let mut m = Make::frames([1000.0, 1000.0], 10.0, 0.1, |_, t| Sample {
                camera: Some(Camera {
                    proj: math::perspective(20.0, 1.0, 0.1, 100.0, clip_z),
                    ..camera([0.0, 0.0, 10.0], [0.0; 3], 20.0, 1.0)
                }),
                nodes: Some(
                    [("big".to_string(), at_place(0.0, 0.0, 0.0)), ("small".to_string(), at_place(0.0, 0.0, 4.0))]
                        .into(),
                ),
                ..at(t)
            });
            m.header.clip_z = Some(clip_z);
            ball(&mut m, "big", 1.0, 40);
            ball(&mut m, "small", 0.5, 40);
            assert!(m.defs.iter().all(|l| !matches!(l, Line::Mesh(x) if !closed(x))), "a ball has an inside");
            promise(&mut m, vec![Subject { min_visible: Some(limit), ..subject("node:big") }]);
            go(Uncovered, &m.build())
        };
        // both balls are a little smaller than round ones, by about 1 part in 1000
        assert_eq!(film(truth - 0.01).verdict, Verdict::Pass, "{clip_z:?}");
        let r = film(truth + 0.01);
        assert_eq!(r.verdict, Verdict::Fail, "{clip_z:?}");
        assert!(r.findings[0].measured < truth + 0.01 && r.findings[0].measured > truth - 0.01, "{truth} {r:?}");
    }
}

// ---------- lens.focus ----------
fn sharp(focus: impl Fn(f64) -> f64) -> Film {
    let mut m = Make::frames([1500.0, 1000.0], 10.0, 1.0, |_, t| Sample {
        camera: Some(Camera {
            lens: Some(Lens { focus: focus(t), focal_mm: 50.0, f_number: 2.0, sensor_height_mm: 24.0 }),
            ..camera([0.0, 0.0, 10.0], [0.0; 3], 27.0, 1.5)
        }),
        nodes: Some([("die".to_string(), at_place(0.0, 0.0, 0.0))].into()),
        ..at(t)
    });
    body(&mut m, "die", half(0.5));
    promise(&mut m, vec![Subject { sharp: true, ..subject("node:die") }]);
    m.build()
}
#[test]
fn good_lens_focus() {
    // the cube reaches from 9.5 to 10.5 m
    assert_eq!(go(Sharp, &sharp(|t| 9.5 + t)).verdict, Verdict::Pass);
    let mut film = sharp(|_| 3.0);
    film.samples.iter_mut().for_each(|s| s.camera.as_mut().unwrap().lens = None);
    assert_eq!(go(Sharp, &film).verdict, Verdict::Skip, "no lens, no blur");
}
#[test]
fn bad_lens_focus() {
    // focus runs from 9 m to 4.5 m. Nearest part at 9.5 m: circle (9.5 - F) / 9.5 x 2.5 / (2 (F - 0.05)) in m x 1e-3
    let film = sharp(|t| 9.0 - 5.0 * t);
    let r = go(Sharp, &film);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
    let f = &r.findings[0];
    let circle = |focus: f64| (9.5 - focus) / 9.5 * 2.5e-3 / (2.0 * (focus - 0.05)) / (0.024f64 * 3.25f64.sqrt());
    let first = (0..10).find(|k| circle(9.0 - 0.5 * *k as f64) > 1.0 / 1500.0).unwrap();
    assert!((f.from - first as f64 / 10.0).abs() < 1e-9 && (f.measured - circle(4.5)).abs() < 1e-9, "{f:?} {first}");
    assert!((go(Sharp, &shifted(&film, 4)).findings[0].from - f.from - 0.4).abs() < 1e-9);
    // the same scene in centimetres
    let mut cm = film.clone();
    cm.header.metres_per_unit = 0.01;
    assert_ne!(go(Sharp, &cm).findings[0].measured, f.measured, "a lens knows real lengths");
}
/// The slow way follows two rays through the rim of the lens: they meet behind it where 1/v = 1/f - 1/S, and the
/// sensor stands where the focus distance is sharp. The width of the bundle there is the blur circle.
#[test]
fn prop_lens_focus() {
    let (mut r, mut bad, mut good, mut left_out) = (Rng(54), 0, 0, 0);
    for _ in 0..1500 {
        let (focus, f_mm, stop) = (r.range(0.5, 30.0), r.range(12.0, 135.0), r.range(1.2, 22.0));
        let (middle, k) = (r.range(1.0, 25.0), r.range(0.05, 0.8));
        let mut film = sharp(|_| focus);
        film.meshes.insert("die".into(), cube("die", half(k)));
        film.mesh_bounds.insert("die".into(), half(k));
        for s in &mut film.samples {
            s.nodes = Some([("die".to_string(), at_place(0.0, 0.0, 10.0 - middle))].into());
            let lens = s.camera.as_mut().unwrap().lens.as_mut().unwrap();
            (lens.focal_mm, lens.f_number) = (f_mm, stop);
        }
        let f = f_mm / 1000.0;
        let sensor = 1.0 / (1.0 / f - 1.0 / focus);
        let mut best = f64::MAX;
        for i in 0..=4000 {
            let s = middle - k + 2.0 * k * i as f64 / 4000.0;
            if s < 0.1 {
                continue;
            }
            let meet = 1.0 / (1.0 / f - 1.0 / s);
            // a ray from the rim at height f / 2N to the meeting point, cut at the sensor
            let rim = f / stop / 2.0;
            let height = rim * (1.0 - sensor / meet);
            best = best.min(2.0 * height.abs() / (0.024 * 1.5f64.hypot(1.0)));
        }
        if middle - k < 0.1 || (best * 1500.0 - 1.0).abs() < 0.02 {
            left_out += 1;
            continue;
        }
        let v = go(Sharp, &film).verdict;
        // 4000 steps come within a hair of the sharpest depth
        assert_eq!(
            v,
            if best * 1500.0 > 1.0 { Verdict::Fail } else { Verdict::Pass },
            "{focus} {f_mm} {stop} {middle} {k} {best}"
        );
        if best * 1500.0 > 1.0 {
            bad += 1
        } else {
            good += 1
        }
    }
    println!("lens.focus: {bad} soft, {good} sharp, {left_out} left out near the limit");
    assert!(bad > 200 && good > 200 && left_out < 60);
}

// ---------- line.cross ----------
/// Two people at x = -1 and x = 1; the camera jumps at 0.5 s from a to b.
fn talk(a: V3, b: V3, crosses: Vec<f64>) -> Film {
    let mut m = Make::frames([1600.0, 900.0], 10.0, 1.0, |k, t| Sample {
        camera: Some(camera(if k < 5 { a } else { b }, [0.0, 1.0, 0.0], 40.0, 16.0 / 9.0)),
        nodes: Some(
            [("ann".to_string(), at_place(-1.0, 0.0, 0.0)), ("bob".to_string(), at_place(1.0, 0.0, 0.0))].into(),
        ),
        ..at(t)
    });
    m.header.cuts = vec![0.5];
    for id in ["ann", "bob"] {
        m.def(Line::Node(NodeDef { bounds: Some(half(0.3)), ..node(id) }));
    }
    let axis = Axis { a: "node:ann".into(), b: "node:bob".into(), from: 0.0, to: 1.0, crosses };
    m.def(Line::Intent(Intent { axes: vec![axis], ..Default::default() }));
    m.build()
}
#[test]
fn good_line_cross() {
    let ok = |a, b, c| go(SameSide, &talk(a, b, c)).verdict;
    assert_eq!(ok([-2.0, 1.5, 3.0], [2.0, 1.5, 3.0], vec![]), Verdict::Pass, "shot and answer");
    assert_eq!(ok([-2.0, 1.5, 3.0], [6.0, 1.5, -0.5], vec![]), Verdict::Pass, "a neutral shot, 5 degrees off");
    assert_eq!(ok([-2.0, 1.5, 3.0], [2.0, 1.5, -3.0], vec![0.5]), Verdict::Skip, "meant, and nothing else to test");
}
#[test]
fn bad_line_cross() {
    let film = talk([-3.0, 1.5, 3.0], [1.0, 1.5, -3.0], vec![]);
    let r = go(SameSide, &film);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
    let f = &r.findings[0];
    assert!(f.from == 0.5 && (f.measured - 45.0).abs() < 1e-9, "45 degrees before, 71.6 after: {f:?}");
    assert!((go(SameSide, &shifted(&film, 3)).findings[0].from - 0.8).abs() < 1e-9);
}
/// The slow way takes the bearing of the camera from the middle of the line with atan2, for any up direction.
#[test]
fn prop_line_cross() {
    let (mut r, mut bad, mut good, mut left_out) = (Rng(55), 0, 0, 0);
    for _ in 0..1500 {
        let spot = |r: &mut Rng| [r.range(-5.0, 5.0), r.range(0.0, 3.0), r.range(-5.0, 5.0)];
        let (a, b, c, d) = (spot(&mut r), spot(&mut r), spot(&mut r), spot(&mut r));
        let bearing = |eye: V3| {
            let (x, z) = (eye[0] - (a[0] + b[0]) / 2.0, eye[2] - (a[2] + b[2]) / 2.0);
            let turn = z.atan2(x) - (b[2] - a[2]).atan2(b[0] - a[0]);
            // -180 to 180, then folded: the angle to the line, with the side as its sign
            let turn = turn.sin().atan2(turn.cos()).to_degrees();
            if turn.abs() > 90.0 {
                turn.signum() * (180.0 - turn.abs())
            } else {
                turn
            }
        };
        let (p, q) = (bearing(c), bearing(d));
        if (p.abs() - 10.0).abs() < 1e-6 || (q.abs() - 10.0).abs() < 1e-6 {
            left_out += 1;
            continue;
        }
        let mut film = talk([0.0, 1.0, 9.0], [0.0, 1.0, 9.0], vec![]);
        for (i, s) in film.samples.iter_mut().enumerate() {
            s.camera = Some(camera(if i < 5 { c } else { d }, [20.0, 1.0, 1.0], 40.0, 1.0));
            let at = |p: V3| placed(math::translation(p));
            s.nodes = Some([("ann".to_string(), at(a)), ("bob".to_string(), at(b))].into());
        }
        let crossed = p * q < 0.0 && p.abs() > 10.0 && q.abs() > 10.0;
        let v = go(SameSide, &film).verdict;
        assert_eq!(v, if crossed { Verdict::Fail } else { Verdict::Pass }, "{p} {q}");
        if crossed {
            bad += 1
        } else {
            good += 1
        }
    }
    println!("line.cross: {bad} over the line, {good} not, {left_out} left out");
    assert!(bad > 300 && good > 300 && left_out < 5);
}
