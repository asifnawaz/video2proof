//! frame.seam: a straight level line where two backdrops of nearly one colour meet.
use crate::{geom::*, shape::Sheet};
use film_core::{
    color::{delta_e, lab, over, Rgb},
    contract::*,
    film::Film,
    model::{Op, OpKind, Paint, Rect},
};

/// The checks of this file.
pub fn checks() -> Vec<Box<dyn Check>> {
    vec![Box::new(Seam)]
}

/// The picture is looked at in this many places along a line.
const PROBES: usize = 40;
/// How far above and below the line, in pixels, and how large each place is.
const OFF: f64 = 0.02;
const SPOT: f64 = 0.01;

static SEAM: Law = Law {
    id: "frame.seam",
    title: "Two backdrops meet without a line",
    law: "In the upper part of the frame no straight level line runs over most of the width, for hold seconds, at which one backdrop gives way to another whose colour is a little different.",
    grade: Level::Fail,
    needs: &[Need::Ops],
    params: &[
        Param {
            name: "step",
            default: 3.5,
            unit: "CIE76 colour difference",
            source: "an eye tells two colours side by side apart from about 2.3 (Mahy, Van Eycken and Oosterlinck 1994); half as much again is seen at once (choice). Two backdrops can be meant to differ, so this default only gives INFO. A FAIL needs the user's own number",
        },
        Param { name: "dark", default: 5.0, unit: "CIE76 colour difference", source: "the step where both sides are darker than a CIE lightness of 25: a smaller one is lost on a common screen (choice)" },
        Param { name: "two", default: 11.0, unit: "CIE76 colour difference", source: "from here on it reads as two things, such as a wall and a ceiling, and not as one that does not join (choice)" },
        Param { name: "share", default: 0.85, unit: "of the width", source: "a line that things cover for more than the rest is not one line any more (choice)" },
        Param { name: "height", default: 0.5, unit: "of the frame height, from the top", source: "further down a level line may be a horizon, and nothing in a film says which it is (choice)" },
        Param { name: "tall", default: 0.2, unit: "of the frame height", source: "what is less tall is a band or a bar, not a backdrop (choice)" },
        Param { name: "hold", default: 0.3, unit: "s", source: "shorter moments are part of a move (choice)" },
    ],
    proof: "A line can only lie where an operation ends or where a gradient changes at once, so these heights are the only ones \
        that are looked at. Just above and just below each, in 40 places over the width, the operations are laid over each \
        other on sRGB codes, as a canvas does. A place counts when both colours are known, the operation that shows on each \
        side is a backdrop (as wide as the frame, and tall), and the difference lies between the limits. The answer is exact \
        in each place; between two places nothing is looked at, so the share can be wrong by 1/40.",
    limits: "Only level lines, and only in the upper part of the frame. A gradient that changes fast, but not at once, is not \
        reported, and neither is a line between two backdrops that differ by more than two. A place where a text lies, or a \
        thing that is no backdrop, does not count, and an unknown paint, an unknown blend mode or a clip that the recorder \
        could not write down makes a place unknown: with enough of them the answer is UNSURE. When more than one line is in \
        the picture, the strongest is named. A flat design with two close tones that meet on purpose is reported too.",
    fix: "give both backdrops the same colour where they meet, or let one gradient run over both",
};
struct Seam;

/// What shows in one place.
#[derive(Clone, Copy, PartialEq)]
enum Spot {
    /// the colour, and whether a backdrop gives it
    Known(Rgb, bool),
    /// a text or a thing of unknown colour
    Covered,
    Unknown,
}

struct Limits {
    step: f64,
    dark: f64,
    two: f64,
    share: f64,
    height: f64,
    tall: f64,
}

/// A line that is seen.
#[derive(Clone)]
struct Line {
    y: f64,
    step: f64,
    need: f64,
    above: Rgb,
    below: Rgb,
    /// the operation that ends or changes there
    of: usize,
}

fn backdrop(o: &Op, [w, h]: [f64; 2], tall: f64) -> bool {
    matches!(o.kind, OpKind::Fill | OpKind::Image)
        && region(o)
            .is_some_and(|r| r[0] <= 0.0 && x1(r) >= w && meet(r, [0.0, 0.0, w, h]).is_some_and(|v| v[3] >= tall * h))
}

