use super::*;
use crate::scene::*;
use film_core::{math, model::*, testkit::*};

// ---------- texture.missing and light.none ----------
/// Two boxes; the second is drawn from 0.5 s on.
fn lit(change: impl Fn(&mut Make)) -> Film {
    let sun =
        Light { id: "sun".into(), kind: LightKind::Directional, intensity: 2.0, color: None, world: None, range: None };
    let mut m = Make::frames([100.0, 100.0], 10.0, 1.0, |_, t| Sample {
        nodes: Some(
            [
                ("a".to_string(), at_place(0.0, 0.0, 0.0)),
                ("b".to_string(), NodeState { visible: t > 0.45, ..at_place(2.0, 0.0, 0.0) }),
            ]
            .into(),
        ),
        lights: Some(vec![sun.clone()]),
        ..at(t)
    });
    body(&mut m, "a", half(0.5));
    body(&mut m, "b", half(0.5));
    change(&mut m);
    m.build()
}
fn material(m: &mut Make, id: &str, f: impl Fn(&mut Material)) {
    for l in &mut m.defs {
        match l {
            Line::Material(x) if x.id == id => f(x),
            _ => {}
        }
    }
}
fn texture(loaded: bool) -> Texture {
    Texture { slot: "map".into(), name: "wood.png".into(), loaded }
}
#[test]
fn good_texture_missing() {
    assert_eq!(go(Textures, &lit(|m| material(m, "a", |x| x.textures = vec![texture(true)]))).verdict, Verdict::Pass);
    assert_eq!(go(Textures, &lit(|_| {})).verdict, Verdict::Skip, "no texture");
}
#[test]
fn bad_texture_missing() {
    let film = lit(|m| material(m, "b", |x| x.textures = vec![texture(true), texture(false)]));
    let r = go(Textures, &film);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
    assert!(r.findings[0].from == 0.5 && r.findings[0].to == 1.0 && r.findings[0].basis == Basis::Record);
    assert!((go(Textures, &shifted(&film, 2)).findings[0].from - 0.7).abs() < 1e-9);
}
#[test]
fn good_light_none() {
    assert_eq!(go(Dark, &lit(|_| {})).verdict, Verdict::Pass);
    let dark = |m: &mut Make| m.samples.iter_mut().for_each(|s| s.lights = Some(vec![]));
    assert_eq!(
        go(Dark, &lit(|m| (dark(m), material(m, "a", |x| x.emissive = true)).0)).verdict,
        Verdict::Pass,
        "it glows"
    );
    let basic = lit(|m| {
        dark(m);
        material(m, "a", |x| x.lit = false);
        material(m, "b", |x| x.lit = false);
    });
    assert_eq!(go(Dark, &basic).verdict, Verdict::Skip, "nothing needs light");
}
#[test]
fn good_light_of_its_own() {
    // no light is recorded at all, and both things need light
    let dark = |f: &dyn Fn(&mut Material)| {
        lit(|m| {
            m.samples.iter_mut().for_each(|s| s.lights = Some(vec![]));
            material(m, "a", f);
            material(m, "b", f);
        })
    };
    let verdict = |f: &dyn Fn(&mut Material)| go(Dark, &dark(f)).verdict;
    assert_eq!(verdict(&|_| {}), Verdict::Fail);
    assert_eq!(verdict(&|m| m.own_light = true), Verdict::Skip, "a baked light map, or an environment map of its own");
    assert_eq!(verdict(&|m| m.transparent = true), Verdict::Unsure, "glass shows what is behind it");
    assert_eq!(verdict(&|m| m.inexact = true), Verdict::Unsure, "a shader of its own may glow");
    // one of them has its own light, and the other one is black
    let r = go(
        Dark,
        &lit(|m| {
            m.samples.iter_mut().for_each(|s| s.lights = Some(vec![]));
            material(m, "a", |x| x.own_light = true);
        }),
    );
    assert_eq!((r.verdict, r.findings[0].seen[0].id.as_str()), (Verdict::Fail, "node:b"));
}
#[test]
fn good_scene_that_starts_dark() {
    // the lamp comes on at 0.5 s; the film goes on to 3 s
    let film = |on: f64, intent: Intent| {
        let sun = |t: f64| Light {
            id: "sun".into(),
            kind: LightKind::Directional,
            intensity: if t < on { 0.0 } else { t - on + 0.1 },
            color: None,
            world: None,
            range: None,
        };
        let mut m = Make::frames([100.0, 100.0], 10.0, 3.0, |_, t| Sample {
            nodes: Some([("a".to_string(), at_place(0.0, 0.0, 0.0))].into()),
            lights: Some(vec![sun(t)]),
            ..at(t)
        });
        body(&mut m, "a", half(0.5));
        m.def(Line::Intent(intent));
        m.build()
    };
    assert_eq!(go(Dark, &film(0.5, Intent::default())).verdict, Verdict::Pass);
    let long = go(Dark, &film(1.5, Intent::default()));
    assert_eq!((long.verdict, long.findings[0].to), (Verdict::Info, 1.5), "a lamp that is switched on");
    assert!(long.findings[0].message.contains("until a light comes on at 1.500 s"), "{long:?}");
    assert_eq!(go(Dark, &film(9.0, Intent::default())).verdict, Verdict::Fail, "it never comes on");
    let meant = Intent { dark: vec![film_core::model::Dark { from: None, to: Some(1.5) }], ..Default::default() };
    assert_eq!(go(Dark, &film(1.5, meant.clone())).verdict, Verdict::Pass, "declared");
    assert_eq!(go(Dark, &film(2.8, meant)).verdict, Verdict::Info, "1.3 s more than declared");
}
#[test]
fn bad_light_none() {
    // the only lamp goes out at 0.3 s
    let film = lit(|m| {
        for s in &mut m.samples[3..] {
            s.lights.as_mut().unwrap()[0].intensity = 0.0
        }
    });
    let short = "[check.\"light.none\"]\nhold = 0.7";
    let r = with(Dark, &film, short);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
    assert!((r.findings[0].from - 0.3).abs() < 1e-9 && r.findings[0].to == 1.0);
    assert!((with(Dark, &shifted(&film, 2), short).findings[0].from - 0.5).abs() < 1e-9);
    assert_eq!(go(Dark, &film).verdict, Verdict::Pass, "0.7 s is a fade by default");
    let black = lit(|m| m.samples.iter_mut().for_each(|s| s.lights.as_mut().unwrap()[0].color = Some([0.0; 3])));
    assert_eq!(go(Dark, &black).verdict, Verdict::Fail, "black light is no light");
}
/// Random scenes of facts. The slow way asks for each sample and each node, and keeps the list of bad samples.
fn facts(
    seed: u64,
    judge: impl Fn(&Film) -> (Verdict, Vec<Finding>),
    bad_at: impl Fn(&Film, usize) -> bool,
) -> (usize, usize) {
    let (mut r, mut bad, mut good) = (Rng(seed), 0, 0);
    for _ in 0..1500 {
        let dice: Vec<bool> = (0..80).map(|_| r.below(4) == 0).collect();
        let film = lit(|m| {
            for (k, id) in ["a", "b"].iter().enumerate() {
                material(m, id, |x| {
                    x.textures = vec![texture(!dice[k]), texture(!dice[2 + k])];
                    x.lit = !dice[4 + k];
                    x.emissive = dice[6 + k] && dice[8 + k];
                });
            }
            for (i, s) in m.samples.iter_mut().enumerate() {
                s.lights.as_mut().unwrap()[0].intensity = if dice[10 + i / 3] { 0.0 } else { 1.0 };
                let nodes = s.nodes.as_mut().unwrap();
                nodes.get_mut("a").unwrap().visible = !dice[20 + i];
                nodes.get_mut("b").unwrap().visible = dice[30 + i] || dice[40 + i];
                nodes.get_mut("b").unwrap().opacity = if dice[50 + i] { 0.0 } else { 1.0 };
            }
        });
        let want: Vec<usize> = (0..10).filter(|i| bad_at(&film, *i)).collect();
        let (verdict, found) = judge(&film);
        assert_eq!(verdict == Verdict::Fail, !want.is_empty(), "{want:?} {found:?}");
        // the middle of a frame is in a finding when the frame is bad
        for i in 0..10 {
            let t = (i as f64 + 0.5) / 10.0;
            assert_eq!(want.contains(&i), found.iter().any(|f| f.from < t && t < f.to), "frame {i} {found:?}");
        }
        if want.is_empty() {
            good += 1
        } else {
            bad += 1
        }
    }
    (bad, good)
}
fn drawn(f: &Film, i: usize, id: &str) -> bool {
    let n = &f.samples[i].nodes.as_ref().unwrap()[id];
    n.visible && n.opacity > 0.0
}
#[test]
fn prop_texture_missing() {
    let judge = |f: &Film| {
        let r = go(Textures, f);
        (r.verdict, r.findings)
    };
    let (bad, good) = facts(81, judge, |f, i| {
        ["a", "b"].iter().any(|id| drawn(f, i, id) && f.materials[*id].textures.iter().any(|t| !t.loaded))
    });
    println!("texture.missing: {bad} films with a missing texture, {good} without, none left out");
    assert!(bad > 300 && good > 300);
}
#[test]
fn prop_light_none() {
    // a hold of two frames and a half: three dark frames in a row are a fault, or all frames in which light is needed
    let judge = |f: &Film| {
        let r = with(Dark, f, "[check.\"light.none\"]\nhold = 0.25");
        (r.verdict, r.findings.into_iter().filter(|f| f.level == film_core::contract::Level::Fail).collect())
    };
    let needs = |f: &Film, i: usize| ["a", "b"].iter().any(|id| drawn(f, i, id) && f.materials[*id].lit);
    let black = |f: &Film, i: usize| {
        let glow = ["a", "b"].iter().any(|id| drawn(f, i, id) && f.materials[*id].emissive);
        needs(f, i) && !glow && f.samples[i].lights.as_ref().unwrap()[0].intensity == 0.0
    };
    // a lit thing that glows is not in need, but something else may be
    let asks = |f: &Film, i: usize| {
        ["a", "b"].iter().any(|id| drawn(f, i, id) && f.materials[*id].lit && !f.materials[*id].emissive)
    };
    let (bad, good) = facts(82, judge, |f, i| {
        let all = (0..10).all(|k| !asks(f, k) || black(f, k));
        let triple = (i.saturating_sub(2)..=i).any(|s| s + 2 < 10 && (s..s + 3).all(|k| black(f, k)));
        // before the first light it is a dark start
        let dawn = (0..10).find(|k| asks(f, *k) && !black(f, *k));
        let triple = triple && dawn.is_some_and(|d| d < i);
        black(f, i) && (all || triple)
    });
    println!("light.none: {bad} films with darkness, {good} without, none left out");
    assert!(bad > 200 && good > 100);
}

