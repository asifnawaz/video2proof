use super::*;
use crate::scene::*;
use film_core::{
    math::{add, from_columns, mul, rotate, translation, Pose, IDENTITY},
    model::*,
    testkit::*,
};

const PARTS: [&str; 7] = ["UpperArm", "LowerArm", "Hand", "UpperLeg", "LowerLeg", "Foot", "Toes"];
const PARENTS: [Option<usize>; 18] = {
    let s = Some(0);
    [
        None,
        s,
        s,
        Some(1),
        Some(1),
        Some(4),
        Some(5),
        s,
        Some(7),
        Some(8),
        Some(9),
        Some(1),
        Some(11),
        Some(12),
        s,
        Some(14),
        Some(15),
        Some(16),
    ]
};
/// A walking person, made by formula: the hips go on evenly, a foot stands for 0.6 of a second or swings for 0.4.
#[derive(Clone)]
struct Walker {
    /// 1: legs of 0.88
    size: f64,
    speed: f64,
    fps: f64,
    turn: Mat4,
    /// from, how long, how fast: the whole person slips along with both feet
    skid: (f64, f64, f64),
    /// the left knee goes to the other side from here to here
    back: (f64, f64),
}
impl Walker {
    fn new(fps: f64) -> Walker {
        Walker { size: 1.0, speed: 1.0, fps, turn: IDENTITY, skid: (0.0, 0.0, 0.0), back: (9.0, 9.0) }
    }
    fn places(&self, t: f64) -> Vec<V3> {
        let z = self.speed * t + self.skid.2 * (t - self.skid.0).clamp(0.0, self.skid.1);
        let slip = z - self.speed * t;
        let mut p: Vec<V3> = vec![[0.0, 0.9, z], [0.0, 1.35, z], [0.0, 0.9, z], [0.0, 1.5, z]];
        for side in [0, 1] {
            let (x, half) = ([1.0, -1.0][side], 0.5 * side as f64);
            p.extend([[0.18 * x, 1.35, z], [0.18 * x, 1.07, z + 0.02], [0.18 * x, 0.83, z + 0.08]]);
            let u = t + half + 0.3;
            let q = ((u - u.floor() - 0.6) / 0.4).max(0.0);
            let at = self.speed * (u.floor() - half + q * q * (3.0 - 2.0 * q));
            let (hip, ankle) =
                ([0.09 * x, 0.9, self.speed * t], [0.09 * x, 0.08 + 0.1 * (std::f64::consts::PI * q).sin(), at]);
            let way = sub(ankle, hip);
            let d = len(way);
            // the knee lies in front of the middle between them
            let front = unit(math::cross(way, [1.0, 0.0, 0.0])).unwrap();
            let front = if side == 0 && t >= self.back.0 && t <= self.back.1 { scale(front, -1.0) } else { front };
            let knee = add(add(hip, scale(way, 0.5)), scale(front, (0.44 * 0.44 - d * d / 4.0).max(0.0).sqrt()));
            for v in [hip, knee, ankle, [0.09 * x, ankle[1] - 0.06, at + 0.14]] {
                p.push([v[0], v[1], v[2] + slip]);
            }
        }
        // numbers of joints: hips, chest, spare, head, then left arm, left leg, right arm, right leg
        p.iter().map(|v| rotate(Pose::split(&self.turn).unwrap().q, scale(*v, self.size))).collect()
    }
    fn film(&self, seconds: f64) -> Film {
        self.film_with(seconds, |p| p)
    }
    fn film_with(&self, seconds: f64, mut change: impl FnMut(Vec<V3>) -> Vec<V3>) -> Film {
        let mut m = Make::frames([100.0, 100.0], self.fps, seconds, |_, t| Sample {
            rigs: Some([("p".to_string(), change(self.places(t)).into_iter().map(translation).collect())].into()),
            ..at(t)
        });
        let mut names = vec!["Hips".to_string(), "Chest".into(), "Spare".into(), "Head".into()];
        names.extend(["Left", "Right"].iter().flat_map(|s| PARTS.map(|p| format!("{s}{p}"))));
        let joints = names.into_iter().zip(PARENTS);
        let joints = joints.map(|(name, parent)| Joint { name, parent, rest: IDENTITY, limit: None }).collect();
        m.def(Line::Rig(Rig { id: "p".into(), rigid: false, joints, ext: None }));
        m.def(Line::Intent(Intent {
            humans: vec![Human { rig: "p".into(), ..Default::default() }],
            ..Default::default()
        }));
        m.build()
    }
}
fn about(axis: V3, degrees: f64) -> Mat4 {
    Pose { t: [0.0; 3], q: quat_axis(axis, degrees.to_radians()), s: [1.0; 3] }.matrix()
}

