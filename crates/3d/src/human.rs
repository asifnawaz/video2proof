//! Checks on people: rig.snap for any rig, rig.through for any rig with arms or legs, and human.joint and human.slide for a rig that is declared human.
//! Only the places of the joints are read for a person, not the axes of its bones, so any rig will do. Lengths are shares of
//! the leg, from the hip over the knee to the ankle, and times are in seconds.
use crate::geom::{report, times, Hit};
use film_core::{
    contract::*,
    film::Film,
    math::{self, dot, len, quat_axis, quat_inv, quat_mul, scale, sub, unit, Quat},
    model::{Human, Mat4, Rig, Solid, V3},
};

/// The checks of this file.
pub fn checks() -> Vec<Box<dyn Check>> {
    vec![Box::new(Snap), Box::new(Bend), Box::new(Slide), Box::new(Through)]
}
const DEG: f64 = 180.0 / std::f64::consts::PI;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    if v.is_empty() {
        0.0
    } else {
        (v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.0
    }
}
/// The samples as far as half seconds away from sample i on each side, in one shot. None at the end of a shot, or when the
/// samples lie too far apart to have one on each side.
fn around(film: &Film, i: usize, half: f64) -> Option<(usize, usize)> {
    let t = |k: usize| film.samples[k].t;
    let (mut a, mut b) = (i, i);
    while a > 0 && t(i) - t(a - 1) <= half + 1e-6 && !film.cut_after(a - 1) {
        a -= 1;
    }
    while b + 1 < film.samples.len() && t(b + 1) - t(i) <= half + 1e-6 && !film.cut_after(b) {
        b += 1;
    }
    (a < i && b > i).then_some((a, b))
}

// ---------------------------------------------------------------- rig.snap
static SNAP: Law = Law {
    id: "rig.snap",
    title: "No joint snaps away and back",
    law: "In no single pose does a joint turn, against its parent, over jump degrees away from the way between the pose before and the pose after, when without this one pose the movement is even to a quarter of that, and it is over over times what this joint does in the half second around.",
    grade: Level::Info,
    needs: &[Need::Rigs],
    params: &[
        Param { name: "jump", default: 15.0, unit: "degrees", source: "a turn that is seen even when it lasts for one picture (choice)" },
        Param { name: "over", default: 6.0, unit: "times", source: "a hand that shakes or a leg that runs does this again and again (choice)" },
    ],
    proof: "The turn of a joint against its parent is one matrix by another. The middle of the shortest way between the pose \
        before and the pose after is where the joint would be if it went on evenly, and the angle to it is measured. The same \
        is then measured for the two poses beside it as if this one were not there. After a wrong key is taken out the rest \
        is even, however fast the joint turns; a quick blow or a jump to a new pose is not. A pose \
        that is recorded again is one pose, so the frame rate of the film does not matter.",
    limits: "INFO only: a hit or a machine can do this. Poses further than 0.07 s apart are not judged, so 24 pictures a second drawn on twos are SKIP. A joint that jumps and \
        stays is not seen, since that may be a new pose, and neither is one that stays away for two poses or more.",
    fix: "look for a wrong key, a flip of the solver at a straight joint, or two angles that are the same turn",
};
/// The turn of a joint. Unlike Pose::split it bears columns that are off square by up to 0.01, since a skeleton that was made in
/// centimetres has a scale of 0.01, and is often written with six decimals: that is far below what is judged here.
fn turn_of(m: &Mat4) -> Option<Quat> {
    let [x, y, z] = [0, 1, 2].map(|c| math::unit(math::column(m, c)));
    let (x, y, z) = (x?, y?, z?);
    if dot(x, y).abs().max(dot(y, z).abs()).max(dot(z, x).abs()) > 0.01 {
        return None;
    }
    let y = unit(sub(y, scale(x, dot(x, y))))?;
    let front = math::cross(x, y);
    // a mirrored joint keeps its mirror, so its turn is that of the other two columns
    Some(math::quat_from(x, y, front))
}
struct Snap;
impl Check for Snap {
    fn law(&self) -> &'static Law {
        &SNAP
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let (jump, over) = (cx.param(&SNAP, "jump"), cx.param(&SNAP, "over"));
        for (id, rig) in &film.rigs {
            let world = |i: usize| film.samples[i].rigs.as_ref().and_then(|r| r.get(id));
            // the samples that show a new pose; a cut or a sample without the rig begins a new list
            let mut shots: Vec<Vec<usize>> = Vec::new();
            for i in 0..film.samples.len() {
                let Some(now) = world(i) else { continue };
                match i.checked_sub(1).filter(|p| !film.cut_after(*p)).and_then(world) {
                    Some(last) if last == now => {}
                    Some(_) => shots.last_mut().expect("a shot").push(i),
                    None => shots.push(vec![i]),
                }
            }
            let t = |i: usize| film.samples[i].t;
            let mut unread = Vec::new();
            for (k, j) in rig.joints.iter().enumerate() {
                let (mut hits, mut asked) = (Vec::new(), false);
                let read = |i: usize| {
                    world(i)
                        .is_some_and(|w| turn_of(&w[k]).is_some() && j.parent.is_none_or(|p| turn_of(&w[p]).is_some()))
                };
                if shots.iter().flatten().any(|i| !read(*i)) {
                    unread.push(j.name.as_str());
                }
                for shot in &shots {
                    let turn: Vec<Option<Quat>> = shot
                        .iter()
                        .map(|i| {
                            let w = world(*i)?;
                            let own = turn_of(&w[k])?;
                            Some(match j.parent {
                                Some(p) => quat_mul(quat_inv(turn_of(&w[p])?), own),
                                None => own,
                            })
                        })
                        .collect();
                    let close = |a: usize, b: usize| t(shot[b]) - t(shot[a]) <= 0.07 + 1e-6;
                    // how far pose n is from the even way between poses a and b, in degrees
                    let middle = |a: usize, n: usize, b: usize| {
                        if !close(a, a + 1) || !close(b - 1, b) || !close(b - 2, b - 1) {
                            return None;
                        }
                        let u = math::turn(turn[a]?, turn[b]?);
                        let part = (t(shot[n]) - t(shot[a])) / (t(shot[b]) - t(shot[a]));
                        let mid = quat_mul(turn[a]?, quat_axis(u.0, u.1 * part));
                        Some(math::turn(mid, turn[n]?).1 * DEG)
                    };
                    let off: Vec<Option<f64>> = (0..shot.len())
                        .map(|n| if n > 0 && n + 1 < shot.len() { middle(n - 1, n, n + 1) } else { None })
                        .collect();
                    for n in 2..shot.len().saturating_sub(2) {
                        let Some(far) = off[n] else { continue };
                        // the poses beside it, as if this one were not there: do they lie on an even way?
                        let (Some(before), Some(after)) = (middle(n - 2, n - 1, n + 1), middle(n - 1, n + 1, n + 2))
                        else {
                            continue;
                        };
                        asked = true;
                        if far <= jump || before >= far / 4.0 || after >= far / 4.0 {
                            continue;
                        }
                        let beside = (0..shot.len())
                            .filter(|m| m.abs_diff(n) > 1 && (t(shot[*m]) - t(shot[n])).abs() <= 0.5 + 1e-6);
                        let usual = median(beside.filter_map(|m| off[m]).collect());
                        if far <= over * usual {
                            continue;
                        }
                        let message = format!(
                            "\"{}\" of {id} turns {far:.0} degrees away for one pose and comes back, where {usual:.1} are usual",
                            j.name
                        );
                        let i = shot[n];
                        hits.push(Hit {
                            i,
                            measured: far,
                            limit: jump,
                            unit: "degrees",
                            bound: 1e-6,
                            bbox: None,
                            message,
                        });
                    }
                }
                if asked {
                    out.tested();
                }
                report(film, out, &SNAP, Level::Info, &format!("joint:{id}/{}", j.name), hits);
            }
            if let Some(first) = unread.first() {
                out.unsure(format!(
                    "{} joints of {id} are flat or have shear, so how they turn is not known, first \"{first}\"",
                    unread.len()
                ));
            }
        }
        if out.tested == 0 && out.unsure.is_empty() {
            out.skip("five poses in a row, each within 0.07 s of the next, are needed");
        }
    }
}