// ---------- depth.fight ----------
/// A card that faces the camera (+z), 2 a wide, with its own material.
fn card(m: &mut Make, id: &str, a: f64) {
    let positions = vec![[-a, -a, 0.0], [a, -a, 0.0], [a, a, 0.0], [-a, a, 0.0]];
    m.def(Line::Mesh(Mesh { id: id.into(), positions, triangles: vec![[0, 1, 2], [0, 2, 3]], error: 0.0, ext: None }));
    m.def(Line::Material(paint(id)));
    m.def(Line::Node(NodeDef { mesh: Some(id.into()), material: Some(id.into()), ..node(id) }));
}
/// A wall and a poster gap before it, seen from 10 m; near is 0.1 and far is 100.
fn poster(gap: impl Fn(f64) -> f64, change: impl Fn(&mut Make)) -> Film {
    let mut m = Make::frames([1000.0, 1000.0], 10.0, 1.0, |_, t| Sample {
        camera: Some(camera([0.0, 0.0, 10.0], [0.0; 3], 60.0, 1.0)),
        nodes: Some(
            [("poster".to_string(), at_place(0.0, 0.0, gap(t))), ("wall".to_string(), at_place(0.0, 0.0, 0.0))].into(),
        ),
        ..at(t)
    });
    m.header.depth_bits = Some(16);
    card(&mut m, "wall", 3.0);
    card(&mut m, "poster", 1.0);
    change(&mut m);
    m.build()
}
/// z^2 (far - near) / (near far 2^bits) at 10 m with 16 bits: 1.52 cm
const STEP: f64 = 100.0 * 99.9 / (0.1 * 100.0 * 65535.0);

