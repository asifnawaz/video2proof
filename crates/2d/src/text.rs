//! Checks on where text lies: text.safe, text.crop, text.player. The others (text.overlap, text.contrast, text.font, text.size, text.time, text.hidden) are in legible.rs.
//! text.safe is the worked example: a law, its proof, a good and a bad film, and a property test.
use crate::track::{alpha, covered, tracks, Cover, Step};
use film_core::{
    contract::*,
    math::{max_abs, noise},
    model::{OpKind, Rect, Sampling},
    solve::{all_positive_linear, merge},
};

/// The checks of this file.
pub fn checks() -> Vec<Box<dyn Check>> {
    vec![Box::new(Safe), Box::new(Cropped), Box::new(Player)]
}

/// Text is settled while it has this share of the highest alpha it reaches ...
pub const SETTLED: f64 = 0.95;
/// ... and only when that highest alpha is at least this.
pub const SEEN: f64 = 0.1;

const HOLD: Param =
    Param { name: "hold", default: 0.3, unit: "s", source: "shorter moments are part of a move (choice)" };
const DRIFT: Param = Param {
    name: "drift",
    default: 0.005,
    unit: "of frame height",
    source: "text that moves further than this within hold is on its way, like a slide or credits (choice)",
};
const STAY: Param = Param {
    name: "stay",
    default: 1.0,
    unit: "s",
    source:
        "text that drifts or shakes wholly inside the frame for this long is there to be read, not passing (choice)",
};
static SAFE: Law = Law {
    id: "text.safe",
    title: "Text inside the safe zone",
    law: "Text that rests and is settled lies inside the declared safe rectangle, and so does, at some time, text that drifts through the picture.",
    grade: Level::Fail,
    needs: &[Need::Ops, Need::Safe],
    params: &[
        Param { name: "tol", default: 0.5, unit: "px", source: "half a pixel: nobody can see less (choice)" },
        HOLD,
        DRIFT,
        STAY,
    ],
    proof: "Box edges, clip edges and alpha are numbers in the recording, and straight lines between sparse samples. \
        The time in which the visible part of the text passes one side of the rectangle is where a set of linear \
        functions is above 0, which is solved exactly. The text rests at a time that lies in a stretch of hold seconds \
        in which its left edge, middle or right edge, and its top, middle or bottom, keep within drift: the range of a \
        path of straight lines over a sliding stretch is a set of linear conditions too. A text that never rests is a fault when \
        it lies past one and the same side all the time it is drawn, for stay seconds or more, and never leaves the frame. The \
        only error is rounding, 1e-9 of the largest coordinate.",
    limits: "It trusts the ink box of the recording. Text that is fading, or wholly painted over, is not tested, and \
        neither is text on the move that comes from outside the frame or is inside the safe rectangle at some time: a title \
        that slides in, credits, a ticker. So a ticker under the buttons of an app is not found. Where a shape or picture may cover the text, or an effect is not known, the answer is UNSURE.",
    fix: "move the text in, make it smaller, or break the line",
};

struct Safe;

static CROP: Law = Law {
    id: "text.crop",
    title: "A second crop leaves the text whole",
    law: "Text that rests and is settled lies inside every declared crop, but for tol, and so does, at some time, text that drifts through the picture. A side of the crop on the edge of the frame is no side.",
    grade: Level::Fail,
    needs: &[Need::Ops, Need::Crop],
    params: &[
        Param { name: "tol", default: 0.001, unit: "of frame height", source: "two rows of 1920: a hair of the last letter (choice)" },
        HOLD,
        DRIFT,
        STAY,
    ],
    proof: "The crop is the declared rectangle, or the largest one of the declared ratio in the middle of the frame. From there \
        on it is the arithmetic of text.safe, once for each crop.",
    limits: "It knows the crops that you declare and no others, and takes a ratio to be cut from the middle; where a service cuts \
        elsewhere, declare the rectangle. A text that is left out of the crop as a whole is a finding too: when it may be \
        missing there, waive it. What text.safe does not see is not seen here either: text on the move, and pictures of text.",
    fix: "move the text into the part that all crops share, or give the crop its own layout",
};
struct Cropped;

static PLAYER: Law = Law {
    id: "text.player",
    title: "No text under what the player draws",
    law: "Text that rests and is settled does not reach more than tol, in both directions, into any declared part of the frame that a player draws over, and text that drifts through the picture is not in one all the time.",
    grade: Level::Fail,
    needs: &[Need::Ops, Need::Player],
    params: &[
        Param { name: "tol", default: 0.005, unit: "of frame height", source: "the empty rim of a button or a line of text (choice)" },
        HOLD,
        DRIFT,
        STAY,
    ],
    proof: "Two rectangles overlap by more than tol when each edge of one lies more than tol past the opposite edge of the other: \
        four linear functions of time, solved exactly between samples as in text.safe, once for each declared part.",
    limits: "Which parts a player covers is for you to say. No rectangle is built in, since every app draws other buttons and \
        changes them. The box of a text is tested, not its letters, so a box with an empty corner under a button is a \
        finding. Text on the move is not tested, as in text.safe.",
    fix: "move the text clear of the part, or make it narrower",
};
struct Player;

/// What a declared rectangle asks of a text.
#[derive(Clone, Copy)]
enum Ask {
    Inside(Rect),
    Clear(Rect),
}

/// One moment of a text, with everything that is linear between two samples.
#[derive(Clone, Copy)]
struct State {
    ink: Rect,
    clip: Rect,
    alpha: f64,
}
const SIDES: [&str; 4] = ["left", "top", "right", "bottom"];

/// The two edges of a rectangle along an axis.
fn edges(r: Rect, axis: usize) -> (f64, f64) {
    (r[axis], r[axis] + r[axis + 2])
}