// ---------------------------------------------------------------- the body of a person
/// Words of a joint name: "mixamorig:LeftUpLeg", "J_Bip_L_UpperLeg", "DEF-thigh.L.001" and "thigh_l" become left, up, leg ...
fn words(name: &str) -> Vec<String> {
    let name = name.rsplit([':', '|', '/']).next().unwrap_or(name);
    let mut out: Vec<String> = Vec::new();
    let mut last = ' ';
    for c in name.chars() {
        if !c.is_alphabetic() {
            last = ' ';
            continue;
        }
        if last == ' ' || (c.is_uppercase() && !last.is_uppercase()) {
            out.push(String::new());
        }
        out.last_mut().expect("a word").extend(c.to_lowercase());
        last = c;
    }
    out
}
/// Side (0 left, 1 right) and part of a joint, as the rigs of Mixamo, VRM, Rigify, Unreal and others name them.
fn part_of(name: &str) -> Option<(usize, &'static str)> {
    let mut w = words(name);
    // a word that is left over, as in "ik_foot_l" or "upperarm_twist_01_l", makes it another joint
    w.retain(|w| {
        !["mixamorig", "def", "j", "bip", "sec", "bone", "bn", "jnt", "joint", "skel", "bind", "base"]
            .contains(&w.as_str())
    });
    let mut side = None;
    w.retain(|w| match w.as_str() {
        "l" | "left" => {
            side = Some(0);
            false
        }
        "r" | "right" => {
            side = Some(1);
            false
        }
        _ => true,
    });
    // "lUpperArm" and "LThigh" run the side into the word
    let mut all: String = w.concat();
    if side.is_none() {
        let first = all.chars().next()?;
        let rest = all.get(1..)?.to_string();
        if (first == 'l' || first == 'r')
            && !name.contains(['.', '_', '-'])
            && NAMES.iter().any(|n| n.1.contains(&rest.as_str()))
        {
            side = Some(usize::from(first == 'r'));
            all = rest;
        }
    }
    let known = |list: &[(&'static str, &[&str])]| list.iter().find(|n| n.1.contains(&all.as_str())).map(|n| n.0);
    Some((side?, known(&NAMES).or_else(|| known(&CENTRES))?))
}
/// Rigs that name the joint and not the bone. In others these are the collar bone and a helper, so they come last.
const CENTRES: [(&str, &[&str]); 2] = [("shoulder", &["shoulder"]), ("hip", &["hip"])];
const NAMES: [(&str, &[&str]); 7] = [
    ("upper_arm", &["upperarm", "uparm", "arm", "bicep"]),
    ("lower_arm", &["lowerarm", "forearm", "elbow", "loarm"]),
    ("hand", &["hand", "wrist"]),
    ("upper_leg", &["upperleg", "upleg", "thigh", "femur"]),
    ("lower_leg", &["lowerleg", "leg", "shin", "calf", "knee", "loleg"]),
    ("foot", &["foot", "ankle"]),
    ("toes", &["toes", "toe", "ball"]),
];
/// Joints of a person by index in the rig. Arms and legs hold left and right: upper, lower, end; a foot may have toes.
struct Body {
    hips: Option<usize>,
    chest: Option<usize>,
    arms: [Option<[usize; 3]>; 2],
    legs: [Option<[usize; 3]>; 2],
    toes: [Option<usize>; 2],
    /// upper arms, forearms, thighs and shins: the name, and the joints at both ends. A rig may have only some of them
    bones: Vec<(String, usize, usize)>,
    floor: Option<f64>,
    /// what was looked for and not found
    missing: Vec<String>,
}
impl Body {
    fn of(h: &Human, rig: &Rig) -> Body {
        let named = h.named();
        let index = |name: &str| rig.joints.iter().position(|j| j.name == name);
        let by_hand = |part: &str| named.iter().find(|n| n.0 == part).and_then(|n| index(n.1));
        let found: Vec<Option<(usize, &str)>> = rig.joints.iter().map(|j| part_of(&j.name)).collect();
        // the first one, which is the nearest to the root; a "hand" wins over a "wrist"
        let part = |side: usize, what: &str| {
            by_hand(&format!("{}_{what}", ["left", "right"][side])).or_else(|| {
                let all: Vec<usize> = (0..found.len()).filter(|k| found[*k] == Some((side, what))).collect();
                let centre = |c: &str| (0..found.len()).find(|k| found[*k] == Some((side, c)));
                if all.is_empty() {
                    return match what {
                        "upper_arm" => centre("shoulder"),
                        "upper_leg" => centre("hip"),
                        _ => None,
                    };
                }
                all.iter()
                    .find(|k| what == "hand" && rig.joints[**k].name.to_lowercase().contains("hand"))
                    .or(all.first())
                    .copied()
            })
        };
        let mut missing = Vec::new();
        let mut limb = |side: usize, parts: [&str; 3]| {
            let all = parts.map(|p| part(side, p));
            for (p, at) in parts.iter().zip(&all) {
                if at.is_none() {
                    missing.push(format!("{}_{p}", ["left", "right"][side]));
                }
            }
            Some([all[0]?, all[1]?, all[2]?])
        };
        let arms = [0, 1].map(|s| limb(s, ["upper_arm", "lower_arm", "hand"]));
        let legs = [0, 1].map(|s| limb(s, ["upper_leg", "lower_leg", "foot"]));
        let above = |k: usize| {
            let mut all = vec![k];
            while let Some(p) = rig.joints[all[all.len() - 1]].parent {
                all.push(p);
            }
            all
        };
        // the nearest joint above both of them
        let shared = |a: Option<usize>, b: Option<usize>| {
            let (a, b) = (above(a?), above(b?));
            a.into_iter().skip(1).find(|k| b.contains(k))
        };
        let hips = by_hand("hips").or_else(|| shared(legs[0].map(|l| l[0]), legs[1].map(|l| l[0])));
        let chest = by_hand("chest")
            .or_else(|| shared(arms[0].map(|l| l[0]), arms[1].map(|l| l[0])))
            .filter(|c| Some(*c) != hips);
        let mut bones = Vec::new();
        for side in [0, 1] {
            for (name, a, b) in [
                ("upper arm", "upper_arm", "lower_arm"),
                ("forearm", "lower_arm", "hand"),
                ("thigh", "upper_leg", "lower_leg"),
                ("shin", "lower_leg", "foot"),
            ] {
                if let (Some(a), Some(b)) = (part(side, a), part(side, b)) {
                    bones.push((format!("{} {name}", SIDES[side]), a, b));
                }
            }
        }
        Body { hips, chest, arms, legs, toes: [0, 1].map(|s| part(s, "toes")), bones, floor: h.floor, missing }
    }
}
const SIDES: [&str; 2] = ["left", "right"];
/// Every rig that is declared human and has poses, with its body.
fn people<'a>(film: &'a Film, out: &mut Out, need: impl Fn(&Body) -> bool) -> Vec<(&'a str, &'a Rig, Body)> {
    let mut all = Vec::new();
    for h in &film.intent.humans {
        let Some((id, rig)) = film.rigs.get_key_value(&h.rig) else { continue };
        let body = Body::of(h, rig);
        if need(&body) {
            all.push((id.as_str(), rig, body));
        } else {
            out.unsure(format!(
                "no joint of {id} was found for: {}. Name them in [[human]], as in {} = \"...\"",
                body.missing.join(", "),
                body.missing.first().map_or("chest", |s| s)
            ));
        }
    }
    if film.intent.humans.is_empty() {
        out.skip("no rig is declared human: [[human]] rig = \"...\"");
    }
    all
}
fn place(film: &Film, i: usize, id: &str, k: usize) -> Option<V3> {
    Some(math::origin(film.samples[i].rigs.as_ref()?.get(id)?.get(k)?))
}

// ---------------------------------------------------------------- human.joint
static BEND: Law = Law {
    id: "human.joint",
    title: "Knees and elbows bend as those of people do",
    law: "In a rig that is declared human, no knee is bent over knee degrees and no elbow over elbow degrees, and no knee is bent over back degrees toward the side to which the toes point.",
    grade: Level::Info,
    needs: &[Need::Rigs, Need::Intent],
    params: &[
        Param { name: "knee", default: 165.0, unit: "degrees", source: "the most mobile group of the CDC study of 2003 to 2006 (girls from 2 to 8) bends it 152.6 on average; 12 more for single people (choice)" },
        Param { name: "elbow", default: 165.0, unit: "degrees", source: "the same study: 152.9 on average; 12 more for single people (choice)" },
        Param { name: "back", default: 15.0, unit: "degrees", source: "the same study: a knee goes 5.4 past straight on average in its most mobile group; 10 more for single people (choice)" },
    ],
    proof: "The bend is the angle between two lines, from the hip to the knee and from the knee to the ankle, or from the \
        shoulder over the elbow to the wrist: 0 when straight. Seen from the shin, the thigh leans to one side and the toes point to \
        one side. In a knee that is the same side, however far it is bent and the leg is turned. Both are taken square to the \
        shin, and they count as opposite sides within 60 degrees. A second witness is the hinge of the knee, square to thigh \
        and shin: it points to the left of the pelvis in both legs. Only when both say so is a knee bent the wrong way.",
    limits: "INFO only: joints of a rig do not lie exactly where those of a person do, and a drawn figure may bend as it \
        likes. An elbow that bends the wrong way is not seen, since the places of the joints do not tell which side is \
        which, and neither are hips, shoulders, wrists, the neck and the twist of a limb. With no toes, with toes that point \
        along the shin, or in a leg that is turned out by more than 60 degrees, the direction of a knee is not judged.",
    fix: "check the pole of the leg, the sign of the angle, and that the hand or foot is not pulled nearer than the bones allow",
};
/// How far a chain of three points is bent, in degrees, and to which side of the second bone the first one points.
fn bend(a: V3, b: V3, c: V3) -> Option<(f64, V3)> {
    let (u, v) = (unit(sub(b, a))?, unit(sub(c, b))?);
    let side = sub(u, scale(v, dot(u, v)));
    Some((len(side).atan2(dot(u, v)) * DEG, side))
}
struct Bend;
impl Check for Bend {
    fn law(&self) -> &'static Law {
        &BEND
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let back = cx.param(&BEND, "back");
        for (id, rig, body) in people(film, out, |b| b.arms.iter().chain(&b.legs).any(|l| l.is_some())) {
            for (what, limbs) in [("knee", &body.legs), ("elbow", &body.arms)] {
                let most = cx.param(&BEND, what);
                for (side, limb) in limbs.iter().enumerate().filter_map(|(s, l)| Some((s, (*l)?))) {
                    let (mut far, mut wrong) = (Vec::new(), Vec::new());
                    out.tested();
                    for i in 0..film.samples.len() {
                        let at = |k: usize| place(film, i, id, k);
                        let (Some(a), Some(b), Some(c)) = (at(limb[0]), at(limb[1]), at(limb[2])) else { continue };
                        let Some((angle, to)) = bend(a, b, c) else { continue };
                        let hit = |limit: f64, message: String| Hit {
                            i,
                            measured: angle,
                            limit,
                            unit: "degrees",
                            bound: 1e-6,
                            bbox: None,
                            message,
                        };
                        let name = SIDES[side];
                        if angle > most {
                            far.push(hit(
                                most,
                                format!("the {name} {what} of {id} is bent by {angle:.0} degrees ({most} is the most)"),
                            ));
                        }
                        let toes = body.toes[side].filter(|_| what == "knee").and_then(at);
                        // where the toes point, square to the shin; along it they tell nothing
                        let (Some(foot), Some(shin)) = (toes.and_then(|t| unit(sub(t, c))), unit(sub(c, b))) else {
                            continue;
                        };
                        let front = sub(foot, scale(shin, dot(foot, shin)));
                        let against = dot(to, front) < -0.5 * len(to) * len(front);
                        // the hinge of a knee points to the left of the pelvis, in both legs
                        let left = body.legs[0].zip(body.legs[1]).and_then(|(l, r)| unit(sub(at(l[0])?, at(r[0])?)));
                        let hinge = unit(math::cross(sub(b, a), sub(c, b)));
                        let turned = left.zip(hinge).is_some_and(|(l, h)| dot(l, h) < -0.5);
                        if angle > back && turned && against && len(front) > 0.35 {
                            wrong.push(hit(back, format!("the {name} knee of {id} is bent the wrong way by {angle:.0} degrees ({back} is the most)")));
                        }
                    }
                    let of = format!("joint:{id}/{}", rig.joints[limb[1]].name);
                    report(film, out, &BEND, Level::Info, &of, far);
                    report(film, out, &BEND, Level::Info, &of, wrong);
                }
            }
        }
    }
}