#[test]
fn good_depth_fight() {
    let r = go(Fight, &poster(|_| STEP * 0.52, |_| {}));
    assert_eq!(r.verdict, Verdict::Pass, "{r:?}");
    let offset = |m: &mut Make| material(m, "poster", |x| x.depth_offset = true);
    assert_eq!(go(Fight, &poster(|_| 0.0, offset)).verdict, Verdict::Skip);
    assert_eq!(go(Fight, &poster(|_| 0.0, |m| m.header.depth_bits = None)).verdict, Verdict::Skip);
    // a poster without a depth test is painted over the wall, whatever its depth
    let on_top = |m: &mut Make| material(m, "poster", |x| (x.depth_test, x.depth_write) = (false, false));
    assert_eq!(go(Fight, &poster(|_| 0.0, on_top)).verdict, Verdict::Skip);
    // the order of drawing decides, and the film does not tell it
    for of in ["wall", "poster"] {
        let r = go(Fight, &poster(|_| 0.0, |m| material(m, of, |x| x.depth_write = false)));
        assert_eq!(r.verdict, Verdict::Unsure, "{r:?}");
        assert!(r.unsure[0].contains("writes no depth"), "{:?}", r.unsure);
        assert_eq!(go(Fight, &poster(|_| 0.0, |m| material(m, of, |x| x.holes = true))).verdict, Verdict::Unsure);
    }
    // a sheet behind both, drawn over them without a depth test, may cover the place
    let sheet = |m: &mut Make| {
        card(m, "sheet", 5.0);
        material(m, "sheet", |x| (x.depth_test, x.depth_write) = (false, false));
        for s in &mut m.samples {
            s.nodes.as_mut().unwrap().insert("sheet".into(), at_place(0.0, 0.0, -1.0));
        }
    };
    assert_eq!(go(Fight, &poster(|_| 0.0, sheet)).verdict, Verdict::Unsure);
    // a shutter before both
    let shut = |m: &mut Make| {
        card(m, "shutter", 3.0);
        for s in &mut m.samples {
            s.nodes.as_mut().unwrap().insert("shutter".into(), at_place(0.0, 0.0, 1.0));
        }
    };
    assert_eq!(go(Fight, &poster(|_| 0.0, shut)).verdict, Verdict::Pass, "nobody sees it");
}
#[test]
fn two_walls_that_look_the_same_do_not_show_a_fight() {
    let same = |m: &mut Make| material(m, "poster", |x| x.color = paint("wall").color);
    let r = go(Fight, &poster(|_| 0.0, same));
    assert_eq!(r.verdict, Verdict::Unsure, "{r:?}");
    assert!(r.unsure[0].contains("look the same"), "{:?}", r.unsure);
}
#[test]
fn bad_depth_fight() {
    // the poster sinks to the wall by a tenth of a step a frame, and is within half a step from 0.6 s on
    let film = poster(|t| STEP * (1.05 - t), |_| {});
    let r = go(Fight, &film);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
    let f = &r.findings[0];
    // 2 m at 10 m in a picture that is 11.547 m high there
    let side = 2.0 / (20.0 * 30f64.to_radians().tan()) * 1000.0;
    assert!((f.from - 0.6).abs() < 1e-9 && f.to == 1.0, "{f:?}");
    assert!(f.measured < side * side && f.measured > 0.96 * side * side, "{f:?} {}", side * side);
    assert!((go(Fight, &shifted(&film, 2)).findings[0].from - 0.8).abs() < 1e-9);
}
/// Two cards that lean a little, and sometimes a box before them. The slow way shoots a ray through each pixel of a
/// small picture, and compares the two distances along the axis with the size of a depth step there.
#[test]
fn prop_depth_fight() {
    let (mut r, mut bad, mut good, mut left_out, mut unsure) = (Rng(83), 0, 0, 0, 0);
    for round in 0..500 {
        let size = 200.0;
        let lean = |r: &mut Rng, z: f64| {
            let axis = [r.range(-1.0, 1.0), r.range(-1.0, 1.0), 0.0];
            let q = math::quat_axis(axis, r.range(0.0, 0.004));
            math::Pose { t: [r.range(-0.5, 0.5), r.range(-0.5, 0.5), z], q, s: [1.0; 3] }.matrix()
        };
        let far_off = r.below(2) == 0;
        let (a, b) = (lean(&mut r, 0.0), lean(&mut r, 0.0));
        let b = if far_off { math::mul(&math::translation([0.0, 0.0, r.range(-0.03, 0.03)]), &b) } else { b };
        let shade = (r.below(3) == 0)
            .then(|| (at_place(r.range(-1.5, 1.5), r.range(-1.5, 1.5), 2.0).world, half(r.range(0.2, 1.4))));
        let eye = [r.range(-2.0, 2.0), r.range(-2.0, 2.0), 10.0];
        let view = axes(eye, [0.0; 3], 40.0, 1.0);
        let mut m = Make::frames([size, size], 10.0, 0.1, |_, t| {
            let mut nodes: BTreeMap<String, NodeState> =
                [("a".to_string(), placed(a)), ("b".to_string(), placed(b))].into();
            if let Some(s) = &shade {
                nodes.insert("shade".into(), placed(s.0));
            }
            Sample { camera: Some(camera(eye, [0.0; 3], 40.0, 1.0)), nodes: Some(nodes), ..at(t) }
        });
        m.header.depth_bits = Some(16);
        card(&mut m, "a", 1.5);
        card(&mut m, "b", 1.2);
        if let Some(s) = &shade {
            body(&mut m, "shade", s.1);
        }
        // distance along the axis to a card
        let reach = |w: &Mat4, k: f64, ray: V3| {
            let (n, o) = (math::column(w, 2), math::origin(w));
            let d = math::dot(math::sub(o, eye), n) / math::dot(ray, n);
            let p = math::sub(math::add(eye, math::scale(ray, d)), o);
            let on = math::dot(p, math::column(w, 0)).abs() <= k && math::dot(p, math::column(w, 1)).abs() <= k;
            on.then_some(d)
        };
        let mut count = 0;
        for i in 0..200 {
            for j in 0..200 {
                let ray = view.ray((i as f64 + 0.5) / 100.0 - 1.0, (j as f64 + 0.5) / 100.0 - 1.0);
                let (Some(p), Some(q)) = (reach(&a, 1.5, ray), reach(&b, 1.2, ray)) else { continue };
                let step = p * q * 99.9 / (0.1 * 100.0 * 65535.0);
                let hidden = shade.as_ref().is_some_and(|s| enter(eye, ray, &s.0, &s.1).is_some());
                count += ((p - q).abs() < 0.5 * step && !hidden) as usize;
            }
        }
        let got = go(Fight, &m.build());
        match got.verdict {
            Verdict::Unsure if shade.is_some() => unsure += 1,
            Verdict::Fail => {
                // the check promises a number that is not over the count of pixels
                let told = got.findings[0].measured;
                assert!(told <= count as f64, "round {round}: {told} {count}");
                bad += 1
            }
            // a band thinner than a pixel and a half is passed over, and it can be 200 pixels long
            _ if count > 0 && count < 300 => left_out += 1,
            v => {
                assert!(v == Verdict::Pass && count == 0, "round {round}: {count} {got:?}");
                good += 1
            }
        }
    }
    println!(
        "depth.fight: {bad} fight, {good} do not, {left_out} left out as thin bands, {unsure} unsure behind a box"
    );
    assert!(bad > 80 && good > 80 && left_out < 60 && unsure < 60, "{bad} {good} {left_out} {unsure}");
}