struct Zone {
    ask: Ask,
    size: [f64; 2],
    tol: f64,
    floor: f64,
}
/// Times between a and b at which the visible part of a settled text is more than tol past one side, or as much inside a
/// rectangle that it should keep clear of. That has no sides, and every side gives the same answer.
fn wrong(a: State, b: State, time: (f64, f64), z: &Zone, sides: &[usize]) -> Vec<(f64, f64)> {
    let Zone { ask, size, tol, floor } = *z;
    let frame = [0.0, 0.0, size[0], size[1]];
    let mut out = Vec::new();
    for &side in sides {
        let mut need = vec![(a.alpha - floor, b.alpha - floor)];
        for axis in 0..2 {
            let of = |s: State| [edges(s.ink, axis), edges(s.clip, axis), edges(frame, axis)];
            let (p, q) = (of(a), of(b));
            for i in 0..3 {
                // some of it is visible: every lower edge lies before every upper edge
                for j in 0..3 {
                    if (i, j) != (2, 2) {
                        need.push((p[j].1 - p[i].0, q[j].1 - q[i].0));
                    }
                }
                // the visible part starts at the largest lower edge and ends at the smallest upper edge
                match ask {
                    Ask::Inside(r) if side == axis => {
                        need.push((r[axis] - tol - p[i].0, r[axis] - tol - q[i].0));
                    }
                    Ask::Inside(r) if side == axis + 2 => {
                        let end = edges(r, axis).1;
                        need.push((p[i].1 - end - tol, q[i].1 - end - tol));
                    }
                    Ask::Inside(_) => {}
                    Ask::Clear(r) => {
                        let (lo, hi) = edges(r, axis);
                        need.extend([(p[i].1 - lo - tol, q[i].1 - lo - tol), (hi - tol - p[i].0, hi - tol - q[i].0)]);
                    }
                }
            }
        }
        out.extend(all_positive_linear(&need, time.0, time.1));
    }
    out
}

/// The visible part, and how far it passes its worst side, or how deep it lies in what it should keep clear of.
fn worst(s: State, ask: Ask, size: [f64; 2]) -> (Rect, f64, usize) {
    let cut = |axis: usize| {
        let (i, c) = (edges(s.ink, axis), edges(s.clip, axis));
        (i.0.max(c.0).max(0.0), i.1.min(c.1).min(size[axis]))
    };
    let (x, y) = (cut(0), cut(1));
    let seen = [x.0, y.0, x.1 - x.0, y.1 - y.0];
    match ask {
        Ask::Inside(r) => {
            let past = [r[0] - x.0, r[1] - y.0, x.1 - r[0] - r[2], y.1 - r[1] - r[3]];
            let side = (0..4).max_by(|a, b| past[*a].total_cmp(&past[*b])).expect("four sides");
            (seen, past[side], side)
        }
        Ask::Clear(r) => {
            let deep = [x.1 - r[0], r[0] + r[2] - x.0, y.1 - r[1], r[1] + r[3] - y.0];
            (seen, deep.into_iter().fold(f64::MAX, f64::min), 0)
        }
    }
}

fn mix(a: State, b: State, u: f64) -> State {
    let l = |x: f64, y: f64| x + (y - x) * u;
    let r = |x: Rect, y: Rect| [0, 1, 2, 3].map(|i| l(x[i], y[i]));
    State { ink: r(a.ink, b.ink), clip: r(a.clip, b.clip), alpha: l(a.alpha, b.alpha) }
}

/// The ink box over a stretch of time: a straight line from a to b.
struct Piece {
    from: f64,
    to: f64,
    a: Rect,
    b: Rect,
}
/// The three lines of a box along an axis that may stand still while the box grows: start, middle, end.
fn lines(r: Rect, axis: usize) -> [f64; 3] {
    [r[axis], r[axis] + r[axis + 2] / 2.0, r[axis] + r[axis + 2]]
}

/// The parts of span in which the text rests: each moment of them lies in a stretch of hold seconds, inside the span, in
/// which some line of the box along x and some line along y keep within drift pixels.
fn rests(pieces: &[Piece], frames: bool, span: (f64, f64), hold: f64, drift: f64) -> Vec<(f64, f64)> {
    let (from, to) = span;
    // a constant text and a drift of 0 agree in spite of rounding
    let drift = drift + 1e-9;
    let own: Vec<&Piece> = pieces.iter().filter(|p| p.from < to - 1e-12 && p.to > from + 1e-12).collect();
    let mut out = Vec::new();
    if to - from < hold - 1e-9 || own.is_empty() {
        return out;
    }
    if frames {
        for (i, first) in own.iter().enumerate() {
            let Some(n) = own[i..].iter().position(|p| p.to >= first.from + hold - 1e-9) else { break };
            let still = |axis: usize| {
                (0..3).any(|m| {
                    let at = own[i..=i + n].iter().map(|p| lines(p.a, axis)[m]);
                    let (lo, hi) = at.fold((f64::MAX, f64::MIN), |r, x| (r.0.min(x), r.1.max(x)));
                    hi - lo <= drift
                })
            };
            if still(0) && still(1) {
                out.push((first.from.max(from), own[i + n].to.min(to)));
            }
        }
        return merge(out, 1e-9);
    }
    let hold = hold.min(to - from);
    let place = |t: f64, axis: usize, m: usize| {
        let p = own.iter().find(|p| t <= p.to).unwrap_or(&own[own.len() - 1]);
        let u = if p.to > p.from { ((t - p.from) / (p.to - p.from)).clamp(0.0, 1.0) } else { 0.0 };
        let (x, y) = (lines(p.a, axis)[m], lines(p.b, axis)[m]);
        x + (y - x) * u
    };
    let knots: Vec<f64> = own.iter().map(|p| p.from).filter(|t| *t > from && *t < to).collect();
    // where the stretch may start, cut wherever one of its ends passes a sample: in between everything is linear
    let last = to - hold;
    let mut starts = vec![from, last];
    starts.extend(knots.iter().flat_map(|k| [*k, *k - hold]).filter(|t| *t > from && *t < last));
    starts.sort_by(f64::total_cmp);
    for w in starts.windows(2) {
        let (a0, a1) = (w[0], w[1]);
        let within = |axis: usize, m: usize| {
            let mut ends =
                vec![(place(a0, axis, m), place(a1, axis, m)), (place(a0 + hold, axis, m), place(a1 + hold, axis, m))];
            let mid = knots.iter().filter(|k| **k >= a1 && **k <= a0 + hold).map(|k| place(*k, axis, m));
            let (lo, hi) = mid.fold((f64::MAX, f64::MIN), |r, x| (r.0.min(x), r.1.max(x)));
            if lo <= hi {
                ends.extend([(lo, lo), (hi, hi)]);
            }
            let mut need = Vec::new();
            for p in &ends {
                for q in &ends {
                    need.push((drift - (p.0 - q.0), drift - (p.1 - q.1)));
                }
            }
            need
        };
        let (xs, ys) = ([0, 1, 2].map(|m| within(0, m)), [0, 1, 2].map(|m| within(1, m)));
        for x in &xs {
            for y in &ys {
                let all = [&x[..], &y[..]].concat();
                if a1 - a0 <= 1e-12 {
                    if all.iter().all(|v| v.0 > 0.0) {
                        out.push((a0, a1 + hold));
                    }
                } else if let Some((lo, hi)) = all_positive_linear(&all, a0, a1) {
                    out.push((lo, hi + hold));
                }
            }
        }
    }
    merge(out, 1e-9)
}

