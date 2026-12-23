use super::*;
use crate::scene::*;
use film_core::{math::mul, model::*, testkit::*};

fn joint(name: &str, parent: Option<usize>, rest: [f64; 3]) -> Joint {
    Joint { name: name.into(), parent, rest: math::translation(rest), limit: None }
}
fn film(joints: Vec<Joint>, rigid: bool, pose: impl Fn(f64) -> Vec<Mat4>) -> Film {
    let mut m = Make::frames([100.0, 100.0], 10.0, 1.0, |_, t| Sample {
        rigs: Some([("hand".to_string(), pose(t))].into()),
        ..at(t)
    });
    m.def(Line::Rig(Rig { id: "hand".into(), rigid, joints, ext: None }));
    m.build()
}
fn turn(axis: [f64; 3], degrees: f64) -> Mat4 {
    Pose { t: [0.0; 3], q: math::quat_axis(axis, degrees.to_radians()), s: [1.0; 3] }.matrix()
}
/// A right hand, palm down, fingers along -z: the thumb is mounted on the left, at -x.
fn hand() -> Vec<Joint> {
    vec![
        joint("wrist", None, [0.0; 3]),
        joint("thumb", Some(0), [-0.04, 0.0, -0.03]),
        joint("index", Some(0), [-0.02, 0.0, -0.09]),
        joint("tip", Some(2), [0.0, 0.0, -0.04]),
    ]
}
/// World matrices from one local turn for each joint. wrong changes the local matrix of a joint.
fn posed(joints: &[Joint], root: &Mat4, turns: &[Mat4], wrong: impl Fn(usize, Mat4) -> Mat4) -> Vec<Mat4> {
    let mut all: Vec<Mat4> = Vec::new();
    for (k, j) in joints.iter().enumerate() {
        let local = wrong(k, mul(&j.rest, &turns[k]));
        let m = j.parent.map_or_else(|| mul(root, &local), |p| mul(&all[p], &local));
        all.push(m);
    }
    all
}
fn bends(r: &mut Rng, n: usize) -> Vec<Mat4> {
    (0..n).map(|_| turn(r.point(1.0), r.range(0.0, 90.0))).collect()
}

// ---------- rig.length ----------
#[test]
fn good_rig_length() {
    let mut r = Rng(71);
    let turns = bends(&mut r, 4);
    // the hand moves, bends and is twice as large as at rest
    let root = Pose { t: [3.0, 1.0, 2.0], q: math::quat_axis([1.0, 2.0, 0.5], 1.0), s: [2.0; 3] }.matrix();
    let ok = film(hand(), true, |_| posed(&hand(), &root, &turns, |_, m| m));
    assert_eq!(go(Bones, &ok).verdict, Verdict::Pass);
    let loose = film(hand(), false, |_| posed(&hand(), &root, &turns, |_, m| m));
    assert_eq!(go(Bones, &loose).verdict, Verdict::Skip, "nothing was promised");
}
#[test]
fn bad_rig_length() {
    // the tip slides out along the finger: 4 cm at rest, and 2 mm more in each frame
    let still = vec![math::IDENTITY; 4];
    let stretch = |t: f64| {
        posed(&hand(), &math::IDENTITY, &still, |k, m| {
            if k == 3 {
                mul(&math::translation([0.0, 0.0, -0.02 * t]), &m)
            } else {
                m
            }
        })
    };
    let film = film(hand(), true, stretch);
    let r = go(Bones, &film);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
    let f = &r.findings[0];
    assert!(
        (f.measured - 0.45).abs() < 1e-9 && (f.from - 0.1).abs() < 1e-9 && f.seen[0].id == "joint:hand/tip",
        "{f:?}"
    );
    assert!((go(Bones, &shifted(&film, 2)).findings[0].from - 0.3).abs() < 1e-9);
}
/// Random hands in random poses, with one bone made longer or shorter by a known factor.
#[test]
fn prop_rig_length() {
    let (mut r, mut bad, mut good, mut left_out) = (Rng(72), 0, 0, 0);
    for _ in 0..1500 {
        let mut joints = hand();
        for j in &mut joints[1..] {
            j.rest = mul(&math::translation(r.point(0.1)), &turn(r.point(1.0), 50.0))
        }
        let (turns, root, which) = (bends(&mut r, 4), turned(&mut r, 5.0).matrix(), 1 + r.below(3));
        let factor = 1.0 + r.range(-0.03, 0.03);
        if ((factor - 1.0).abs() - 0.01).abs() < 1e-6 {
            left_out += 1;
            continue;
        }
        let pose = posed(&joints, &root, &turns, |k, mut m| {
            if k == which {
                m[12..15].iter_mut().for_each(|x| *x *= factor)
            }
            m
        });
        let v = go(Bones, &film(joints, true, |_| pose.clone()));
        let wrong = (factor - 1.0).abs() > 0.01;
        assert_eq!(v.verdict, if wrong { Verdict::Fail } else { Verdict::Pass }, "{factor} {v:?}");
        if wrong {
            assert!(v.findings.len() == 1 && (v.findings[0].measured - (factor - 1.0).abs()).abs() < 1e-6);
            bad += 1
        } else {
            good += 1
        }
    }
    println!("rig.length: {bad} stretched, {good} not, {left_out} left out near the limit");
    assert!(bad > 400 && good > 300 && left_out < 5);
}