/// The plane between two things against the slow way: every pair of their faces is cut out on the screen and its gap in depth
/// is found at the corners.
#[test]
fn prop_a_plane_between_two_things_keeps_their_depths_apart() {
    let (mut r, mut parted, mut near) = (Rng(91), 0, 0);
    for round in 0..1500 {
        let from = [r.range(-3.0, 3.0), r.range(0.3, 4.0), 7.0];
        let mut m = Make::frames([800.0, 600.0], 10.0, 0.1, |_, t| Sample {
            camera: Some(camera(from, r.point(1.0), 50.0, 4.0 / 3.0)),
            nodes: Some(Default::default()),
            ..at(t)
        });
        if round % 4 == 0 {
            // a parallel view
            let c = m.samples[0].camera.as_mut().unwrap();
            c.proj = [0.25, 0.0, 0.0, 0.0, 0.0, 0.3, 0.0, 0.0, 0.0, 0.0, -0.02, 0.0, 0.0, 0.0, -1.0, 1.0];
        }
        // a floor that reaches behind the camera, or a box; and a box that often stands close to it
        let floor = r.below(2) == 0;
        let (one, two) = (if floor { [[-20.0, -0.1, -20.0], [20.0, 0.0, 20.0]] } else { half(0.6) }, half(0.5));
        let mut p = turned(&mut r, 1.2);
        if floor && r.below(2) == 0 {
            p = math::Pose {
                t: [p.t[0], 0.5 + 10f64.powf(r.range(-6.0, 0.0)), p.t[2]],
                q: [0.0, 0.0, 0.0, 1.0],
                s: [1.0; 3],
            };
        }
        for (id, b, w) in [("a", one, math::IDENTITY), ("b", two, p.matrix())] {
            body(&mut m, id, b);
            m.samples[0].nodes.as_mut().unwrap().insert(id.into(), placed(w));
        }
        let film = m.build();
        let eye = Eye::new(&film, 0).unwrap();
        let list = parts(&film, 0, &["a", "b"]);
        let limit = 10f64.powf(r.range(-8.0, -1.0));
        let (ca, cb) = (list[0].corners().unwrap(), list[1].corners().unwrap());
        if !Apart::new(&eye).unwrap().by(&ca, &cb, limit) {
            near += 1;
            continue;
        }
        parted += 1;
        let welds = Welds::default();
        let (a, b) = (list[0].shape(&eye, &welds).unwrap(), list[1].shape(&eye, &welds).unwrap());
        for f in a.faces() {
            for g in b.faces().filter(|g| g.plane()[0].is_finite() && f.plane()[0].is_finite()) {
                let frame = vec![[0.0, 0.0], [800.0, 0.0], [800.0, 600.0], [0.0, 600.0]];
                let common = inside(inside(frame, &f, 0.0), &g, 0.0);
                let gap = |q: &[f64; 2]| f.at(q[0], q[1]) - g.at(q[0], q[1]);
                let side = common.first().map_or(0.0, |q| gap(q).signum());
                for q in &common {
                    assert!(gap(q) * side > limit * (1.0 - 1e-6), "round {round}: {} within {limit}", gap(q));
                }
            }
        }
    }
    println!("a plane between: {parted} pairs apart, {near} not");
    assert!(parted > 250 && near > 250);
}