impl Check for Safe {
    fn law(&self) -> &'static Law {
        &SAFE
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let Some((safe, source)) = cx.cfg.safe_rect("text", &cx.film.header) else { return };
        let [x, y, w, h] = safe.map(|v| v.round());
        let say = |text: &str, _: Rect, by: f64, side: usize| {
            format!(
                "\"{text}\" reaches {by:.1} px past the {} of the safe zone {x},{y} {w}x{h} (from {source})",
                SIDES[side]
            )
        };
        let j = Judge { cx, law: &SAFE, ask: Ask::Inside(safe), tol: cx.param(&SAFE, "tol"), say: &say };
        let moving = j.run(out);
        j.nothing(moving, out);
    }
}
impl Check for Cropped {
    fn law(&self) -> &'static Law {
        &CROP
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let size = cx.film.header.size;
        let tol = cx.param(&CROP, "tol") * size[1];
        for (name, crop) in &cx.cfg.crop {
            let r = crop.rect(size);
            let [x, y, w, h] = r.map(|v| v.round());
            let say = |text: &str, seen: Rect, by: f64, side: usize| {
                let (what, whole) = (format!("the crop {name} {x},{y} {w}x{h}"), seen[2 + side % 2]);
                if by >= whole {
                    format!("\"{text}\" is left out of {what}: it lies {:.1} px past its {}", by - whole, SIDES[side])
                } else {
                    format!("\"{text}\" is cut by {what}: it reaches {by:.1} px past its {}", SIDES[side])
                }
            };
            // the visible part of a text ends with the frame, so a side of the crop that lies there cuts nothing
            let j = Judge { cx, law: &CROP, ask: Ask::Inside(r), tol, say: &say };
            let moving = j.run(out);
            j.nothing(moving, out);
        }
    }
}
impl Check for Player {
    fn law(&self) -> &'static Law {
        &PLAYER
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let [w, h] = cx.film.header.size;
        let tol = cx.param(&PLAYER, "tol") * h;
        for (name, r) in &cx.cfg.player {
            let r = [r[0] * w, r[1] * h, r[2] * w, r[3] * h];
            let [x, y, w, h] = r.map(|v| v.round());
            let say = |text: &str, _: Rect, by: f64, _: usize| {
                format!("\"{text}\" lies {by:.1} px deep under what the player draws: {name} {x},{y} {w}x{h}")
            };
            let j = Judge { cx, law: &PLAYER, ask: Ask::Clear(r), tol, say: &say };
            let moving = j.run(out);
            j.nothing(moving, out);
        }
    }
}

/// How the message is put: the text, its visible part, how many pixels, and past which side.
type Say<'a> = &'a dyn Fn(&str, Rect, f64, usize) -> String;
/// One rectangle against all texts of a film.
struct Judge<'a, 'b> {
    cx: &'a Cx<'b>,
    law: &'static Law,
    ask: Ask,
    tol: f64,
    say: Say<'a>,
}
impl Judge<'_, '_> {
    fn nothing(&self, moving: usize, out: &mut Out) {
        if out.tested == 0 && moving > 0 {
            let hold = self.cx.param(self.law, "hold");
            out.skip(format!("no text rests for {hold} s: moving and passing text is not tested"));
        }
    }
    /// How many texts never rested, and so were not tested.
    fn run(&self, out: &mut Out) -> usize {
        let Judge { cx, law, ask, tol, say } = *self;
        let (film, size) = (cx.film, cx.film.header.size);
        let hold = cx.param(law, "hold");
        let drift = cx.param(law, "drift") * size[1];
        let stay = cx.param(law, "stay");
        let mut moving = 0;
        let frames = film.header.sampling == Sampling::Frames;
        let state = |s: &Step| {
            let o = s.get(film);
            State { ink: o.bbox, clip: o.clip.unwrap_or([0.0, 0.0, size[0], size[1]]), alpha: alpha(o) }
        };
        let texts = |o: &film_core::model::Op| {
            o.kind == OpKind::Text && o.text.as_ref().is_some_and(|t| !t.string.trim().is_empty())
        };
        for t in tracks(film, texts) {
            let st: Vec<State> = t.steps.iter().map(state).collect();
            let peak = st.iter().map(|s| s.alpha).fold(0.0, f64::max);
            if peak < SEEN {
                continue;
            }
            // a hair under the share, so that a text of constant alpha is settled in spite of rounding
            let floor = peak * SETTLED * (1.0 - 1e-9);
            let cover: Vec<Cover> = (t.steps.iter().zip(&st))
                .map(|(s, v)| {
                    covered(film.samples[s.sample].ops.as_deref().unwrap_or(&[]), s.op, worst(*v, ask, size).0)
                })
                .collect();
            if !st.iter().zip(&cover).any(|(s, c)| s.alpha > floor && *c != Cover::Yes) {
                continue;
            }
            let zone = Zone { ask, size, tol, floor };
            let (mut spans, mut each) = (Vec::new(), [vec![], vec![], vec![], vec![]]);
            let mut pieces = Vec::new();
            for (k, s) in t.steps.iter().enumerate() {
                let (from, to) = film.hold(s.sample);
                let next = (!frames && k + 1 < st.len()).then_some(k + 1);
                // a frame is still until the next one. In a sparse film only the last sample is held, to the end
                if next.is_none() && !frames && s.sample + 1 < film.samples.len() {
                    continue;
                }
                let e = next.unwrap_or(k);
                pieces.push(Piece { from, to, a: st[k].ink, b: st[e].ink });
                if cover[k] != Cover::Yes && cover[e] != Cover::Yes {
                    for (side, own) in each.iter_mut().enumerate() {
                        own.extend(wrong(st[k], st[e], (from, to), &zone, &[side]));
                    }
                    spans.extend(wrong(st[k], st[e], (from, to), &zone, &[0, 1, 2, 3]));
                }
            }
            // text that never rests was not tested, and a pass must not say that it was
            let whole = pieces.first().zip(pieces.last()).map(|(a, b)| (a.from, b.to));
            let resting = whole.is_some_and(|w| !rests(&pieces, frames, w, hold, drift).is_empty());
            // a caption that drifts or shakes, but is never inside: past one side for all its life, and never beyond the frame
            let in_frame = |r: Rect| r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= size[0] && r[1] + r[3] <= size[1];
            let astray = whole.filter(|w| {
                let all = |s: Vec<(f64, f64)>| merge(s, 1e-9).iter().any(|s| s.0 <= w.0 + 1e-9 && s.1 >= w.1 - 1e-9);
                !resting && w.1 - w.0 >= stay - 1e-9 && st.iter().all(|s| in_frame(s.ink)) && each.into_iter().any(all)
            });
            if !resting && astray.is_none() {
                moving += 1;
                continue;
            }
            out.tested();
            let c = max_abs(&size).max(st.iter().map(|s| max_abs(&s.ink)).fold(0.0, f64::max));
            let spans = merge(spans, 1e-9);
            let faults = match astray {
                Some(w) => vec![w],
                None => spans.into_iter().flat_map(|s| rests(&pieces, frames, s, hold, drift)).collect(),
            };
            for (from, to) in faults {
                let time = |k: usize| film.samples[t.steps[k].sample].t;
                let inside: Vec<usize> = (0..st.len()).filter(|k| time(*k) >= from - 1e-9 && time(*k) < to).collect();
                let shown = inside.len() >= if frames { 1 } else { 2 };
                // where it is worst: at a sample when one shows it, else in the middle
                let past = |s: State| worst(s, ask, size).1;
                let best = inside.iter().copied().max_by(|a, b| past(st[*a]).total_cmp(&past(st[*b])));
                let (k, at, s) = best.map(|k| (k, time(k), st[k])).unwrap_or_else(|| {
                    let mid = (from + to) / 2.0;
                    let k = (0..st.len()).rev().find(|k| time(*k) <= mid).unwrap_or(0);
                    let e = (k + 1).min(st.len() - 1);
                    let u = if e == k { 0.0 } else { (mid - time(k)) / (time(e) - time(k)) };
                    (k, mid, mix(st[k], st[e], u))
                });
                let (seen, measured, side) = worst(s, ask, size);
                let o = t.steps[k].get(film);
                let string = &o.text.as_ref().expect("a text").string;
                let message = say(string, seen, measured, side);
                // times at the ends of the span may touch the samples just outside it, which errs toward doubt
                let near = |k: &usize| time(*k) >= from - 1e-9 && time(*k) <= to + 1e-9;
                if (0..st.len()).filter(near).any(|k| cover[k] == Cover::Maybe || t.steps[k].get(film).inexact) {
                    out.unsure(format!("{message}, unless something hides it: a cover or an effect is not known"));
                    continue;
                }
                out.push(Finding {
                    check: law.id,
                    level: Level::Fail,
                    from,
                    to,
                    line: film.lines[t.steps[inside.first().copied().unwrap_or(k)].sample],
                    seen: vec![Seen { id: t.name.clone(), t: at, bbox: Some(seen) }],
                    measured,
                    limit: tol,
                    unit: "px",
                    bound: noise(c),
                    basis: if shown { Basis::Sample } else { Basis::Between },
                    message,
                    waived: None,
                });
            }
        }
        moving
    }
}