// ---------- rig.side ----------
#[test]
fn good_rig_side() {
    let mut r = Rng(73);
    let film =
        film(hand(), true, |_| posed(&hand(), &turned(&mut Rng(9), 3.0).matrix(), &bends(&mut Rng(8), 4), |_, m| m));
    assert_eq!(go(Sides, &film).verdict, Verdict::Pass);
    // a left hand made as a mirrored rig, with the mirror in its root: all of it is mirrored alike
    let mirror = math::from_columns([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.5, 1.0, 0.0]);
    let turns = bends(&mut r, 4);
    let left = self::film(hand(), true, |_| posed(&hand(), &mirror, &turns, |_, m| m));
    assert_eq!(go(Sides, &left).verdict, Verdict::Pass);
}
#[test]
fn bad_rig_side() {
    // the thumb jumps to the other side of the palm at 0.5 s: from (-4, -3) to (4, -3) cm, which is 2 atan(4/3)
    let still = vec![math::IDENTITY; 4];
    let swap = |t: f64| {
        posed(&hand(), &turn([0.0, 1.0, 0.3], 70.0), &still, |k, mut m| {
            if k == 1 && t > 0.45 {
                m[12] = -m[12]
            }
            m
        })
    };
    let film = film(hand(), true, swap);
    let r = go(Sides, &film);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
    let f = &r.findings[0];
    let angle = 2.0 * (4.0f64 / 3.0).atan().to_degrees();
    assert!(f.from == 0.5 && f.to == 1.0 && (f.measured - angle).abs() < 1e-6, "{f:?}");
    assert_eq!(f.seen[0].id, "joint:hand/thumb");
    assert_eq!(go(Bones, &film).verdict, Verdict::Pass, "its length is right, so rig.length cannot see it");
    // the wrist is scaled by -1 below a forearm: a right hand turns into a left one
    let mut arm = hand();
    arm.insert(0, joint("forearm", None, [0.0, 0.0, 0.3]));
    arm[1].parent = Some(0);
    for j in &mut arm[2..] {
        j.parent = j.parent.map(|p| p + 1)
    }
    let flip = math::from_columns([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0; 3]);
    let still = vec![math::IDENTITY; 5];
    let pose = posed(&arm, &math::IDENTITY, &still, |k, m| if k == 1 { mul(&m, &flip) } else { m });
    let r = go(Sides, &self::film(arm, true, |_| pose.clone()));
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
    assert!(r.findings[0].message.contains("mirror") && r.findings[0].seen[0].id == "joint:hand/wrist");
}
/// Random hands in random poses, with the mount of one joint turned by a known angle about an axis square to it, or
/// one joint mirrored.
#[test]
fn prop_rig_side() {
    let (mut r, mut bad, mut good, mut left_out) = (Rng(74), 0, 0, 0);
    for _ in 0..1500 {
        let mut joints = hand();
        for j in &mut joints[1..] {
            j.rest = mul(&math::translation(r.point(0.1)), &turn(r.point(1.0), 50.0))
        }
        let (turns, root, which) = (bends(&mut r, 4), turned(&mut r, 5.0).matrix(), 1 + r.below(3));
        let mirrored = r.below(4) == 0;
        let angle = r.range(0.0, 20.0);
        if (angle - 10.0).abs() < 1e-3 {
            left_out += 1;
            continue;
        }
        let rest = math::origin(&joints[which].rest);
        let axis = math::cross(rest, r.point(1.0));
        let pose = posed(&joints, &root, &turns, |k, mut m| {
            if k == which && mirrored {
                m[4..7].iter_mut().for_each(|x| *x = -*x)
            } else if k == which {
                let place = math::point(&turn(axis, angle), rest);
                m[12..15].copy_from_slice(&place)
            }
            m
        });
        let got = go(Sides, &film(joints, true, |_| pose.clone()));
        let wrong = mirrored || angle > 10.0;
        assert_eq!(got.verdict, if wrong { Verdict::Fail } else { Verdict::Pass }, "{angle} {mirrored} {got:?}");
        if wrong {
            assert!(got.findings.iter().any(|f| mirrored || (f.measured - angle).abs() < 1e-4), "{angle} {got:?}");
            bad += 1
        } else {
            good += 1
        }
    }
    println!("rig.side: {bad} on the wrong side, {good} right, {left_out} left out near the limit");
    assert!(bad > 400 && good > 400 && left_out < 5);
}