// ---------------------------------------------------------------- standing and walking
/// What a person does at one sample.
#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Upright,
    Runs,
    Low,
    Unknown,
}
impl State {
    fn say(self) -> &'static str {
        match self {
            State::Upright => "stands or walks",
            State::Runs => "runs",
            State::Low => "sits, kneels, lies, bends or is held up",
            State::Unknown => "has no pose",
        }
    }
}
/// A person against the level that its feet come down to.
struct Walk {
    /// length of a leg
    leg: f64,
    up: V3,
    state: Vec<State>,
    /// for each foot: ankle and toes at each sample, and how far each is over the lowest level it comes to
    feet: [Vec<Option<[V3; 2]>>; 2],
    over: [Vec<f64>; 2],
    /// whether the lowest level of each foot is the ground
    down: [bool; 2],
}
impl Walk {
    fn of(film: &Film, id: &str, body: &Body) -> Result<Walk, String> {
        let n = film.samples.len();
        let (Some(hips), Some(chest), [Some(l), Some(r)]) = (body.hips, body.chest, body.legs) else {
            return Err("the hips, the chest or a leg was not found".into());
        };
        let level = [0.0, 1.0, 0.0];
        let (up, ground) = match film.grounds.values().collect::<Vec<_>>()[..] {
            [g] => unit(g.normal).map_or((level, None), |up| (up, Some(dot(g.point, up)))),
            _ => (level, None),
        };
        let known = body.floor.or(ground);
        let at = |i: usize, k: usize| place(film, i, id, k);
        let long =
            |i: usize, l: [usize; 3]| Some(len(sub(at(i, l[1])?, at(i, l[0])?)) + len(sub(at(i, l[2])?, at(i, l[1])?)));
        let leg = median((0..n).filter_map(|i| Some((long(i, l)? + long(i, r)?) / 2.0)).collect());
        if leg <= 0.0 {
            return Err("the legs have no length".into());
        }
        let feet = [0, 1].map(|s| {
            let foot = [l, r][s][2];
            let toes = body.toes[s].unwrap_or(foot);
            (0..n).map(|i| Some([at(i, foot)?, at(i, toes)?])).collect::<Vec<_>>()
        });
        // the lowest twentieth of the heights of each joint is its height when it stands on the ground
        let mut lowest = Vec::new();
        let over = [0, 1].map(|s| {
            let level = [0, 1].map(|j| {
                let mut h: Vec<f64> = feet[s].iter().flatten().map(|f| dot(f[j], up)).collect();
                h.sort_by(f64::total_cmp);
                h.get(h.len() / 20).copied().unwrap_or(0.0)
            });
            lowest.push(level[1]);
            let far = |f: &Option<[V3; 2]>| {
                f.map_or(f64::INFINITY, |f| (dot(f[0], up) - level[0]).max(dot(f[1], up) - level[1]) / leg)
            };
            feet[s].iter().map(far).collect::<Vec<f64>>()
        });
        let floor = known.unwrap_or(lowest[0].min(lowest[1]));
        let down = [0, 1].map(|s| lowest[s] - floor <= 0.1 * leg);
        if known.is_none() && down != [true, true] {
            return Err(
                "its two feet come down to different levels, so where the ground is is not known: say it with floor"
                    .into(),
            );
        }

        let mid: Vec<Option<V3>> = (0..n).map(|i| at(i, hips)).collect();
        // as fast as the change from walking to running: v v = g leg / 2, with g for a leg of 0.86 m
        let fast = (0.5 * 9.81 / 0.86f64).sqrt();
        let state = (0..n)
            .map(|i| {
                let (Some(h), Some(c)) = (mid[i], at(i, chest)) else { return State::Unknown };
                let trunk = sub(c, h);
                let speed = around(film, i, 0.25).and_then(|(a, b)| {
                    let d = sub(mid[b]?, mid[a]?);
                    let flat = sub(d, scale(up, dot(d, up)));
                    Some(len(flat) / leg / (film.samples[b].t - film.samples[a].t))
                });
                if dot(h, up) - floor < 0.75 * leg || dot(trunk, up) < 0.7 * len(trunk) {
                    State::Low
                } else if speed.is_some_and(|v| v > fast) {
                    State::Runs
                } else {
                    State::Upright
                }
            })
            .collect();
        Ok(Walk { leg, up, state, feet, over, down })
    }
    fn flat(&self, v: V3) -> V3 {
        sub(v, scale(self.up, dot(v, self.up)))
    }
    /// Says what was not judged.
    fn doubt(&self, film: &Film, id: &str, out: &mut Out) {
        for s in [State::Runs, State::Low] {
            let at: Vec<usize> = (0..self.state.len()).filter(|i| self.state[*i] == s).collect();
            let long: f64 = at.iter().map(|i| film.hold(*i)).map(|(a, b)| b - a).sum();
            if long > 0.3 {
                out.unsure(format!("{id} {} at {}: only standing and walking is judged", s.say(), times(film, &at)));
            }
        }
    }
    /// Stretches of samples for which this holds, in one shot, that last for so long.
    fn runs(&self, film: &Film, long: f64, is: impl Fn(usize) -> bool) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = Vec::new();
        let mut open = false;
        for i in 0..self.state.len() {
            let now = is(i);
            match out.last_mut() {
                Some(l) if now && open && !film.cut_after(i - 1) => l.1 = i,
                _ if now => out.push((i, i)),
                _ => {}
            }
            open = now;
        }
        out.retain(|(a, b)| film.samples[*b].t - film.samples[*a].t >= long - 1e-6);
        out
    }
}
fn dense(film: &Film, out: &mut Out) -> bool {
    let close = (1..film.samples.len()).filter(|i| film.samples[*i].t - film.samples[i - 1].t <= 0.1).count();
    if close * 2 < film.samples.len() {
        out.skip("feet are judged with ten samples a second or more");
        return false;
    }
    true
}
fn walks<'a>(cx: &'a Cx, out: &mut Out) -> Vec<(&'a str, &'a Rig, Body, Walk)> {
    let film = cx.film;
    let mut all = Vec::new();
    for (id, rig, body) in people(film, out, |b| b.legs.iter().all(|l| l.is_some()) && b.chest.is_some()) {
        match Walk::of(film, id, &body) {
            Ok(w) => {
                w.doubt(film, id, out);
                all.push((id, rig, body, w));
            }
            Err(why) => out.unsure(format!("{id}: {why}")),
        }
    }
    all
}