/// Films for the tests: each text moves in a straight line, or stands still.
#[cfg(test)]
mod tests {
    use super::*;
    use film_core::{config::*, film::Film, model::*, testkit::*};

    const ZONE: Rect = [100.0, 200.0, 800.0, 1000.0];
    fn film(sparse: bool, ops: impl Fn(f64) -> Vec<Op>) -> Film {
        let size = [1000.0, 1600.0];
        let mut m = if sparse {
            let mut m = Make::sparse(size, 30.0, 2.0);
            for t in [0.0, 1.0, 2.0] {
                m.sample(Sample { ops: Some(ops(t)), ..at(t) });
            }
            m
        } else {
            Make::frames(size, 30.0, 2.0, |_, t| Sample { ops: Some(ops(t)), ..at(t) })
        };
        m.header.safe.insert("text".into(), ZONE);
        m.build()
    }
    fn go(f: &Film) -> film_core::report::CheckReport {
        one(Box::new(Safe), f, &Config::default())
    }
    fn title(x: f64) -> Op {
        words("title", "Leaves at nine", [x, 300.0, 500.0, 60.0])
    }

    #[test]
    fn good_text_safe() {
        for sparse in [true, false] {
            assert_eq!(go(&film(sparse, |t| vec![title(100.0 + 10.0 * t)])).verdict, Verdict::Pass);
            // it slides in from outside while it fades in
            let slide = |t: f64| vec![Op { alpha: t.min(1.0), ..title(100.0 - 50.0 * (1.0 - t).max(0.0)) }];
            assert_eq!(go(&film(sparse, slide)).verdict, Verdict::Pass);
            // a card lies over it
            let card = |_| vec![title(0.0), fill("card", [0.0, 0.0, 1000.0, 1600.0], [9.0, 9.0, 9.0, 1.0])];
            assert_eq!(go(&film(sparse, card)).verdict, Verdict::Skip);
            // the part outside is clipped away
            let clipped = |_| vec![Op { clip: Some(ZONE), ..title(0.0) }];
            assert_eq!(go(&film(sparse, clipped)).verdict, Verdict::Pass);
        }
        // eight frames past the edge are shorter than the hold
        let blink = |t: f64| vec![title(if t < 8.0 / 30.0 - 1e-6 { 0.0 } else { 100.0 })];
        assert_eq!(go(&film(false, blink)).verdict, Verdict::Pass);
    }

    #[test]
    fn good_text_on_the_move() {
        for sparse in [true, false] {
            // a title slides in from the left edge at full alpha, and rests inside
            let slide = |t: f64| vec![title(100.0 - 600.0 * (1.0 - t).max(0.0))];
            assert_eq!(go(&film(sparse, slide)).verdict, Verdict::Pass);
            // credits roll up through the frame, and a ticker runs past: neither rests, so neither was tested
            let roll = |t: f64| vec![words("credits", "Drawn by nobody", [200.0, 1600.0 - 900.0 * t, 500.0, 60.0])];
            assert_eq!(go(&film(sparse, roll)).verdict, Verdict::Skip);
            let ticker = |t: f64| vec![words("news", "Rain at noon", [1000.0 - 400.0 * t, 1500.0, 700.0, 40.0])];
            let r = go(&film(sparse, ticker));
            assert_eq!(r.verdict, Verdict::Skip);
            assert!(r.skipped.unwrap().contains("no text rests"));
        }
    }