// ---------- rig.limit ----------
/// The thumb may turn by 0 to 60 degrees about y, and swing 15 degrees off it.
fn limited(pose: impl Fn(f64) -> Mat4) -> Film {
    let mut joints = hand();
    // at rest the joint is turned already
    joints[1].rest = mul(&joints[1].rest, &turn([0.3, 1.0, -0.5], 65.0));
    joints[1].limit = Some(Limit { axis: [0.0, 2.0, 0.0], twist_deg: [0.0, 60.0], swing_deg: 15.0 });
    let root = turn([1.0, 0.4, 0.2], 80.0);
    let of = joints.clone();
    film(joints, true, move |t| {
        let turns = vec![math::IDENTITY, pose(t), math::IDENTITY, math::IDENTITY];
        posed(&of, &root, &turns, |_, m| m)
    })
}
#[test]
fn good_rig_limit() {
    let r = go(Limits, &limited(|t| turn([0.0, 1.0, 0.0], 60.0 * t)));
    assert_eq!(r.verdict, Verdict::Pass, "{r:?}");
    assert_eq!(go(Limits, &limited(|t| turn([1.0, 0.0, 1.0], 14.0 * t))).verdict, Verdict::Pass);
}
#[test]
fn bad_rig_limit() {
    // the thumb bends back over the hand: 100 degrees a second, over 60 from 0.7 s on
    let film = limited(|t| turn([0.0, 1.0, 0.0], 100.0 * t));
    let r = go(Limits, &film);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
    let f = &r.findings[0];
    assert!((f.from - 0.7).abs() < 1e-9 && (f.measured - 90.0).abs() < 1e-6 && f.to == 1.0, "{f:?}");
    assert!((go(Limits, &shifted(&film, 1)).findings[0].from - 0.8).abs() < 1e-9);
    // the wrong way round, and off its axis
    let back = go(Limits, &limited(|_| turn([0.0, 1.0, 0.0], -20.0)));
    assert!(back.verdict == Verdict::Fail && (back.findings[0].measured + 20.0).abs() < 1e-6, "{back:?}");
    let off = go(Limits, &limited(|_| turn([1.0, 0.0, 0.0], 40.0)));
    assert!(off.verdict == Verdict::Fail && off.findings[0].message.contains("swings"), "{off:?}");
}
/// The turn is built from a known twist and a known swing about an axis square to it.
#[test]
fn prop_rig_limit() {
    let (mut r, mut bad, mut good, mut left_out) = (Rng(75), 0, 0, 0);
    for _ in 0..3000 {
        let axis = math::unit(r.point(1.0)).unwrap();
        let square = math::unit(math::cross(axis, r.point(1.0))).unwrap();
        let (twist, swing) = (r.range(-179.0, 179.0), r.range(0.0, 170.0));
        let (a, b, most) = (r.range(-170.0, 0.0), r.range(0.0, 170.0), r.range(5.0, 170.0));
        let edge = [twist - a, b - twist, most - swing].map(|x| (x + 0.1).abs()).into_iter().fold(f64::MAX, f64::min);
        if edge < 0.01 {
            left_out += 1;
            continue;
        }
        let m = mul(&turn(square, swing), &turn(axis, twist));
        let mut film = limited(|_| m);
        film.rigs.get_mut("hand").unwrap().joints[1].limit =
            Some(Limit { axis: math::scale(axis, 0.3), twist_deg: [a, b], swing_deg: most });
        let wrong = twist < a - 0.1 || twist > b + 0.1 || swing > most + 0.1;
        let got = go(Limits, &film);
        assert_eq!(
            got.verdict,
            if wrong { Verdict::Fail } else { Verdict::Pass },
            "{twist} {swing} {a} {b} {most} {got:?}"
        );
        if wrong {
            bad += 1
        } else {
            good += 1
        }
    }
    println!("rig.limit: {bad} over a limit, {good} within, {left_out} left out near a limit");
    assert!(bad > 500 && good > 300 && left_out < 20);
}