// ---------- names ----------
#[test]
fn names_of_common_rigs() {
    let all = ["upper_arm", "lower_arm", "hand", "upper_leg", "lower_leg", "foot", "toes"];
    let rigs: [[&str; 7]; 9] = [
        [
            "mixamorig:LeftArm",
            "mixamorig:LeftForeArm",
            "mixamorig:LeftHand",
            "mixamorig:LeftUpLeg",
            "mixamorig:LeftLeg",
            "mixamorig:LeftFoot",
            "mixamorig:LeftToeBase",
        ],
        [
            "J_Bip_L_UpperArm",
            "J_Bip_L_LowerArm",
            "J_Bip_L_Hand",
            "J_Bip_L_UpperLeg",
            "J_Bip_L_LowerLeg",
            "J_Bip_L_Foot",
            "J_Bip_L_ToeBase",
        ],
        ["leftUpperArm", "leftLowerArm", "leftHand", "leftUpperLeg", "leftLowerLeg", "leftFoot", "leftToes"],
        ["DEF-upper_arm.L", "DEF-forearm.L", "DEF-hand.L", "DEF-thigh.L", "DEF-shin.L", "DEF-foot.L", "DEF-toe.L"],
        ["upper_arm.L.001", "forearm.L.001", "hand.L", "thigh.L.001", "shin.L.001", "foot.L", "toe.L"],
        ["upperarm_l", "lowerarm_l", "hand_l", "thigh_l", "calf_l", "foot_l", "ball_l"],
        [
            "Bip001 L UpperArm",
            "Bip001 L Forearm",
            "Bip001 L Hand",
            "Bip001 L Thigh",
            "Bip001 L Calf",
            "Bip001 L Foot",
            "Bip001 L Toe0",
        ],
        ["lUpperArm", "lForeArm", "lHand", "lThigh", "lShin", "lFoot", "lToe"],
        ["LeftArm", "LeftElbow", "LeftWrist", "LeftThigh", "LeftKnee", "LeftAnkle", "LeftToe"],
    ];
    for rig in rigs {
        for (name, part) in rig.iter().zip(all) {
            assert_eq!(part_of(name), Some((0, part)), "{name}");
        }
        let right = |n: &str| {
            let n = n
                .replace("left", "right")
                .replace("Left", "Right")
                .replace("_L_", "_R_")
                .replace(".L", ".R")
                .replace(" L ", " R ");
            let n = n.strip_suffix("_l").map(|n| format!("{n}_r")).unwrap_or(n);
            n.strip_prefix('l').map(|n| format!("r{n}")).unwrap_or(n)
        };
        assert_eq!(part_of(&right(rig[0])), Some((1, "upper_arm")), "{}", right(rig[0]));
    }
    for no in [
        "ORG-thigh.L",
        "MCH-foot.L",
        "ik_foot_l",
        "upperarm_twist_01_l",
        "LeftToe_End",
        "Hips",
        "Spine",
        "LeftHandIndex1",
        "legacy",
        "",
    ] {
        assert_eq!(part_of(no), None, "{no}");
    }
    assert_eq!((part_of("LeftHip"), part_of("L_Shoulder")), (Some((0, "hip")), Some((0, "shoulder"))));
}
#[test]
fn a_body_is_found_or_named() {
    let joints = |names: &[(&str, Option<usize>)]| Rig {
        id: "p".into(),
        rigid: false,
        joints: names
            .iter()
            .map(|(n, p)| Joint { name: n.to_string(), parent: *p, rest: IDENTITY, limit: None })
            .collect(),
        ext: None,
    };
    // the names of joints, not of bones; the collar bone is no upper arm when there is one
    let r = joints(&[
        ("root", None),
        ("LeftHip", Some(0)),
        ("LeftKnee", Some(1)),
        ("LeftAnkle", Some(2)),
        ("RightHip", Some(0)),
        ("RightKnee", Some(4)),
        ("RightAnkle", Some(5)),
        ("LeftShoulder", Some(0)),
        ("LeftArm", Some(7)),
        ("LeftForeArm", Some(8)),
        ("LeftHand", Some(9)),
    ]);
    let b = Body::of(&Human::default(), &r);
    assert_eq!((b.hips, b.legs, b.arms[0]), (Some(0), [Some([1, 2, 3]), Some([4, 5, 6])], Some([8, 9, 10])));
    assert_eq!(b.missing, ["right_upper_arm", "right_lower_arm", "right_hand"]);
    // a wrist and a hand in one arm: the hand is the end of it
    let both = joints(&[("LeftArm", None), ("LeftForeArm", Some(0)), ("LeftWrist", Some(1)), ("LeftHand", Some(2))]);
    assert_eq!(Body::of(&Human::default(), &both).arms[0], Some([0, 1, 3]));
    // what is named by hand wins
    let h = Human { left_foot: Some("root".into()), right_hand: Some("LeftHand".into()), ..Default::default() };
    let b = Body::of(&h, &r);
    assert_eq!((b.legs[0], b.missing.len()), (Some([1, 2, 0]), 2));
    // no names: the checks say so
    let mut m = Make::frames([100.0, 100.0], 20.0, 1.0, |_, t| Sample {
        rigs: Some([("p".to_string(), vec![IDENTITY; 2])].into()),
        ..at(t)
    });
    m.def(Line::Rig(joints(&[("joint0", None), ("joint1", Some(0))])));
    m.def(Line::Intent(Intent { humans: vec![Human { rig: "p".into(), ..Default::default() }], ..Default::default() }));
    for c in [go(Bend, &m.build()), go(Slide, &m.build())] {
        assert!(c.verdict == Verdict::Unsure && format!("{c:?}").contains("left_upper_arm"), "{c:?}");
    }
    assert_eq!(go(Bend, &Make::frames([9.0, 9.0], 20.0, 1.0, |_, t| at(t)).build()).verdict, Verdict::Skip);
}