/// The heights at which an operation ends over at least the share of the width, or changes its colour at once.
fn heights(ops: &[Op], [w, h]: [f64; 2], l: &Limits) -> Vec<(f64, usize)> {
    let mut out: Vec<(f64, usize)> = Vec::new();
    for (i, o) in ops.iter().enumerate() {
        let Some(r) = region(o).filter(|r| drawn(o) && o.kind != OpKind::Text && r[2] >= l.share * w) else { continue };
        let (top, end) = edges(r, 1);
        out.extend([(top, i), (end, i)]);
        for ring in o.rings.iter().flatten() {
            for k in 0..ring.len() {
                let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                if a[1] == b[1] && (a[0] - b[0]).abs() >= l.share * w {
                    out.push((a[1], i));
                }
            }
        }
        if let Some(Paint::Linear { linear: [ax, ay, bx, by], stops }) = &o.paint {
            if ax == bx {
                out.extend(stops.windows(2).filter(|s| s[0].0 == s[1].0).map(|s| (ay + s[0].0 * (by - ay), i)));
            }
        }
    }
    out.retain(|(y, _)| *y > OFF && *y <= l.height * h);
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.dedup_by(|a, b| a.0 - b.0 < OFF);
    out
}

/// The operations over each other in one place, from the lowest up.
fn spot(film: &Film, sheet: &Sheet, near: &[usize], r: Rect, tall: f64) -> Spot {
    let size = film.header.size;
    let mut now = match film.header.background {
        Some([red, green, blue, a]) if a >= 1.0 => Spot::Known([red, green, blue], r[1] >= tall * size[1]),
        _ => Spot::Unknown,
    };
    for &i in near {
        let o = &sheet.ops[i];
        if !region(o).is_some_and(|b| holds(b, r)) {
            continue;
        }
        if o.kind == OpKind::Text {
            now = Spot::Covered;
            continue;
        }
        let sure = match sheet.shape(i).covers(r) {
            Some(false) => continue,
            Some(true) => !o.inexact && o.blend.as_deref().is_none_or(|b| b == "normal"),
            None => false,
        };
        let (c, a) = crate::ground::paint_in(o.paint.as_ref(), r);
        let a = (a.0 * o.alpha, a.1 * o.alpha);
        let exact = sure && a.1 - a.0 < 0.01 && (0..3).all(|k| c.hi[k] - c.lo[k] < 1.0);
        let mid = [0, 1, 2].map(|k| (c.lo[k] + c.hi[k]) / 2.0);
        now = match now {
            _ if exact && a.0 >= 1.0 => Spot::Known(mid, backdrop(o, size, tall)),
            Spot::Known(under, back) if exact => {
                let shows = if a.0 >= 0.5 { backdrop(o, size, tall) } else { back };
                Spot::Known(over(mid, a.0, under), shows)
            }
            Spot::Covered => Spot::Covered,
            _ => Spot::Unknown,
        };
    }
    now
}

/// The strongest line of one picture, and whether there may be one that cannot be decided. None: no height to look at.
fn look(film: &Film, sheet: &Sheet, l: &Limits) -> Option<(Option<Line>, bool)> {
    let [w, _] = film.header.size;
    let all = heights(sheet.ops, film.header.size, l);
    if all.is_empty() {
        return None;
    }
    let (mut best, mut doubt): (Option<Line>, bool) = (None, false);
    for (y, of) in all {
        let near: Vec<usize> = (0..sheet.ops.len())
            .filter(|i| {
                let o = &sheet.ops[*i];
                drawn(o) && region(o).is_some_and(|r| r[1] <= y + 1.0 && y1(r) >= y - 1.0)
            })
            .collect();
        let (mut seen, mut unknown) = (Vec::new(), 0);
        for k in 0..PROBES {
            let x = (k as f64 + 0.5) * w / PROBES as f64 - SPOT / 2.0;
            let side = |y: f64| spot(film, sheet, &near, [x, y - SPOT / 2.0, SPOT, SPOT], l.tall);
            match (side(y - OFF), side(y + OFF)) {
                (Spot::Known(a, true), Spot::Known(b, true)) => {
                    let need = if lab(a)[0].max(lab(b)[0]) < 25.0 { l.dark } else { l.step };
                    let step = delta_e(a, b);
                    if step >= need && step <= l.two {
                        seen.push(Line { y, step, need, above: a, below: b, of });
                    }
                }
                (Spot::Unknown, b) if b != Spot::Covered => unknown += 1,
                (a, Spot::Unknown) if a != Spot::Covered => unknown += 1,
                _ => {}
            }
        }
        let enough = |n: usize| n as f64 >= l.share * PROBES as f64 - 1e-9;
        if enough(seen.len()) {
            seen.sort_by(|a, b| a.step.total_cmp(&b.step));
            let mid = seen.swap_remove(seen.len() / 2);
            if best.as_ref().is_none_or(|b| mid.step > b.step) {
                best = Some(mid);
            }
        } else if seen.len() * 2 >= PROBES && enough(seen.len() + unknown) {
            doubt = true;
        }
    }
    Some((best, doubt))
}