// ---------------------------------------------------------------- human.slide
static SLIDE: Law = Law {
    id: "human.slide",
    title: "Who stands or walks has a foot that holds",
    law: "While a person stands or walks and a foot is flat on its lowest level, one of the two feet holds its place: they do not both go on, for 0.15 s or more, over more than far along the ground.",
    grade: Level::Info,
    needs: &[Need::Rigs, Need::Intent],
    params: &[Param { name: "far", default: 0.06, unit: "of the leg", source: "5 cm of a grown person: more than the rounding of a recorded step (choice)" }],
    proof: "A foot holds when its ankle or its toes go slower than 0.15 of a leg a second along the ground, taken over 0.1 s, so a \
        foot that turns on its heel or its ball holds. While none holds, the way of the slower foot is added up. A step, \
        however low, has the other foot to stand on; a walk that is played at the wrong speed has none. A foot is flat \
        while ankle and toes are within 0.03 of a leg of the lowest twentieth of their heights. A person stands or walks \
        while the hips are over 0.75 of a leg above the ground, the trunk leans by less than 45 degrees, and it goes slower \
        than people do when they begin to run (a Froude number of 0.5, with g for a leg of 0.86 m).",
    limits: "INFO only: skating, a dance step, a moving floor or a walk on the spot slides too, and so may a step onto a thing. One foot that slides while the other one holds is not \
        seen, since a low step looks the same; for that declare a contact, and touch.slide gives a FAIL. A slide slower than \
        0.15 of a leg a second is not seen. Running, sitting, kneeling and lying are UNSURE. Climbing and being in the air are not told apart from walking; there most often no foot is flat on its lowest level, and then nothing is judged. On stairs and slopes a \
        foot is flat only on the lowest step.",
    fix: "hold the foot in the world while it stands, or let the body move at the speed of its steps",
};
struct Slide;
impl Check for Slide {
    fn law(&self) -> &'static Law {
        &SLIDE
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let (film, far) = (cx.film, cx.param(&SLIDE, "far"));
        if !dense(film, out) {
            return;
        }
        for (id, _, _, w) in walks(cx, out) {
            // legs a second along the ground, of the slower joint of a foot
            let speed = |s: usize, i: usize| {
                let (a, b) = around(film, i, 0.05).or_else(|| around(film, i, 0.1))?;
                let (p, q) = (w.feet[s][a]?, w.feet[s][b]?);
                let way = |j: usize| len(w.flat(sub(q[j], p[j])));
                Some(way(0).min(way(1)) / w.leg / (film.samples[b].t - film.samples[a].t))
            };
            let slower: Vec<Option<f64>> =
                (0..film.samples.len()).map(|i| Some(speed(0, i)?.min(speed(1, i)?))).collect();
            let stands = |i: usize| {
                w.state[i] == State::Upright && (0..2).any(|s| w.down[s] && w.over[s][i] <= 0.03) && slower[i].is_some()
            };
            if (0..film.samples.len()).any(stands) {
                out.tested();
            }
            let mut hits = Vec::new();
            for (a, b) in w.runs(film, 0.15, |i| stands(i) && slower[i].is_some_and(|v| v > 0.15)) {
                let mut gone = 0.0;
                for (i, way) in slower.iter().enumerate().take(b + 1).skip(a) {
                    let (from, to) = film.hold(i);
                    gone += way.unwrap_or(0.0) * (to - from);
                    if gone > far {
                        let message = format!(
                            "both feet of {id} slide, {gone:.2} of a leg while it stands or walks ({far} is the most)"
                        );
                        hits.push(Hit {
                            i,
                            measured: gone,
                            limit: far,
                            unit: "of the leg",
                            bound: 1e-6,
                            bbox: None,
                            message,
                        });
                    }
                }
            }
            report(film, out, &SLIDE, Level::Info, &format!("rig:{id}"), hits);
        }
        if out.tested == 0 && out.unsure.is_empty() {
            out.skip("no foot is flat on its lowest level while the person stands or walks");
        }
    }
}