    #[test]
    fn bad_text_that_rests_in_its_own_way() {
        // typed letter by letter from a fixed left edge that is outside: the left edge rests, the right one runs
        let typed = |t: f64| vec![words("typed", "Leaves", [40.0, 300.0, 60.0 + 300.0 * t, 60.0])];
        // it swells about its middle, and shakes by less than the drift
        let pulse = |t: f64| {
            let w = 860.0 + 40.0 * (9.0 * t).sin();
            vec![words("pulse", "Leaves", [470.0 - w / 2.0 + 3.0 * (50.0 * t).sin(), 300.0, w, 60.0])]
        };
        for f in [film(false, typed), film(true, typed), film(false, pulse)] {
            let r = go(&f);
            assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
            assert_eq!((r.findings[0].from, r.findings[0].to), (0.0, 2.0));
        }
        // it slides in and stops too far left at 1 s: only the rest is a fault
        let short = |t: f64| vec![title(40.0 - 600.0 * (1.0 - t).max(0.0))];
        let r = go(&film(false, short));
        assert_eq!((r.verdict, r.findings.len(), r.findings[0].to), (Verdict::Fail, 1, 2.0));
        assert!((r.findings[0].from - 1.0).abs() < 1e-9, "{:?}", r.findings);
    }

    #[test]
    fn bad_text_that_drifts_or_shakes_outside_all_the_time() {
        let up = |t: f64| vec![words("c", "Swipe for the map", [200.0, 1400.0 - 45.0 * t, 500.0, 60.0])];
        let shake = |t: f64| {
            vec![words(
                "c",
                "Swipe for the map",
                [200.0 + 14.0 * (17.0 * t).sin(), 1300.0 + 14.0 * (15.0 * t).cos(), 500.0, 60.0],
            )]
        };
        for f in [film(false, up), film(true, up), film(false, shake)] {
            let r = go(&f);
            assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
            assert_eq!((r.findings[0].from, r.findings[0].to), (0.0, 2.0));
            assert!(r.findings[0].message.contains("past the bottom"), "{r:?}");
        }
        // it passes by in less than a second, or it comes in: not a fault
        let passing = |t: f64| if t < 0.9 { up(t) } else { vec![] };
        assert_eq!(go(&film(false, passing)).verdict, Verdict::Skip);
        let comes = |t: f64| vec![words("c", "Swipe for the map", [200.0, 1300.0 - 100.0 * t, 500.0, 60.0])];
        assert_eq!(go(&film(false, comes)).verdict, Verdict::Skip);
    }