// ---------- rig.snap ----------
/// Two joints: the second turns by angle(t) degrees about a tilted axis, while the first turns too. Its bones have this scale.
fn arm(fps: f64, seconds: f64, size: f64, angle: impl Fn(usize, f64) -> f64) -> Film {
    let mut m = Make::frames([100.0, 100.0], fps, seconds, |i, t| {
        let root = mul(
            &about([0.3, 1.0, 0.2], 200.0 * t),
            &Pose { t: [1.0, 2.0, t], q: [0.0, 0.0, 0.0, 1.0], s: [size; 3] }.matrix(),
        );
        let own = mul(&root, &mul(&translation([0.0, 0.3, 0.0]), &about([1.0, 0.5, 0.0], angle(i, t))));
        let six = |m: Mat4| m.map(|v| (v * 1e6).round() / 1e6);
        Sample { rigs: Some([("p".to_string(), vec![six(root), six(own)])].into()), ..at(t) }
    });
    let joint = |name: &str, parent| Joint { name: name.into(), parent, rest: IDENTITY, limit: None };
    m.def(Line::Rig(Rig {
        id: "p".into(),
        rigid: false,
        joints: vec![joint("a", None), joint("b", Some(0))],
        ext: None,
    }));
    m.build()
}
#[test]
fn good_rig_snap() {
    let ok = |f: &dyn Fn(usize, f64) -> f64| {
        let r = go(Snap, &arm(30.0, 2.0, 1.0, f));
        assert_eq!(r.verdict, Verdict::Pass, "{r:?}");
    };
    ok(&|_, t| 90.0 * (3.0 * t).sin());
    ok(&|_, t| 600.0 * t);
    // a new pose that stays, a blow over some pictures, and a shake that goes on
    ok(&|_, t| if t < 1.0 { 0.0 } else { 60.0 });
    ok(&|i, _| [0.0, 25.0, 50.0, 25.0, 0.0][(i.max(28) - 28).min(4)]);
    ok(&|i, _| 30.0 * (i % 2) as f64);
    ok(&|i, _| if i == 30 { 14.0 } else { 0.0 });
    // two poses to go and one to come back, the other way round, and a twitch that comes again and again
    ok(&|i, _| [0.0, 20.0, 40.0, 0.0][(i.max(28) - 28).min(3)]);
    ok(&|i, _| [0.0, 40.0, 20.0, 0.0][(i.max(28) - 28).min(3)]);
    ok(&|i, _| if i % 4 == 3 { 30.0 } else { 0.0 });
}
#[test]
fn a_loop_a_jump_and_a_cut_are_no_snap() {
    // a swing that starts again from its first pose every half second
    let again = arm(30.0, 3.0, 1.0, |i, _| 4.0 * (i % 15) as f64);
    assert_eq!(go(Snap, &again).verdict, Verdict::Pass);
    // the whole body is put elsewhere for one picture, or turned round for good
    let mut there = arm(30.0, 2.0, 1.0, |_, t| 60.0 * t);
    for m in there.samples[30].rigs.as_mut().unwrap().get_mut("p").unwrap() {
        *m = mul(&translation([5.0, 0.0, 2.0]), m);
    }
    assert_eq!(go(Snap, &there).verdict, Verdict::Pass);
    let mut round = arm(30.0, 2.0, 1.0, |_, t| 60.0 * t);
    for s in &mut round.samples[30..] {
        for m in s.rigs.as_mut().unwrap().get_mut("p").unwrap() {
            *m = mul(&about([0.0, 1.0, 0.0], 120.0), m);
        }
    }
    assert_eq!(go(Snap, &round).verdict, Verdict::Pass);
    // a shot of one picture between two declared cuts
    let mut shot = arm(30.0, 2.0, 1.0, |i, _| if i == 30 { 50.0 } else { 0.0 });
    assert_eq!(go(Snap, &shot).findings.len(), 1);
    shot.header.cuts = vec![1.0, 31.0 / 30.0];
    assert_eq!(go(Snap, &shot).verdict, Verdict::Pass);
}
#[test]
fn bad_rig_snap() {
    // one pose, at any rate, in a joint that rests or turns fast, with bones in metres or centimetres
    for fps in [24.0, 30.0, 60.0] {
        for speed in [0.0, 300.0] {
            for size in [1.0, 0.01] {
                let film = arm(fps, 2.0, size, |i, t| speed * t + if i == 30 { 40.0 } else { 0.0 });
                let r = go(Snap, &film);
                assert_eq!((r.verdict, r.findings.len()), (Verdict::Info, 1), "{fps} {speed} {size} {r:?}");
                let f = &r.findings[0];
                assert!(
                    (f.measured - 40.0).abs() < 0.1
                        && (f.from - 30.0 / fps).abs() < 1e-9
                        && f.seen[0].id == "joint:p/b",
                    "{f:?}"
                );
            }
        }
    }
    let film = arm(30.0, 2.0, 1.0, |i, _| if i == 30 { 40.0 } else { 0.0 });
    assert!((go(Snap, &shifted(&film, 6)).findings[0].from - 1.2).abs() < 1e-9);
    assert_eq!(go(Snap, &rated(&film, 2)).findings.len(), 1, "each picture stands twice");
    // too far apart, and joints that cannot be read
    assert_eq!(go(Snap, &arm(10.0, 3.0, 1.0, |_, _| 0.0)).verdict, Verdict::Skip);
    let mut flat = Make::frames([9.0, 9.0], 30.0, 1.0, |_, t| {
        let shear = from_columns([1.0, 0.0, 0.0], [0.5, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0; 3]);
        Sample { rigs: Some([("p".to_string(), vec![IDENTITY, shear])].into()), ..at(t) }
    });
    let joint = |name: &str, parent| Joint { name: name.into(), parent, rest: IDENTITY, limit: None };
    flat.def(Line::Rig(Rig {
        id: "p".into(),
        rigid: false,
        joints: vec![joint("a", None), joint("b", Some(0))],
        ext: None,
    }));
    let r = go(Snap, &flat.build());
    assert!(
        r.verdict == Verdict::Unsure && format!("{r:?}").contains("1 joints of p"),
        "a joint that is not read is told: {r:?}"
    );
}
#[test]
fn prop_rig_snap() {
    // angles about one axis: the same question with plain numbers
    let mut r = Rng(83);
    let (mut yes, mut no) = (0, 0);
    for _ in 0..300 {
        let (fps, speed, spike) = (r.range(18.0, 60.0), r.range(0.0, 400.0), r.range(0.0, 60.0));
        let (wave, rate) = (r.range(0.0, 40.0), r.range(1.0, 14.0));
        let k = 20 + r.below(10);
        let angle = |i: usize| {
            let t = i as f64 / fps;
            speed * t + wave * (rate * t).sin() + if i == k { spike } else { 0.0 }
        };
        let off = |a: usize, n: usize, b: usize| {
            let part = (n - a) as f64 / (b - a) as f64;
            (angle(n) - angle(a) - part * (angle(b) - angle(a))).abs()
        };
        let far = off(k - 1, k, k + 1);
        let half = (0.5 * fps + 1e-6) as usize;
        let near: Vec<f64> = (k.saturating_sub(half).max(1)..=k + half)
            .filter(|m| m.abs_diff(k) > 1)
            .map(|m| off(m - 1, m, m + 1))
            .collect();
        let (beside, usual) = (off(k - 2, k - 1, k + 1).max(off(k - 1, k + 1, k + 2)), median(near));
        let edge = |a: f64, b: f64| (a - b).abs() < 0.05;
        if edge(far, 15.0) || edge(beside, far / 4.0) || edge(far, 6.0 * usual) || 3.0 * speed / fps > 170.0 {
            continue;
        }
        let must = far > 15.0 && beside < far / 4.0 && far > 6.0 * usual;
        let film = arm(fps, 60.0 / fps, 1.0, |i, _| angle(i));
        let found = go(Snap, &film).findings.iter().any(|f| (f.from - k as f64 / fps).abs() < 1e-6);
        assert_eq!(found, must, "fps {fps} speed {speed} spike {spike} far {far} beside {beside} usual {usual}");
        *if must { &mut yes } else { &mut no } += 1;
    }
    assert!(yes > 60 && no > 60, "{yes} {no}");
}