// ---------- spin.alias ----------
fn wheel(fps: f64, fold: u32, turns: f64) -> Film {
    let mut m = Make::frames([100.0, 100.0], fps, 1.0, |_, t| Sample {
        nodes: Some([("wheel".to_string(), at_place(0.0, 0.0, 0.0))].into()),
        ..at(t)
    });
    m.def(Line::Node(node("wheel")));
    let spin = Spin { of: "node:wheel".into(), fold, turns_per_second: turns, from: None, to: None };
    m.def(Line::Intent(Intent { spins: vec![spin], ..Default::default() }));
    m.build()
}
#[test]
fn good_spin_alias() {
    // 8 spokes at 30 frames a second: up to 1.875 turns a second
    assert_eq!(go(Spins, &wheel(30.0, 8, 1.87)).verdict, Verdict::Pass);
    assert_eq!(go(Spins, &wheel(30.0, 8, -1.87)).verdict, Verdict::Pass);
}
#[test]
fn bad_spin_alias() {
    let word = |turns: f64| {
        let r = go(Spins, &wheel(30.0, 8, turns));
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{turns} {r:?}");
        r.findings[0].message.clone()
    };
    assert!(word(1.875).contains("to and fro") && word(3.75).contains("still"));
    assert!(word(3.0).contains("backwards") && word(4.0).contains("slowly"));
    let f = go(Spins, &shifted(&wheel(30.0, 8, 3.0), 3)).findings.remove(0);
    assert!((f.from - 0.1).abs() < 1e-9 && (f.measured - 0.8).abs() < 1e-12);
}
/// The slow way draws the spokes in two frames in a row and joins each spoke to the nearest one, as an eye does.
#[test]
fn prop_spin_alias() {
    let (mut r, mut bad, mut good, mut left_out) = (Rng(76), 0, 0, 0);
    for _ in 0..2000 {
        let (fps, fold, turns) = (r.range(12.0, 60.0), 1 + r.below(12) as u32, r.range(-8.0, 8.0));
        let step = turns / fps * 360.0;
        let spokes = |first: f64| (0..fold).map(move |k| first + 360.0 * k as f64 / fold as f64);
        let nearest = spokes(step)
            .map(|a| {
                let a = a.rem_euclid(360.0);
                if a > 180.0 {
                    a - 360.0
                } else {
                    a
                }
            })
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap();
        if (step.abs() - 180.0 / fold as f64).abs() < 1e-6 {
            left_out += 1;
            continue;
        }
        let fooled = (nearest - step).abs() > 1e-6;
        let v = go(Spins, &wheel(fps, fold, turns)).verdict;
        assert_eq!(v, if fooled { Verdict::Fail } else { Verdict::Pass }, "{fps} {fold} {turns}");
        if fooled {
            bad += 1
        } else {
            good += 1
        }
    }
    println!("spin.alias: {bad} look wrong, {good} right, {left_out} left out");
    assert!(bad > 400 && good > 400 && left_out < 5);
}