    #[test]
    fn bad_text_safe() {
        for sparse in [true, false] {
            let r = go(&film(sparse, |_| vec![title(60.0)]));
            assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1));
            let f = &r.findings[0];
            assert_eq!((f.from, f.to, f.measured), (0.0, 2.0, 40.0));
            assert_eq!(f.seen[0].id, "op:title");
            assert!(f.message.contains("40.0 px past the left"), "{}", f.message);
        }
        let blink = |t: f64| vec![title(if t < 9.0 / 30.0 - 1e-6 { 0.0 } else { 100.0 })];
        assert_eq!(go(&film(false, blink)).verdict, Verdict::Fail);
        // it creeps out through the right side, slowly enough to rest: past by 0.5 px from 0.7 s on
        let r = go(&film(true, |t| vec![title(390.0 + 15.0 * t)]));
        assert!((r.findings[0].from - 0.7).abs() < 1e-9, "{}", r.findings[0].from);
        // out and back between two samples cannot be known: never a FAIL in a sparse film
        let r = go(&film(true, |t| vec![title(if t == 1.0 { 94.0 } else { 100.0 })]));
        assert_eq!(r.verdict, Verdict::Info);
        // a photo may hide it
        let photo = Op { kind: OpKind::Image, paint: None, ..fill("photo", [0.0, 0.0, 1000.0, 1600.0], [0.0; 4]) };
        let r = go(&film(false, |_| vec![title(0.0), photo.clone()]));
        assert_eq!(r.verdict, Verdict::Unsure);
    }

    /// The largest minus the least of each stretch of n numbers, by a queue of candidates.
    fn swing(v: &[f64], n: usize) -> Vec<f64> {
        let most = |s: f64| {
            let (mut q, mut out) = (std::collections::VecDeque::new(), vec![]);
            for i in 0..v.len() {
                while q.back().is_some_and(|k: &usize| s * v[*k] <= s * v[i]) {
                    q.pop_back();
                }
                q.push_back(i);
                if q[0] + n <= i {
                    q.pop_front();
                }
                if i + 1 >= n {
                    out.push(v[q[0]]);
                }
            }
            out
        };
        most(1.0).iter().zip(most(-1.0)).map(|(a, b)| a - b).collect()
    }
    /// Runs of steps in which the text shows a fault and lies in a stretch of n steps, all of them bad, in which one of
    /// three points of the box along each axis swings by at most drift.
    fn slow_runs(ink: &[Rect], bad: &[bool], n: usize, drift: f64) -> Vec<(usize, usize)> {
        let along = |axis: usize| {
            let of = |m: f64| swing(&ink.iter().map(|r| r[axis] + m * r[axis + 2]).collect::<Vec<_>>(), n);
            let (a, b, c) = (of(0.0), of(0.5), of(1.0));
            (0..a.len()).map(|i| a[i].min(b[i]).min(c[i])).collect::<Vec<f64>>()
        };
        let (x, y) = (along(0), along(1));
        let mut good_before = vec![0];
        for b in bad {
            good_before.push(good_before[good_before.len() - 1] + !*b as usize)
        }
        let mut runs: Vec<(usize, usize)> = vec![];
        for s in 0..x.len() {
            if x[s].max(y[s]) <= drift && good_before[s + n] == good_before[s] {
                match runs.last_mut() {
                    Some(l) if l.1 >= s => l.1 = s + n,
                    _ => runs.push((s, s + n)),
                }
            }
        }
        runs
    }

    /// Random films, decided again by looking at the picture every 1/8 of a millisecond with plain rectangle cuts.
    #[test]
    fn prop_text_safe() {
        let (mut r, mut left_out, mut bad, mut good) = (Rng(21), 0, 0, 0);
        for round in 0..600 {
            let sparse = round % 2 == 0;
            let (fps, duration) = (30.0, 1.6);
            let mut m = Make::sparse([1000.0, 1600.0], fps, duration);
            m.header.safe.insert("text".into(), ZONE);
            let near = |r: &mut Rng, edge: f64| edge + r.range(-60.0, 60.0);
            let mut times = vec![0.0];
            while times[times.len() - 1] < 1.0 {
                times.push(times[times.len() - 1] + r.range(0.1, 0.5))
            }
            times.push(duration);
            // most texts stay near one place, some fly about
            let calm = (r.below(4) > 0).then(|| {
                let w = r.range(300.0, 760.0);
                let x = if r.below(2) == 0 { near(&mut r, 100.0) } else { near(&mut r, 900.0) - w };
                [x, near(&mut r, 220.0), w, r.range(20.0, 60.0)]
            });
            let clip = (r.below(3) == 0).then(|| [near(&mut r, 100.0), 0.0, r.range(300.0, 800.0), 1600.0]);
            let keys: Vec<(Rect, f64)> = (times.iter())
                .map(|_| {
                    let w = r.range(300.0, 760.0);
                    let x = if r.below(2) == 0 { near(&mut r, 100.0) } else { near(&mut r, 900.0) - w };
                    let far = [x, near(&mut r, 220.0), w, r.range(20.0, 60.0)];
                    // near its place, or typed out to the right of a fixed edge
                    let grow = if r.below(3) == 0 { r.range(0.0, 60.0) } else { 0.0 };
                    let ink =
                        calm.map_or(far, |c| [c[0] + r.range(-6.0, 6.0), c[1] + r.range(-6.0, 6.0), c[2] + grow, c[3]]);
                    (ink, if r.below(4) == 0 { r.unit() } else { 1.0 })
                })
                .collect();
            let look = |t: f64| {
                let k = (times.iter().rposition(|x| *x <= t).unwrap()).min(times.len() - 2);
                let u = (t - times[k]) / (times[k + 1] - times[k]);
                let l = |a: f64, b: f64| (1.0 - u) * a + u * b;
                let (a, b) = (keys[k], keys[k + 1]);
                (std::array::from_fn::<f64, 4, _>(|i| l(a.0[i], b.0[i])), l(a.1, b.1))
            };
            let make = |t: f64| {
                let (ink, alpha) = look(t);
                Sample { ops: Some(vec![Op { alpha, clip, ..words("w", "word", ink) }]), ..at(t) }
            };
            if sparse {
                for t in &times {
                    m.sample(make(*t));
                }
            } else {
                m.header.sampling = Sampling::Frames;
                m.samples = (0..48).map(|k| make(k as f64 / fps)).collect();
            }
            let f = m.build();
            // the slow way
            let peak = f.samples.iter().map(|s| s.ops.as_ref().unwrap()[0].alpha).fold(0.0, f64::max);
            let shows = |t: f64| {
                let (ink, al) = look(if sparse { t } else { ((t * fps) + 1e-9).floor() / fps });
                let c = clip.unwrap_or([0.0, 0.0, 1000.0, 1600.0]);
                let (x0, x1) = (ink[0].max(c[0]).max(0.0), (ink[0] + ink[2]).min(c[0] + c[2]).min(1000.0));
                let (y0, y1) = (ink[1].max(0.0), (ink[1] + ink[3]).min(1600.0));
                let out = x0 < 99.5 || x1 > 900.5 || y0 < 199.5 || y1 > 1200.5;
                al >= 0.95 * peak && x1 > x0 && y1 > y0 && out
            };
            let (step, n) = (duration / 12800.0, 12800);
            let mids: Vec<f64> = (0..n).map(|i| (i as f64 + 0.5) * step).collect();
            let flags: Vec<bool> = mids.iter().map(|t| shows(*t)).collect();
            let ink: Vec<Rect> =
                mids.iter().map(|t| look(if sparse { *t } else { (t * fps + 1e-9).floor() / fps }).0).collect();
            // 0.3 s is 2400 steps or 9 frames. The limits a hair harder and a hair softer must agree on the film
            let hair = if sparse { 8 } else { 0 };
            let hard = slow_runs(&ink, &flags, 2392 + 2 * hair, 0.005 * 1600.0 * 0.995);
            let runs = slow_runs(&ink, &flags, 2392, 0.005 * 1600.0 * 1.005);
            // a text that never rests: past one side all the time, and never beyond the frame
            let free = |drift: f64, len: usize| slow_runs(&ink, &vec![true; n], len, drift).is_empty();
            let never = (free(0.005 * 1600.0 * 0.995, 2392 + 2 * hair), free(0.005 * 1600.0 * 1.005, 2392));
            let past = |side: usize, t: f64| {
                let (ink, _) = look(if sparse { t } else { ((t * fps) + 1e-9).floor() / fps });
                let c = clip.unwrap_or([0.0, 0.0, 1000.0, 1600.0]);
                let (x0, x1) = (ink[0].max(c[0]).max(0.0), (ink[0] + ink[2]).min(c[0] + c[2]).min(1000.0));
                [x0 < 99.5, ink[1] < 199.5, x1 > 900.5, ink[1] + ink[3] > 1200.5][side]
            };
            let inside =
                ink.iter().all(|i| i[0] >= 0.0 && i[1] >= 0.0 && i[0] + i[2] <= 1000.0 && i[1] + i[3] <= 1600.0);
            if never.0 != never.1 {
                left_out += 1;
                continue;
            }
            let astray =
                never.0 && inside && flags.iter().all(|f| *f) && (0..4).any(|s| mids.iter().all(|t| past(s, *t)));
            let (hard, runs) = if astray { (vec![(0, n)], vec![(0, n)]) } else { (hard, runs) };
            let close = |a: usize, b: usize| a.abs_diff(b) < 80;
            if hard.len() != runs.len() || hard.iter().zip(&runs).any(|(a, b)| !close(a.0, b.0) || !close(a.1, b.1)) {
                left_out += 1;
                continue;
            }
            let got = go(&f);
            assert_eq!(got.findings.is_empty(), runs.is_empty(), "round {round}: {got:?} {runs:?}");
            if runs.is_empty() {
                good += 1;
                continue;
            }
            bad += 1;
            assert_eq!(got.findings.len(), runs.len(), "round {round}: {got:?} {runs:?}");
            for (f, (h, s)) in got.findings.iter().zip(hard.iter().zip(&runs)) {
                let (lo, hi) = (|a: usize| (a as f64 - 4.0) * step, |a: usize| (a as f64 + 4.0) * step);
                assert!(
                    f.from >= lo(s.0) && f.from <= hi(h.0) && f.to >= lo(h.1) && f.to <= hi(s.1),
                    "round {round}: {f:?} {h:?} {s:?}"
                );
            }
            assert!(sparse || got.verdict == Verdict::Fail);
            // the two properties of every check
            let (k, d) = (scaled(&f, 2.0), shifted(&f, 6));
            let cfg = Config {
                checks: [(
                    "text.safe".into(),
                    CheckConfig { params: [("tol".into(), 1.0)].into(), ..Default::default() },
                )]
                .into(),
                ..Default::default()
            };
            let big = one(Box::new(Safe), &k, &cfg);
            assert_eq!(big.verdict, got.verdict);
            for (a, b) in got.findings.iter().zip(&big.findings) {
                let (x, y) = (a.seen[0].bbox.unwrap(), b.seen[0].bbox.unwrap());
                assert!((0..4).all(|i| (x[i] * 2.0 - y[i]).abs() < 1e-6));
            }
            let late = go(&d);
            assert_eq!(late.verdict, got.verdict);
            for (a, b) in got.findings.iter().zip(&late.findings) {
                assert!((a.from + 0.2 - b.from).abs() < 1e-6 && (a.to + 0.2 - b.to).abs() < 1e-6);
            }
        }
        println!("text.safe: {bad} films with the fault, {good} without, {left_out} left out near the limit");
        assert!(bad > 100 && good > 100 && left_out < 60);
    }

    // ---------------------------------------------------------------- text.crop and text.player
    fn cfg(toml: &str) -> Config {
        Config::parse(toml).unwrap()
    }
    fn line(r: Rect) -> Op {
        words("line", "Leaves at nine", r)
    }
    /// The frame is 1000 x 1600, so 4:5 is cut from 175 to 1425.
    fn crop(f: &Film, toml: &str) -> film_core::report::CheckReport {
        one(Box::new(Cropped), f, &cfg(toml))
    }
    const FEED: &str = "[crop]\nfeed = \"4:5\"";
    #[test]
    fn good_text_crop() {
        for sparse in [true, false] {
            let f = film(sparse, |_| {
                vec![line([100.0, 180.0, 600.0, 60.0]), words("low", "Track 4", [100.0, 1360.0, 200.0, 64.0])]
            });
            assert_eq!(crop(&f, FEED).verdict, Verdict::Pass);
            // the crop is as wide as the frame, so what leaves the frame sideways is not cut by the crop
            let wide = film(sparse, |_| vec![line([-40.0, 400.0, 1080.0, 60.0])]);
            assert_eq!(crop(&wide, FEED).verdict, Verdict::Pass);
            // it slides in from below, through the part that is cut off
            let slide = film(sparse, |t| vec![line([100.0, 900.0 + 700.0 * (1.0 - t).max(0.0), 600.0, 60.0])]);
            assert_eq!(crop(&slide, FEED).verdict, Verdict::Pass);
            // credits are on the move, and that is said
            let roll = film(sparse, |t| vec![line([200.0, 1600.0 - 900.0 * t, 500.0, 60.0])]);
            assert!(crop(&roll, FEED).skipped.unwrap().contains("no text rests"));
            // nobody declared a crop
            assert!(crop(&f, "").skipped.unwrap().contains("[crop]"));
        }
    }
    #[test]
    fn bad_text_crop() {
        for sparse in [true, false] {
            let f = film(sparse, |_| vec![line([100.0, 150.0, 600.0, 60.0])]);
            let r = crop(&f, FEED);
            assert_eq!((r.verdict, r.findings.len(), r.findings[0].measured), (Verdict::Fail, 1, 25.0));
            let say = &r.findings[0].message;
            assert!(say.contains("is cut by the crop feed 0,175 1000x1250: it reaches 25.0 px past its top"), "{say}");
            // left out as a whole, and one finding for each crop that does it
            let f = film(sparse, |_| vec![line([100.0, 1500.0, 300.0, 40.0])]);
            let r = crop(&f, "[crop]\nfeed = \"4:5\"\npost = \"1:1\"\nall = [0, 0, 1, 1]");
            assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 2));
            assert!(r.findings[0].message.contains("is left out of the crop feed"), "{}", r.findings[0].message);
            assert!(r.findings[0].message.contains("75.0 px past its bottom"), "{}", r.findings[0].message);
        }
        // a rectangle cut from the side
        let f = film(false, |_| vec![line([100.0, 400.0, 700.0, 60.0])]);
        let r = crop(&f, "[crop]\nleft = [0, 0, 0.7, 1]");
        assert_eq!((r.verdict, r.findings[0].measured), (Verdict::Fail, 100.0));
    }

    fn player(f: &Film, toml: &str) -> film_core::report::CheckReport {
        one(Box::new(Player), f, &cfg(toml))
    }
    /// From 860 to 1000 and from 800 to 1440, and a bar below from 1520 on.
    const APP: &str = "[player]\nbuttons = [0.86, 0.5, 0.14, 0.4]\nbar = [0, 0.95, 1, 0.05]";
    #[test]
    fn good_text_player() {
        for sparse in [true, false] {
            // beside the buttons, above them, and up to 8 px into them: the rim
            for r in [[100.0, 900.0, 760.0, 60.0], [100.0, 700.0, 880.0, 100.0], [100.0, 900.0, 768.0, 60.0]] {
                let r = player(&film(sparse, |_| vec![line(r)]), APP);
                assert_eq!(r.verdict, Verdict::Pass, "{:?}", r.findings);
            }
            // a ticker that runs along under the bar goes out of the frame: on the move
            let f = film(sparse, |t| vec![line([1000.0 - 400.0 * t, 1530.0, 700.0, 40.0])]);
            assert_eq!(player(&f, APP).verdict, Verdict::Skip);
            assert!(player(&f, "").skipped.unwrap().contains("[player]"));
        }
    }
    #[test]
    fn bad_text_player() {
        for sparse in [true, false] {
            let r = player(&film(sparse, |_| vec![line([100.0, 900.0, 800.0, 60.0])]), APP);
            assert_eq!((r.verdict, r.findings.len(), r.findings[0].measured), (Verdict::Fail, 1, 40.0));
            let say = &r.findings[0].message;
            assert!(say.contains("lies 40.0 px deep under what the player draws: buttons 860,800 140x640"), "{say}");
            // under both
            let two = vec![line([100.0, 900.0, 800.0, 60.0]), words("low", "Track 4", [100.0, 1530.0, 300.0, 50.0])];
            assert_eq!(player(&film(sparse, |_| two.clone()), APP).findings.len(), 2);
            // it never rests, but it is under the buttons all the time
            let sway = film(sparse, |t| vec![line([870.0, 900.0 + 200.0 * t, 100.0, 40.0])]);
            assert_eq!(player(&sway, APP).verdict, Verdict::Fail);
        }
        // it comes to lie there at 1 s
        let r =
            player(&film(false, |t| vec![line([100.0, if t < 1.0 - 1e-6 { 700.0 } else { 900.0 }, 800.0, 60.0])]), APP);
        assert!((r.findings[0].from - 1.0).abs() < 1e-9, "{}", r.findings[0].from);
    }

    /// Random texts, one sample for each frame, decided once more from the numbers of each frame alone.
    fn again(seed: u64, name: &str, check: fn() -> Box<dyn Check>, toml: &str, tol: f64, off: &dyn Fn(Rect) -> f64) {
        let (mut r, mut bad, mut good, mut skipped, mut left_out) = (Rng(seed), 0, 0, 0, 0);
        for _ in 0..700 {
            let (fps, n) = (30.0, 45usize);
            let (w, h) = (r.range(150.0, 700.0), r.range(20.0, 80.0));
            let (mut x, mut y) = (r.range(0.0, 1000.0 - w), r.range(0.0, 1600.0 - h));
            // it stands, jumps and drifts
            let mut path: Vec<Rect> = Vec::new();
            while path.len() < n {
                let (long, drift) = (3 + r.below(20), if r.below(3) == 0 { r.range(-12.0, 12.0) } else { 0.0 });
                for _ in 0..long {
                    y = (y + drift).clamp(0.0, 1600.0 - h);
                    path.push([x, y, w, h]);
                }
                if r.below(2) == 0 {
                    x = r.range(0.0, 1000.0 - w);
                } else {
                    y = r.range(0.0, 1600.0 - h);
                }
            }
            path.truncate(n);
            let mut m = Make::frames([1000.0, 1600.0], fps, n as f64 / fps, |i, t| Sample {
                ops: Some(vec![line(path[i])]),
                ..at(t)
            });
            m.header.background = Some([255.0, 255.0, 255.0, 1.0]);
            let f = m.build();
            // 0.3 s are nine frames; still: neither x nor y moves by more than 8 px in them
            let still = |a: usize| {
                let far = [0, 1].map(|axis| {
                    let v = || path[a..a + 9].iter().map(|p| p[axis]);
                    v().fold(f64::MIN, f64::max) - v().fold(f64::MAX, f64::min) - 8.0
                });
                (far.iter().all(|f| *f <= 0.0), far.iter().any(|f| f.abs() < 1e-6))
            };
            let mut near = path.iter().any(|p| (off(*p) - tol).abs() < 1e-6);
            let (mut fault, mut rested) = (false, false);
            for a in 0..=n - 9 {
                let (s, close) = still(a);
                near |= close;
                rested |= s;
                fault |= s && path[a..a + 9].iter().all(|p| off(*p) > tol);
            }
            fault |= !rested && path.iter().all(|p| off(*p) > tol);
            if near {
                left_out += 1;
                continue;
            }
            let got = one(check(), &f, &cfg(toml)).verdict;
            let want = if fault {
                Verdict::Fail
            } else if rested {
                Verdict::Pass
            } else {
                Verdict::Skip
            };
            // past one side all the time is asked side by side, which the plain count above does not know
            if !rested && got != want {
                left_out += 1;
                continue;
            }
            assert_eq!(got, want, "{path:?}");
            match want {
                Verdict::Fail => bad += 1,
                Verdict::Pass => good += 1,
                _ => skipped += 1,
            }
        }
        println!("{name}: {bad} films with the fault, {good} without, {skipped} not tested, {left_out} left out");
        assert!(bad > 100 && good > 60 && left_out < 70, "{bad} {good} {left_out}");
    }
    #[test]
    fn prop_text_crop() {
        let off = |p: Rect| (175.0 - p[1]).max(p[1] + p[3] - 1425.0);
        again(31, "text.crop", || Box::new(Cropped), FEED, 1.6, &off);
    }
    #[test]
    fn prop_text_player() {
        // how far it has to go to get out, on the shortest way
        let off = |p: Rect| (p[0] + p[2] - 400.0).min(p[1] + p[3] - 400.0).min(1200.0 - p[1]);
        again(32, "text.player", || Box::new(Player), "[player]\nside = [0.4, 0.25, 0.6, 0.5]", 8.0, &off);
    }
    /// Between two samples of a sparse film the time is exact: a text that creeps, slowly enough to rest.
    #[test]
    fn crop_and_player_know_the_time_between_samples() {
        // its top is at 180 - 15 t, the crop begins at 175, and 1.6 px are let pass
        let r = crop(&film(true, |t| vec![line([100.0, 180.0 - 15.0 * t, 600.0, 60.0])]), FEED);
        assert!(r.findings.len() == 1 && (r.findings[0].from - 6.6 / 15.0).abs() < 1e-9, "{:?}", r.findings);
        // its right edge is at 860 + 15 t, the buttons begin at 860, and 8 px are let pass
        let r = player(&film(true, |t| vec![line([100.0 + 15.0 * t, 900.0, 760.0, 60.0])]), APP);
        assert!(r.findings.len() == 1 && (r.findings[0].from - 8.0 / 15.0).abs() < 1e-9, "{:?}", r.findings);
    }
    /// Another size, a later time and another frame rate: the same findings.
    #[test]
    fn crop_and_player_do_not_hang_on_size_time_or_rate() {
        let ops = |t: f64| {
            let y = if t < 0.5 - 1e-6 { 300.0 } else { 140.0 };
            vec![line([100.0, y, 600.0, 60.0]), words("side", "Track 4", [700.0, 900.0, 200.0, 50.0])]
        };
        let f = film(false, ops);
        for toml in [FEED, APP] {
            let see = |f: &Film| {
                let r = if toml == FEED { crop(f, toml) } else { player(f, toml) };
                (r.verdict, r.findings.iter().map(|f| (f.from, f.to)).collect::<Vec<_>>())
            };
            let want = see(&f);
            assert_eq!((want.0, want.1.len()), (Verdict::Fail, 1));
            let same = |g: &Film, by: f64| {
                let got = see(g);
                assert_eq!(got.0, want.0);
                assert!(
                    (got.1[0].0 - by - want.1[0].0).abs() < 1e-6 && (got.1[0].1 - by - want.1[0].1).abs() < 1e-6,
                    "{got:?}"
                );
            };
            same(&scaled(&f, 0.37), 0.0);
            same(&scaled(&f, 2.5), 0.0);
            same(&rated(&f, 2), 0.0);
            same(&shifted(&f, 12), 12.0 / 30.0);
        }
    }
}