// ---------- human.joint ----------
#[test]
fn good_human_joint() {
    let mut w = Walker::new(20.0);
    assert_eq!(go(Bend, &w.film(2.0)).verdict, Verdict::Pass);
    // lying, upside down, small: only the angles count
    (w.turn, w.size) = (about([1.0, 0.4, 0.2], 130.0), 0.02);
    assert_eq!(go(Bend, &w.film(2.0)).verdict, Verdict::Pass);
    // a deep squat: the shin folds back until the heel is near the hip
    let squat = Walker::new(20.0).film_with(1.0, |mut p| {
        for b in [7, 14] {
            let hip = p[b];
            p[b + 1] = add(hip, [0.0, 0.05, 0.44]);
            p[b + 2] = add(p[b + 1], rotate(quat_axis([1.0, 0.0, 0.0], 0.55), [0.0, -0.05, -0.43]));
            p[b + 3] = add(p[b + 2], [0.0, -0.06, 0.14]);
        }
        p
    });
    assert_eq!(go(Bend, &squat).verdict, Verdict::Pass);
}
#[test]
fn one_witness_is_not_enough() {
    // the toes point back, as in a foot that tips over, but the knee has its hinge on the right side
    let tipped = Walker::new(20.0).film_with(2.0, |mut p| {
        for b in [10, 17] {
            p[b] = add(p[b - 1], [0.0, -0.06, -0.14]);
        }
        p
    });
    assert_eq!(go(Bend, &tipped).verdict, Verdict::Pass);
    // a leg that is turned round as a whole: the knee and the toes both look back
    let mut w = Walker::new(20.0);
    w.back = (0.0, 9.0);
    let turned = w.film_with(2.0, |mut p| {
        p[10] = add(p[9], [0.0, -0.06, -0.14]);
        p
    });
    assert_eq!(go(Bend, &turned).verdict, Verdict::Pass);
}
#[test]
fn bad_human_joint() {
    let mut w = Walker::new(20.0);
    w.back = (0.35, 0.61);
    let film = w.film(2.0);
    let r = go(Bend, &film);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Info, 1), "{r:?}");
    let f = &r.findings[0];
    assert!(
        f.seen[0].id == "joint:p/LeftLowerLeg" && (f.from - 0.35).abs() < 0.11 && (f.to - 0.65).abs() < 0.11,
        "{f:?}"
    );
    assert!((go(Bend, &shifted(&film, 4)).findings[0].from - f.from - 0.2).abs() < 1e-9);
    assert!((go(Bend, &rated(&film, 3)).findings[0].from - f.from).abs() < 1e-9);
    w.size = 40.0;
    assert_eq!(go(Bend, &w.film(2.0)).findings.len(), 1, "any size");
    // an elbow folded shut
    let shut = Walker::new(20.0).film_with(1.0, |mut p| {
        p[6] = add(p[5], [0.0, 0.25, 0.01]);
        p
    });
    let r = go(Bend, &shut);
    assert!(
        r.findings.len() == 1 && r.findings[0].message.contains("left elbow") && r.findings[0].measured > 170.0,
        "{r:?}"
    );
}
#[test]
fn prop_human_joint() {
    // a leg in a plane, by its angle: over 0 the shin goes back, under 0 it goes forward
    let mut r = Rng(89);
    let mut seen = [0; 3];
    for _ in 0..400 {
        let bent = r.range(-120.0, 178.0);
        if (bent - 165.0).abs() < 0.1 || (bent + 15.0).abs() < 0.1 {
            continue;
        }
        let (thigh, size) = (r.range(-60.0, 100.0), r.range(0.01, 30.0));
        let whole = quat_axis(r.point(1.0), r.range(0.0, 3.0));
        let film = Walker::new(20.0).film_with(0.5, |mut p| {
            let hip = p[7];
            let line = |degrees: f64, l: f64| rotate(quat_axis([1.0, 0.0, 0.0], degrees.to_radians()), [0.0, -l, 0.0]);
            p[8] = add(hip, line(-thigh, 0.44));
            p[9] = add(p[8], line(bent - thigh, 0.42));
            // the foot is square to the shin
            p[10] = add(p[9], rotate(quat_axis([1.0, 0.0, 0.0], (bent - thigh).to_radians()), [0.0, -0.03, 0.14]));
            p.into_iter().map(|v| rotate(whole, scale(v, size))).collect()
        });
        let found = go(Bend, &film);
        let left = found.findings.iter().filter(|f| f.seen[0].id == "joint:p/LeftLowerLeg").count();
        assert_eq!(left, usize::from(!(-15.0..=165.0).contains(&bent)), "bent {bent} thigh {thigh} {found:?}");
        seen[if bent < -15.0 {
            0
        } else if bent > 165.0 {
            2
        } else {
            1
        }] += 1;
    }
    assert!(seen.iter().all(|n| *n > 8), "{seen:?}");
}