// ---------------------------------------------------------------- rig.through
static THROUGH: Law = Law {
    id: "rig.through",
    title: "No limb passes through a solid",
    law: "The line of an upper arm, a forearm, a thigh or a shin does not lie in a solid box so that it would have to be moved by more than deep times its own length to come out of it.",
    grade: Level::Info,
    needs: &[Need::Rigs, Need::Nodes],
    params: &[Param {
        name: "deep",
        default: 0.1,
        unit: "of the bone",
        source: "3 cm in a forearm, 4 in a thigh: a limb is more than that thick on each side of its line, so one that touches is not near it (choice)",
    }],
    proof: "A line and a box are apart when they are apart along one of six directions: the three normals of the box, and the \
        three that are square to the line and to an edge of it. The least overlap along them is the shortest way to pull the \
        line out. The flesh around the bone is deeper in than the line.",
    limits: "INFO only: a rig does not say how thick its limbs are, nor what is soft. Only nodes marked solid, and only as \
        boxes. The limbs are found by the names of the joints, in any rig; hands, feet, the trunk, the head and rigs with \
        other names are not looked at. A limb that only grazes a thing with its flesh is not seen, and with one sample per frame neither is \
        one that passes between two frames. A thing that goes along with an end of the bone counts as carried and is left out, and so \
        is a box that holds three quarters or more of the joints of all arms and legs, there or in half of the time in which it is seen, such as a car or a room. A thing that is \
        held while both stand still is told like any other.",
    fix: "move the target of the hand or foot out of the thing, let the solver keep the elbow or knee on its near side, or take the mark solid off a thing that is soft or hollow",
};
/// The shortest way to pull the line from a to b out of a box, or None when they are apart.
fn line_in_box(a: V3, b: V3, world: &Mat4, bounds: &[V3; 2]) -> Option<f64> {
    let half: [V3; 3] = [0, 1, 2].map(|k| scale(math::column(world, k), (bounds[1][k] - bounds[0][k]) / 2.0));
    let middle = math::point(world, math::lerp(bounds[0], bounds[1], 0.5));
    let (a, b) = (sub(a, middle), sub(b, middle));
    let along = sub(b, a);
    let [x, y, z] = half;
    let ways = [math::cross(x, y), math::cross(y, z), math::cross(z, x)];
    let edges = half.map(|e| math::cross(e, along));
    let mut least = f64::INFINITY;
    for n in ways.into_iter().chain(edges).filter_map(unit) {
        let wide: f64 = half.iter().map(|e| dot(*e, n).abs()).sum();
        let (p, q) = (dot(a, n), dot(b, n));
        least = least.min((wide - p.min(q)).min(p.max(q) + wide));
        if least <= 0.0 {
            return None;
        }
    }
    least.is_finite().then_some(least)
}
struct Through;
impl Check for Through {
    fn law(&self) -> &'static Law {
        &THROUGH
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let deep = cx.param(&THROUGH, "deep");
        let solids: Vec<&str> = film.nodes.iter().filter(|n| n.1.solid == Solid::Box).map(|n| n.0.as_str()).collect();
        let (mut named, mut together) = (false, false);
        for (id, rig) in &film.rigs {
            let said = film.intent.humans.iter().find(|h| h.rig == *id).cloned();
            let bones = Body::of(&said.unwrap_or(Human { rig: id.clone(), ..Default::default() }), rig).bones;
            named |= !bones.is_empty();
            let mut joints: Vec<usize> = bones.iter().flat_map(|b| [b.1, b.2]).collect();
            joints.sort();
            joints.dedup();
            for solid in &solids {
                // where the box is, at the samples that show both
                let boxes: Vec<Option<(&Mat4, [V3; 2])>> = (0..film.samples.len())
                    .map(|i| {
                        let s = film.samples[i].nodes.as_ref()?.get(*solid).filter(|s| s.visible)?;
                        film.samples[i].rigs.as_ref()?.get(id)?;
                        Some((&s.world, film.bounds(i, solid)?))
                    })
                    .collect();
                if boxes.iter().all(|b| b.is_none()) {
                    continue;
                }
                together |= !bones.is_empty();
                let at = |i: usize, k: usize| place(film, i, id, k).expect("this sample has the rig");
                // a box that holds most of a person is around them, not in the way
                let mut around: Vec<bool> = (0..boxes.len())
                    .map(|i| {
                        let Some((world, b)) = &boxes[i] else { return false };
                        let Some(back) = math::inverse(world) else { return false };
                        let inside = |k: &&usize| {
                            let p = math::point(&back, at(i, **k));
                            (0..3).all(|c| p[c] >= b[0][c] && p[c] <= b[1][c])
                        };
                        4 * joints.iter().filter(inside).count() >= 3 * joints.len()
                    })
                    .collect();
                // also when they lean out of it for a while
                let held = around.iter().filter(|a| **a).count();
                if 2 * held >= boxes.iter().filter(|b| b.is_some()).count() {
                    around.fill(true);
                }
                for (name, a, b) in &bones {
                    if !(0..boxes.len()).any(|i| boxes[i].is_some() && !around[i]) {
                        continue;
                    }
                    out.tested();
                    let mut hits: Vec<(usize, f64, f64)> = Vec::new();
                    for i in 0..boxes.len() {
                        let Some((world, bounds)) = boxes[i].filter(|_| !around[i]) else { continue };
                        let (p, q) = (at(i, *a), at(i, *b));
                        let long = len(sub(q, p));
                        let Some(d) = line_in_box(p, q, world, &bounds).filter(|_| long > 0.0) else { continue };
                        if d > deep * long {
                            hits.push((i, d, long));
                        }
                    }
                    // one stretch of time after the other: is the thing carried along?
                    for run in hits.chunk_by(|x, y| y.0 == x.0 + 1 && !film.cut_after(x.0)) {
                        let long = run[0].2;
                        let centre = |i: usize| {
                            let (w, b) = boxes[i].expect("a hit has a box");
                            math::point(w, math::lerp(b[0], b[1], 0.5))
                        };
                        // an end of the bone as seen from the box, in lengths of the world
                        let seen = |i: usize, k: usize| {
                            let v = sub(at(i, k), centre(i));
                            [0, 1, 2].map(|c| {
                                unit(math::column(boxes[i].expect("a hit has a box").0, c)).map_or(0.0, |u| dot(u, v))
                            })
                        };
                        // over the hits alone, and over all the time in which the thing is seen
                        let shown = |i: &usize| boxes[*i].is_some();
                        let (first, last) = (run[0].0, run[run.len() - 1].0);
                        let begin = (0..first).rev().take_while(|i| shown(i) && !film.cut_after(*i)).last();
                        let end = (last + 1..boxes.len()).take_while(|i| shown(i) && !film.cut_after(i - 1)).last();
                        let carried = |from: usize, to: usize| {
                            let far = |f: &dyn Fn(usize) -> V3| {
                                (from..=to).map(|i| len(sub(f(i), f(from)))).fold(0.0, f64::max)
                            };
                            far(&centre) > 0.1 * long && [a, b].iter().any(|k| far(&|i| seen(i, **k)) <= 0.05 * long)
                        };
                        if carried(first, last) || carried(begin.unwrap_or(first), end.unwrap_or(last)) {
                            continue;
                        }
                        let metres = film.header.metres_per_unit;
                        let list = run
                            .iter()
                            .map(|(i, d, long)| Hit {
                                i: *i,
                                measured: d / long,
                                limit: deep,
                                unit: "of the bone",
                                bound: 1e-6,
                                bbox: None,
                                message: format!(
                                    "the {name} of {id} lies in \"{solid}\": its bone is {:.3} m from coming out, {:.2} of its length ({deep} is the most)",
                                    d * metres,
                                    d / long
                                ),
                            })
                            .collect();
                        let from = out.findings.len();
                        report(film, out, &THROUGH, Level::Info, &format!("joint:{id}/{}", rig.joints[*a].name), list);
                        for f in &mut out.findings[from..] {
                            f.seen.push(Seen { id: format!("node:{solid}"), ..f.seen[0].clone() });
                        }
                    }
                }
            }
        }
        if !named {
            out.skip("no rig has joints with the names of an arm or a leg");
        } else if !together {
            out.skip("no solid is seen in a sample with a rig that has arms or legs");
        } else if out.tested == 0 {
            out.skip("every solid holds most of the body, as a car or a room does, so none is in its way");
        }
    }
}

#[cfg(test)]
#[path = "human_tests.rs"]
mod tests;