impl Check for Seam {
    fn law(&self) -> &'static Law {
        &SEAM
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let (film, get) = (cx.film, |name: &str| cx.param(&SEAM, name));
        let l = Limits {
            step: get("step"),
            dark: get("dark"),
            two: get("two"),
            share: get("share"),
            height: get("height"),
            tall: get("tall"),
        };
        let level = if cx.stated(&SEAM, "step") { Level::Fail } else { Level::Info };
        for run in runs(film, |s| film.samples[s].ops.is_some()) {
            let ops = |k: usize| film.samples[run[k]].ops.as_deref().unwrap_or(&[]);
            let mut sheet = Sheet::new(ops(0));
            let mut looks = Vec::with_capacity(run.len());
            for k in 0..run.len() {
                let before = sheet.version;
                if k > 0 {
                    sheet.turn(ops(k));
                }
                // a picture that did not change has the same lines
                let same = if k > 0 && sheet.version == before { looks.last().cloned() } else { None };
                looks.push(same.unwrap_or_else(|| look(film, &sheet, &l)));
            }
            if looks.iter().all(|k| k.is_none()) {
                continue;
            }
            out.tested();
            let line = |k: usize| looks[k].as_ref().and_then(|v| v.0.as_ref());
            let spans = |flags: Vec<bool>| -> Vec<(f64, f64)> {
                flag_spans(film, &run, &flags).iter().map(|s| (s.0, s.1)).collect()
            };
            let hold = get("hold");
            let doubt = spans(looks.iter().map(|v| v.as_ref().is_some_and(|v| v.0.is_none() && v.1)).collect());
            if let Some((from, to)) = doubt.iter().find(|(a, b)| b - a >= hold - 1e-9) {
                out.unsure(format!("there may be a line across the backdrop from {from:.2} s to {to:.2} s, but a colour there is not known"));
            }
            let case = |k: usize| match line(k) {
                None => Case { measured: 0.0, seen: vec![], message: String::new() },
                Some(v) => {
                    let id = ops(k)[v.of].id.as_ref().map_or("frame".into(), |i| format!("op:{i}"));
                    let hex = |c: Rgb| c.map(|v| format!("{:02x}", v.round().clamp(0.0, 255.0) as u8)).concat();
                    let place = [0.0, v.y - 1.0, film.header.size[0], 2.0];
                    Case {
                        measured: v.step,
                        seen: vec![Seen { id, t: film.samples[run[k]].t, bbox: Some(place) }],
                        message: format!(
                            "a level line at y {:.0} runs over the backdrop: #{} above it and #{} below it differ by {:.1} ({:.1} is seen)",
                            v.y, hex(v.above), hex(v.below), v.step, v.need
                        ),
                    }
                }
            };
            let e = Emit { film, law: &SEAM, run: &run, hold, scale: 1.0, limit: l.step, unit: "CIE76", level };
            let found = spans((0..run.len()).map(|k| line(k).is_some()).collect());
            e.spans(out, &found, &|k| line(k).map_or(0.0, |v| v.step), &case, &|_| false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use film_core::{config::Config, model::Sample, report::CheckReport, testkit::*};

    const SIZE: [f64; 2] = [100.0, 200.0];
    const UPPER: [f64; 4] = [150.0, 190.0, 220.0, 1.0];
    const LOWER: [f64; 4] = [158.0, 200.0, 232.0, 1.0];
    fn frames(ops: impl Fn(usize) -> Vec<Op>) -> Film {
        Make::frames(SIZE, 10.0, 1.0, |k, t| Sample { ops: Some(ops(k)), ..at(t) }).build()
    }
    fn go(f: &Film) -> CheckReport {
        one(Box::new(Seam), f, &Config::default())
    }
    fn sky(lower: [f64; 4]) -> Vec<Op> {
        vec![fill("upper", [0.0, 0.0, 100.0, 80.0], UPPER), fill("lower", [0.0, 80.0, 100.0, 120.0], lower)]
    }
    #[test]
    fn bad_frame_seam() {
        let f = frames(|_| sky(LOWER));
        let r = go(&f);
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Info, 1), "{r:?}");
        let v = &r.findings[0];
        assert_eq!((v.from, v.to, v.seen[0].bbox), (0.0, 1.0, Some([0.0, 79.0, 100.0, 2.0])));
        assert!(v.measured > 3.5 && v.measured < 11.0, "{}", v.measured);
        // with the user's own number it is a fault
        let own = Config::parse("[check.\"frame.seam\"]\nstep = 3.5\n").expect("a config");
        assert_eq!(one(Box::new(Seam), &f, &own).verdict, Verdict::Fail);
        // a gradient with two colours in one place has the same line
        let stops = vec![(0.0, UPPER), (0.4, UPPER), (0.4, LOWER), (1.0, LOWER)];
        let one = Op {
            paint: Some(Paint::Linear { linear: [0.0, 0.0, 0.0, 200.0], stops }),
            ..fill("all", [0.0, 0.0, 100.0, 200.0], UPPER)
        };
        assert_eq!(go(&frames(|_| vec![one.clone()])).findings.len(), 1);
    }
    #[test]
    fn good_frame_seam() {
        let none = |what: &str, f: Film| {
            let r = go(&f);
            assert!(r.findings.is_empty() && r.unsure.is_empty(), "{what}: {r:?}");
        };
        none("one colour", frames(|_| sky(UPPER)));
        none("a wall and a ceiling", frames(|_| sky([60.0, 50.0, 40.0, 1.0])));
        none(
            "a horizon",
            frames(|_| {
                vec![fill("sky", [0.0, 0.0, 100.0, 130.0], UPPER), fill("sea", [0.0, 130.0, 100.0, 70.0], LOWER)]
            }),
        );
        none(
            "a thin bar",
            frames(|_| {
                vec![fill("all", [0.0, 0.0, 100.0, 200.0], UPPER), fill("bar", [0.0, 40.0, 100.0, 10.0], LOWER)]
            }),
        );
        none(
            "a card",
            frames(|_| {
                vec![fill("all", [0.0, 0.0, 100.0, 200.0], UPPER), fill("card", [10.0, 40.0, 80.0, 60.0], LOWER)]
            }),
        );
        none("two frames only", frames(|k| sky(if k < 2 { LOWER } else { UPPER })));
        none(
            "houses in front of it",
            frames(|_| {
                let mut v = sky(LOWER);
                v.push(fill("houses", [0.0, 60.0, 30.0, 100.0], [90.0, 60.0, 50.0, 1.0]));
                v
            }),
        );
        // two gradients that have one colour where they meet
        let run = |a: [f64; 4], b: [f64; 4], y0: f64, y1: f64| Op {
            paint: Some(Paint::Linear { linear: [0.0, y0, 0.0, y1], stops: vec![(0.0, a), (1.0, b)] }),
            ..fill("", [0.0, y0, 100.0, y1 - y0], a)
        };
        none("a gradient that goes on", frames(|_| vec![run(UPPER, LOWER, 0.0, 80.0), run(LOWER, UPPER, 80.0, 200.0)]));
    }
    #[test]
    fn a_colour_that_is_not_known_is_not_a_line() {
        let veil = Op { paint: None, alpha: 0.5, ..fill("veil", [0.0, 0.0, 30.0, 200.0], UPPER) };
        let r = go(&frames(|_| {
            let mut v = sky(LOWER);
            v.push(veil.clone());
            v
        }));
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Unsure, 0), "{r:?}");
    }
    #[test]
    fn it_scales_and_shifts() {
        let f = |k: f64| {
            Make::frames([100.0 * k, 200.0 * k], 10.0, 1.0, |_, t| Sample {
                ops: Some(sky(LOWER).into_iter().map(|o| Op { bbox: o.bbox.map(|v| v * k), ..o }).collect()),
                ..at(t)
            })
            .build()
        };
        let (a, b) = (go(&f(1.0)), go(&f(7.0)));
        assert_eq!((a.findings.len(), a.findings[0].measured), (b.findings.len(), b.findings[0].measured));
    }

    /// CIE76 written out for one pair, apart from the colour code of the check.
    fn slow_difference(a: Rgb, b: Rgb) -> (f64, f64) {
        let coordinates = |c: Rgb| {
            let mut xyz = [0.0; 3];
            for (code, part) in c.iter().zip([[41.24, 21.26, 1.93], [35.76, 71.52, 11.92], [18.05, 7.22, 95.05]]) {
                let v = code / 255.0;
                let light = if v > 0.04045 { f64::powf((v + 0.055) / 1.055, 2.4) } else { v / 12.92 };
                (0..3).for_each(|i| xyz[i] += part[i] * light);
            }
            let f = |t: f64| if t > 216.0 / 24389.0 { t.powf(1.0 / 3.0) } else { (24389.0 / 27.0 * t + 16.0) / 116.0 };
            let [x, y, z] = [f(xyz[0] / 95.047), f(xyz[1] / 100.0), f(xyz[2] / 108.883)];
            [116.0 * y - 16.0, 500.0 * x - 500.0 * y, 200.0 * y - 200.0 * z]
        };
        let (p, q) = (coordinates(a), coordinates(b));
        ((0..3).map(|i| (p[i] - q[i]) * (p[i] - q[i])).sum::<f64>().sqrt(), p[0].max(q[0]))
    }
    /// The slow way: every pixel is painted, and each pair of neighbouring rows is compared in the 40 places.
    #[test]
    fn prop_frame_seam() {
        let (mut r, mut good, mut bad, mut left) = (Rng(5), 0, 0, 0);
        for round in 0..600 {
            let base = [r.range(20.0, 235.0), r.range(20.0, 235.0), r.range(20.0, 235.0)].map(f64::round);
            let ops: Vec<Op> = (0..2 + r.below(4))
                .map(|k| {
                    let paint = base.map(|v| (v + r.range(-14.0, 14.0)).round().clamp(0.0, 255.0));
                    let alpha = if k > 0 && r.below(3) == 0 { r.range(0.1, 0.9) } else { 1.0 };
                    let (y, wide) = (if k == 0 { 0.0 } else { r.below(150) as f64 }, k == 0 || r.below(3) > 0);
                    let (x, w) = if wide { (0.0, 100.0) } else { (r.below(60) as f64, 5.0 + r.below(90) as f64) };
                    let h = if k == 0 { 200.0 } else { 4.0 + r.below(180) as f64 };
                    Op { alpha, ..fill("", [x, y, w, h], [paint[0], paint[1], paint[2], 1.0]) }
                })
                .collect();
            let mut pixels = vec![([0.0; 3], false); 100 * 200];
            for o in &ops {
                let [x, y, w, h] = o.bbox;
                let Some(Paint::Solid(c)) = o.paint else { unreachable!() };
                let back = x == 0.0 && w == 100.0 && (y + h).min(200.0) - y >= 40.0;
                for row in y as usize..((y + h) as usize).min(200) {
                    for col in x as usize..((x + w) as usize).min(100) {
                        let p = &mut pixels[row * 100 + col];
                        (0..3).for_each(|i| p.0[i] += (c[i] - p.0[i]) * o.alpha);
                        if o.alpha >= 0.5 {
                            p.1 = back;
                        }
                    }
                }
            }
            let (mut line, mut close) = (false, false);
            for row in 1..=100 {
                let mut n = 0;
                for k in 0..PROBES {
                    let col = (k * 5 + 2) / 2; // the middle of 2.5 px: 1.25, 3.75, ...
                    let (a, b) = (pixels[(row - 1) * 100 + col], pixels[row * 100 + col]);
                    if !a.1 || !b.1 {
                        continue;
                    }
                    let (d, light) = slow_difference(a.0, b.0);
                    let need = if light < 25.0 { 5.0 } else { 3.5 };
                    close |= (d - need).abs() < 0.02 || (d - 11.0).abs() < 0.02 || (light - 25.0).abs() < 0.02;
                    n += (d >= need && d <= 11.0) as usize;
                }
                line |= n >= 34;
            }
            if close {
                left += 1;
                continue;
            }
            let got = go(&frames(|_| ops.clone()));
            assert_eq!(!got.findings.is_empty(), line, "round {round}: {ops:?}\n{got:?}");
            if line {
                bad += 1
            } else {
                good += 1
            }
        }
        println!("frame.seam: {good} good and {bad} bad films, {left} left out");
        assert!(good > 100 && bad > 100 && left < 60, "{good} {bad} {left}");
    }
}