// ---------- human.slide ----------
#[test]
fn good_human_slide() {
    for fps in [12.0, 20.0, 30.0, 60.0] {
        for speed in [0.4, 1.0] {
            let w = Walker { speed, ..Walker::new(fps) };
            let r = go(Slide, &w.film(3.0));
            assert_eq!(r.verdict, Verdict::Pass, "{fps} {speed} {r:?}");
        }
    }
    // both feet drift, but so slowly that a recording may do it
    let drift = Walker { speed: 0.0, skid: (0.0, 3.0, 0.08), ..Walker::new(30.0) };
    assert_eq!(go(Slide, &drift.film(3.0)).verdict, Verdict::Pass);
    // the left foot shuffles along the ground while the right one stands
    let shuffle = Walker { speed: 0.0, ..Walker::new(30.0) }.film_with(2.0, |mut p| {
        p[10][0] += 0.2;
        p[9][0] += 0.2;
        p
    });
    assert_eq!(go(Slide, &shuffle).verdict, Verdict::Pass);
}
#[test]
fn a_foot_may_turn_on_its_ball_and_a_cut_is_no_slide() {
    // it stands, and turns both heels out and in again
    let still = Walker { speed: 0.0, ..Walker::new(30.0) };
    let mut t: f64 = 0.0;
    let twist = still.film_with(2.0, |mut p| {
        t += 1.0 / 30.0;
        for b in [9, 16] {
            p[b][0] += 0.12 * (4.0 * t).sin();
        }
        p
    });
    assert_eq!(go(Slide, &twist).verdict, Verdict::Pass);
    // after a cut it walks on three metres further
    let mut n = 0;
    let mut cut = Walker::new(30.0).film_with(3.0, |mut p| {
        n += 1;
        p.iter_mut().for_each(|v| v[2] += if n > 45 { 3.0 } else { 0.0 });
        p
    });
    assert_eq!(go(Slide, &cut).verdict, Verdict::Unsure, "without the cut it seems to run");
    cut.header.cuts = vec![1.5];
    assert_eq!(go(Slide, &cut).verdict, Verdict::Pass);
    // and a slide that begins with the new shot is not hidden by the jump before it
    let mut n = 0;
    let mut late = Walker { skid: (1.5, 0.22, 1.0), ..Walker::new(30.0) }.film_with(3.0, |mut p| {
        n += 1;
        p.iter_mut().for_each(|v| v[2] += if n > 45 { 3.0 } else { 0.0 });
        p
    });
    late.header.cuts = vec![1.5];
    assert_eq!(go(Slide, &late).findings.len(), 1);
}
#[test]
fn bad_human_slide() {
    for fps in [15.0, 24.0, 60.0] {
        let w = Walker { skid: (1.2, 0.4, 0.8), ..Walker::new(fps) };
        let film = w.film(3.0);
        let r = go(Slide, &film);
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Info, 1), "{fps} {r:?}");
        let f = &r.findings[0];
        assert!(
            (f.from - 1.27).abs() < 0.1 && (f.to - 1.63).abs() < 0.1 && (f.measured - 0.32 / 0.88).abs() < 0.08,
            "{fps} {f:?}"
        );
        assert!((go(Slide, &shifted(&film, 5)).findings[0].from - f.from - 5.0 / fps).abs() < 1e-6);
        // a giant and a doll that walk in the same way for their size
        for size in [0.05, 30.0] {
            let other = go(Slide, &Walker { size, ..w.clone() }.film(3.0));
            assert!(other.findings.len() == 1 && (other.findings[0].measured - f.measured).abs() < 1e-6, "{size}");
        }
    }
}
#[test]
fn what_is_not_standing_or_walking_is_unsure() {
    let skid = Walker { skid: (1.2, 0.4, 0.8), ..Walker::new(30.0) };
    // it lies on its back
    let mut lying = Walker { turn: about([1.0, 0.0, 0.0], -90.0), ..skid.clone() }.film(3.0);
    lying.intent.humans[0].floor = Some(-1.0);
    let lies = go(Slide, &lying);
    assert!(
        lies.verdict == Verdict::Unsure && lies.findings.is_empty() && format!("{lies:?}").contains("lies"),
        "{lies:?}"
    );
    // it sits while it is pulled along
    let sits = go(
        Slide,
        &skid.film_with(3.0, |mut p| {
            for k in [0, 1, 3, 4, 5, 6, 7, 11, 12, 13, 14] {
                p[k][1] -= 0.45;
            }
            for hip in [7, 14] {
                p[hip + 1] = add(p[hip], [0.0, 0.05, 0.44]);
            }
            p
        }),
    );
    assert!(
        sits.verdict == Verdict::Unsure && sits.findings.is_empty() && format!("{sits:?}").contains("sits"),
        "{sits:?}"
    );
    // everything goes by at 3 m/s
    let runs = go(Slide, &Walker { skid: (0.0, 9.0, 3.0), ..skid.clone() }.film(3.0));
    assert!(
        runs.verdict == Verdict::Unsure && runs.findings.is_empty() && format!("{runs:?}").contains("runs"),
        "{runs:?}"
    );
    // the left foot comes down on a box: the ground is known only when it is said
    let mut on_box = skid.film_with(3.0, |mut p| {
        for k in [9, 10] {
            p[k][1] += 0.15;
        }
        p
    });
    assert_eq!(go(Slide, &on_box).verdict, Verdict::Unsure);
    on_box.intent.humans[0].floor = Some(0.0);
    let r = go(Slide, &on_box);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Info, 1), "{r:?}");
    let few = go(Slide, &Walker { fps: 5.0, ..skid }.film(3.0));
    assert_eq!(few.verdict, Verdict::Skip);
}
#[test]
fn prop_human_slide() {
    // the way is that of the skid, whatever the size, the direction and the rate
    let mut r = Rng(97);
    let (mut yes, mut no) = (0, 0);
    for _ in 0..120 {
        let fps = r.range(20.0, 60.0);
        let (time, fast) = (r.range(0.05, 0.6), r.range(0.0, 0.7));
        let w = Walker {
            size: r.range(0.1, 10.0),
            speed: r.range(0.2, 0.9),
            turn: about([0.0, 1.0, 0.0], r.range(0.0, 360.0)),
            skid: (r.range(0.8, 1.6), time, fast),
            ..Walker::new(fps)
        };
        let way = time * fast / 0.88;
        let found = !go(Slide, &w.film(3.0)).findings.is_empty();
        // near the limits the 0.1 s over which a speed is taken decides
        if way > 0.1 && time > 0.25 && fast / 0.88 > 0.25 {
            assert!(found, "way {way} time {time} fast {fast} fps {fps}");
            yes += 1;
        } else if way < 0.05 || fast / 0.88 < 0.14 {
            assert!(!found, "way {way} time {time} fast {fast} fps {fps}");
            no += 1;
        }
    }
    assert!(yes > 25 && no > 25, "{yes} {no}");
}

// ---------- rig.through ----------
/// Puts a solid box into a film: where it is and whether it is seen, by the time.
fn put(film: &mut Film, id: &str, half: V3, f: impl Fn(f64) -> Option<Mat4>) {
    film.nodes.insert(id.into(), solid_box(id, [scale(half, -1.0), half]));
    for s in &mut film.samples {
        let state = NodeState { visible: f(s.t).is_some(), ..placed(f(s.t).unwrap_or(IDENTITY)) };
        s.nodes.get_or_insert_with(Default::default).insert(id.into(), state);
    }
}
/// The walker goes along +z at 1 m/s; its left arm hangs at x 0.18 from 1.35 over 1.07 to 0.83.
const BOARD: V3 = [0.1, 0.02, 0.2];
#[test]
fn good_rig_through() {
    let w = Walker::new(20.0);
    // the ground under the feet, a board beside the arm, and one that the arm touches with its flesh
    let mut film = w.film(2.0);
    put(&mut film, "ground", [5.0, 0.1, 5.0], |_| Some(translation([0.0, -0.1, 0.0])));
    put(&mut film, "beside", BOARD, |t| Some(translation([0.32, 0.95, t])));
    put(&mut film, "grazed", [0.1, 0.2, 0.2], |_| Some(translation([0.27, 0.95, 1.0])));
    let r = go(Through, &film);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Pass, 0), "{r:?}");
    // a thing in the hand goes along, and a car is around the whole person
    let mut film = w.film(2.0);
    put(&mut film, "bag", [0.1; 3], |t| Some(translation([0.18, 0.83, t + 0.08])));
    put(&mut film, "car", [0.8, 1.0, 1.5], |t| Some(translation([0.0, 0.9, t])));
    let r = go(Through, &film);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Pass, 0), "{r:?}");
    // a bag that lay there is taken up at 1 s; after a cut it is held in another way
    let mut film = w.film(2.0);
    put(&mut film, "bag", [0.1; 3], |t| Some(translation([0.18, 0.83, if t < 1.0 { 9.0 } else { t + 0.08 }])));
    assert_eq!(go(Through, &film).findings.len(), 0);
    let mut film = w.film(2.0);
    put(&mut film, "bag", [0.1; 3], |t| Some(translation([0.18, 0.83, t + if t < 1.0 { 0.08 } else { 0.0 }])));
    film.header.cuts = vec![1.0];
    assert_eq!(go(Through, &film).findings.len(), 0);
    // the elbow turns in over the bag for one frame: it is carried all the same, as the time before and after shows
    let mut film = w.film_with(2.0, |mut p| {
        if (p[0][2] - 1.0).abs() < 0.01 {
            p[5][0] += 0.15;
        }
        p
    });
    put(&mut film, "bag", [0.05, 0.1, 0.1], |t| Some(translation([0.24, 0.83, t + 0.08])));
    assert_eq!(go(Through, &film).findings.len(), 0);
    // with the car alone nothing was judged
    let mut film = w.film(2.0);
    put(&mut film, "car", [0.8, 1.0, 1.5], |t| Some(translation([0.0, 0.9, t])));
    assert_eq!(go(Through, &film).verdict, Verdict::Skip);
    // they lean out of the car now and then
    let mut film = w.film(2.0);
    put(&mut film, "car", [0.8, 1.0, 1.5], |t| {
        Some(translation([if (10.0 * t) as i32 % 4 == 0 { 0.8 } else { 0.0 }, 0.9, t]))
    });
    assert_eq!(go(Through, &film).findings.len(), 0);
    // a hidden board is no board
    let mut film = w.film(2.0);
    put(&mut film, "board", BOARD, |_| None);
    assert_eq!(go(Through, &film).verdict, Verdict::Skip);
    // and neither is a thing that nobody marked solid
    let mut film = w.film(2.0);
    put(&mut film, "curtain", BOARD, |_| Some(translation([0.18, 0.95, 1.0])));
    film.nodes.get_mut("curtain").unwrap().solid = Solid::No;
    assert_eq!(go(Through, &film).verdict, Verdict::Skip);
    // without a solid, and with a rig that has no limbs by name
    let mut film = w.film(2.0);
    assert_eq!(go(Through, &film).verdict, Verdict::Skip);
    put(&mut film, "board", BOARD, |_| Some(translation([0.18, 0.95, 1.0])));
    for j in &mut film.rigs.get_mut("p").unwrap().joints {
        j.name = format!("bone {}", j.name.len());
    }
    assert_eq!(go(Through, &film).verdict, Verdict::Skip);
}
#[test]
fn bad_rig_through() {
    // a board stands across the way at the height of the left forearm; the line is in it for 0.4 m
    let mut film = Walker::new(20.0).film(2.0);
    put(&mut film, "board", BOARD, |_| Some(translation([0.18, 0.95, 1.05])));
    let r = go(Through, &film);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Info, 1), "{r:?}");
    let f = &r.findings[0];
    assert!((f.from - 0.85).abs() < 0.051 && (f.to - 1.25).abs() < 0.051, "{f:?}");
    assert!(f.message.contains("the left forearm of p lies in \"board\""), "{f:?}");
    assert_eq!((f.seen[0].id.as_str(), f.seen[1].id.as_str()), ("joint:p/LeftLowerArm", "node:board"));
    // nobody has to say that it is a person
    film.intent.humans.clear();
    assert_eq!(go(Through, &film).findings.len(), 1);
    // later by three frames, and out of reach when more is allowed
    assert!((go(Through, &shifted(&film, 3)).findings[0].from - f.from - 0.15).abs() < 1e-9);
    assert_eq!(with(Through, &film, "[check.\"rig.through\"]\ndeep = 0.9\n").verdict, Verdict::Pass);
    // told in metres, and a cut parts it in two
    assert!(f.message.contains("0.100 m") && (f.measured - 0.1 / len([0.0, 0.24, 0.06])).abs() < 1e-9, "{f:?}");
    film.header.metres_per_unit = 0.01;
    film.header.cuts = vec![1.0];
    let r = go(Through, &film);
    assert!(r.findings.len() == 2 && r.findings[0].message.contains("0.001 m"), "{r:?}");
    // a thing that goes along, but not with an end of the arm, is not carried
    let mut film = Walker::new(20.0).film(2.0);
    put(&mut film, "saw", BOARD, |t| Some(translation([0.18, 0.95, t + 0.1 * (9.0 * t).sin()])));
    assert!(!go(Through, &film).findings.is_empty());
}
/// Random boxes and arms, of any size, turned as one. The slow way tries 1000 directions over the sphere and walks
/// downhill from the best ones to the direction of least overlap.
#[test]
fn prop_rig_through() {
    let (mut r, mut bad, mut good, mut left_out) = (Rng(101), 0, 0, 0);
    let ball: Vec<V3> = (0..1000)
        .map(|k| {
            let z = 1.0 - (2 * k + 1) as f64 / 1000.0;
            let (s, c) = (k as f64 * 2.399963229728653).sin_cos();
            let w = (1.0 - z * z).sqrt();
            [w * c, w * s, z]
        })
        .collect();
    for round in 0..400 {
        let size = r.range(-3.0, 3.0).exp();
        let half = [r.range(0.02, 0.6), r.range(0.02, 0.6), r.range(0.02, 0.6)].map(|h| h * size);
        let pose = turned(&mut r, 0.3 * size).matrix();
        let (p, q) = (r.point(0.5 * size), r.point(0.5 * size));
        let long = len(sub(q, p));
        let block = math::corners(&pose, &[scale(half, -1.0), half]);
        let deep = |n: V3| {
            let top = block.iter().map(|c| dot(*c, n)).fold(f64::MIN, f64::max);
            top - dot(p, n).min(dot(q, n))
        };
        let mut starts: Vec<(f64, V3)> = ball.iter().map(|n| (deep(*n), *n)).collect();
        starts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut truth = f64::MAX;
        for (mut d, mut n) in starts.into_iter().take(30) {
            let mut step = 0.08;
            while step > 1e-7 {
                let near = (0..12).map(|_| unit(add(n, scale(r.point(1.0), step))).unwrap());
                let best = near.map(|m| (deep(m), m)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                if best.0 < d {
                    (d, n) = best
                } else {
                    step *= 0.6
                }
            }
            truth = truth.min(d);
        }
        let share = truth / long;
        // only the left forearm is in the film: all else has names that say nothing
        let mut film = Walker::new(10.0).film(1.0);
        for (k, j) in film.rigs.get_mut("p").unwrap().joints.iter_mut().enumerate() {
            if k != 5 && k != 6 {
                j.name = format!("x{k}");
            }
        }
        for s in &mut film.samples {
            let pose = s.rigs.as_mut().unwrap().get_mut("p").unwrap();
            pose[5] = translation(p);
            pose[6] = translation(q);
        }
        put(&mut film, "thing", half, |_| Some(pose));
        // when the box holds both ends, which are all the joints that are known, it is around them
        let back = math::inverse(&pose).unwrap();
        let inside = |v: V3| (0..3).all(|k| math::point(&back, v)[k].abs() <= half[k]);
        let around = inside(p) && inside(q);
        if (share - 0.1).abs() < 1e-3 {
            left_out += 1;
            continue;
        }
        let got = go(Through, &film);
        let want = share > 0.1 && !around;
        assert_eq!(!got.findings.is_empty(), want, "round {round}: {share} {around} {got:?}");
        if want {
            let told = got.findings[0].measured;
            assert!(told <= share + 1e-9 && share - told < 2e-3, "round {round}: {told} {share}");
            bad += 1
        } else {
            good += 1
        }
    }
    println!("rig.through: {bad} through, {good} not, {left_out} left out near the limit");
    assert!(bad > 60 && good > 100 && left_out < 15, "{bad} {good} {left_out}");
}
