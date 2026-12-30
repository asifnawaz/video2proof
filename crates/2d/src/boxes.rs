//! Checks on declared boxes: box.frame, box.size, box.hidden, box.opaque, box.apart, box.inside, box.contact.
//! A box is the region of an operation: its box cut by its clip. An operation reference covers every operation with
//! that id, and a subject is the union of their regions. Rectangles move in straight lines between samples, so the
//! faults are decided exactly; a fault that rests on one sample only (box.hidden) is decided at the samples.
use crate::{
    geom::*,
    shape::{is_round, Sheet},
    track::tracks,
};
use film_core::{
    contract::*,
    film::Film,
    math::max_abs,
    model::{Framing, Op, Rect},
};

/// The checks of this file.
pub fn checks() -> Vec<Box<dyn Check>> {
    vec![
        Box::new(InFrame),
        Box::new(MinSize),
        Box::new(Shows),
        Box::new(Opaque),
        Box::new(Apart),
        Box::new(Inside),
        Box::new(Contact),
    ]
}

fn op_id(r: &str) -> Option<&str> {
    r.strip_prefix("op:")
}
/// Does any of sample s overlap the window [from, to) of an intent line?
fn in_window(film: &Film, s: usize, from: Option<f64>, to: Option<f64>) -> bool {
    let (a, b) = film.hold(s);
    from.is_none_or(|f| b > f || (a == b && a >= f)) && to.is_none_or(|t| a < t || (a == b && a <= t + 1e-9))
}
/// The operations of sample s with this id; the drawn ones unless all.
fn parts<'a>(film: &'a Film, s: usize, id: &str, all: bool) -> Vec<(usize, &'a Op)> {
    let ops = film.samples[s].ops.as_deref().unwrap_or(&[]);
    ops.iter().enumerate().filter(|(_, o)| o.id.as_deref() == Some(id) && (all || drawn(o))).collect()
}
/// the union of the regions
fn union_of(p: &[(usize, &Op)]) -> Option<Rect> {
    p.iter().filter_map(|(_, o)| region(o)).reduce(join)
}
/// Runs of samples in which the subject has some region, inside its window.
fn subject_runs(film: &Film, id: &str, from: Option<f64>, to: Option<f64>) -> Vec<Vec<usize>> {
    runs(film, |s| in_window(film, s, from, to) && union_of(&parts(film, s, id, false)).is_some())
}
/// does any operation of the subject carry an effect that was not written down?
fn shaky(film: &Film, s: usize, id: &str) -> bool {
    parts(film, s, id, true).iter().any(|p| p.1.inexact)
}
fn scale_of(film: &Film, boxes: &[Rect]) -> f64 {
    max_abs(&film.header.size).max(boxes.iter().map(|b| max_abs(b)).fold(0.0, f64::max))
}
fn seen(id: &str, t: f64, b: Rect) -> Seen {
    Seen { id: format!("op:{id}"), t, bbox: Some(b) }
}
fn rect_text(r: Rect) -> String {
    format!("{:.0},{:.0} {:.0}x{:.0}", r[0], r[1], r[2], r[3])
}
fn px(x: f64) -> String {
    format!("{x:.1}")
}

// ---------------------------------------------------------------- box.frame
static FRAME: Law = Law {
    id: "box.frame",
    title: "A declared subject is in the frame",
    law: "A subject declared frame any shows some of itself inside the frame, and one declared frame whole stays wholly inside it.",
    grade: Level::Fail,
    needs: &[Need::Ops, Need::Intent],
    params: &[Param { name: "tol", default: 0.5, unit: "px", source: "half a pixel: nobody can see less (choice)" }],
    proof: "The region of the subject (its boxes cut by their clips, joined) moves in straight lines between samples, so each \
        edge is a linear function of time. A fault is a side where the box lies past the frame by more than tol, which is \
        where a linear function is above 0. That is solved exactly; the only error is rounding, 1e-9 of the largest coordinate.",
    limits: "The subject is the union of the regions of its operations: with frame any, a subject made of far apart parts may \
        be counted as in frame while no part is. A subject that is not drawn at all is not tested.",
    fix: "move the subject into the frame, or declare that it may leave: leave frame out of the subject",
};
struct InFrame;
impl Check for InFrame {
    fn law(&self) -> &'static Law {
        &FRAME
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let (film, tol) = (cx.film, cx.param(&FRAME, "tol"));
        let [w, h] = film.header.size;
        for sub in &film.intent.subjects {
            let (Some(id), Some(mode)) = (op_id(&sub.of), sub.frame) else { continue };
            for run in subject_runs(film, id, sub.from, sub.to) {
                out.tested();
                let boxes: Vec<Rect> =
                    run.iter().map(|s| union_of(&parts(film, *s, id, false)).expect("a region")).collect();
                // Any: the overlap with the frame along an axis is under tol. Whole: past a side by more than tol.
                let sides = |b: Rect| match mode {
                    Framing::Any => [tol - x1(b), tol - (w - b[0]), tol - y1(b), tol - (h - b[1])],
                    Framing::Whole => [-tol - b[0], x1(b) - w - tol, -tol - b[1], y1(b) - h - tol],
                };
                let vals: Vec<Terms> = boxes.iter().map(|b| sides(*b).iter().map(|v| vec![*v]).collect()).collect();
                let names = ["left", "right", "top", "bottom"];
                let worst = |k: usize| {
                    let s = sides(boxes[k]);
                    let i = (0..4).max_by(|a, b| s[*a].total_cmp(&s[*b])).expect("four sides");
                    (i, s[i])
                };
                let bad = |k: usize| worst(k).1;
                let case = |k: usize| {
                    let (i, v) = worst(k);
                    let (measured, message) = match mode {
                        Framing::Any => (
                            tol - v,
                            format!(
                                "\"{id}\" lies wholly outside the frame, beyond its {} edge ({} px of it inside)",
                                names[i],
                                px(tol - v)
                            ),
                        ),
                        Framing::Whole => (
                            v + tol,
                            format!(
                                "\"{id}\" reaches {} px past the {} edge of the frame and was declared whole",
                                px(v + tol),
                                names[i]
                            ),
                        ),
                    };
                    Case { measured, seen: vec![seen(id, film.samples[run[k]].t, boxes[k])], message }
                };
                let e = Emit {
                    film,
                    law: &FRAME,
                    run: &run,
                    hold: 0.0,
                    scale: scale_of(film, &boxes),
                    limit: tol,
                    unit: "px",
                    level: Level::Fail,
                };
                e.spans(out, &within(fault_spans(film, &run, &vals), sub.from, sub.to), &bad, &case, &|k| {
                    shaky(film, run[k], id)
                });
            }
        }
    }
}

// ---------------------------------------------------------------- box.size
static SIZE: Law = Law {
    id: "box.size",
    title: "A declared subject is big enough",
    law: "A subject declared with min_height is at least that share of the frame height tall, in the part that is in the frame.",
    grade: Level::Fail,
    needs: &[Need::Ops, Need::Intent],
    params: &[Param { name: "tol", default: 0.5, unit: "px", source: "half a pixel: nobody can see less (choice)" }],
    proof: "The height in the frame is the least of four linear functions of time (its own height and the distances from \
        each edge to the far edge of the frame), so being under the limit is a union of linear conditions, solved exactly. \
        A subject that is not in the frame is left to box.frame. The limit is the user's own number.",
    limits: "Only the height is tested, not the width. The subject is the union of the regions of its operations.",
    fix: "make the subject larger, or lower min_height if it may be small",
};
struct MinSize;
impl Check for MinSize {
    fn law(&self) -> &'static Law {
        &SIZE
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let (film, tol) = (cx.film, cx.param(&SIZE, "tol"));
        let [w, h] = film.header.size;
        for sub in &film.intent.subjects {
            let (Some(id), Some(share)) = (op_id(&sub.of), sub.min_height) else { continue };
            let want = share * h;
            for run in subject_runs(film, id, sub.from, sub.to) {
                out.tested();
                let boxes: Vec<Rect> =
                    run.iter().map(|s| union_of(&parts(film, *s, id, false)).expect("a region")).collect();
                let vis = |b: Rect| [b[3], y1(b), h - b[1], h];
                let vals: Vec<Terms> = boxes
                    .iter()
                    .map(|b| {
                        let inf = [x1(*b) - tol, w - b[0] - tol, y1(*b) - tol, h - b[1] - tol];
                        vis(*b)
                            .iter()
                            .map(|c| {
                                let mut t = inf.to_vec();
                                t.push(want - tol - c);
                                t
                            })
                            .collect()
                    })
                    .collect();
                let height = |k: usize| vis(boxes[k]).into_iter().fold(f64::MAX, f64::min);
                let case = |k: usize| Case {
                    measured: height(k),
                    seen: vec![seen(id, film.samples[run[k]].t, boxes[k])],
                    message: format!(
                        "\"{id}\" is {} px tall in the frame, and at least {} px ({} of the frame height) was declared",
                        px(height(k)),
                        px(want),
                        share
                    ),
                };
                let e = Emit {
                    film,
                    law: &SIZE,
                    run: &run,
                    hold: 0.0,
                    scale: scale_of(film, &boxes),
                    limit: want,
                    unit: "px",
                    level: Level::Fail,
                };
                e.spans(
                    out,
                    &within(fault_spans(film, &run, &vals), sub.from, sub.to),
                    &|k| want - height(k),
                    &case,
                    &|k| shaky(film, run[k], id),
                );
            }
        }
    }
}

// ---------------------------------------------------------------- box.hidden
static HIDDEN: Law = Law {
    id: "box.hidden",
    title: "A declared subject is not hidden",
    law: "A subject declared with min_visible shows at least that share of its area in the frame, not painted over by later operations.",
    grade: Level::Fail,
    needs: &[Need::Ops, Need::Intent],
    params: &[],
    proof: "Every shape is cut into rectangles that it covers and small ones that its outline crosses, finer where the share comes \
        near the limit. The frame is cut along all their edges, and a cell is hidden when a later opaque operation (a fill or image \
        with alpha 1 everywhere, normal blend, no unknown effect) covers it. What an outline crosses, and what a layer of \
        unknown paint may hide, is not counted as hidden, so a fault can only be real. The limit is the user's own number.",
    limits: "Decided at the samples, a sample holding until the next. A subject that is a line, or has an effect that could not \
        be written down, gives UNSURE. A translucent cover does not hide.",
    fix: "move the subject out from under what covers it, or draw the cover first",
};
struct Shows;
impl Check for Shows {
    fn law(&self) -> &'static Law {
        &HIDDEN
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let frame = [0.0, 0.0, film.header.size[0], film.header.size[1]];
        for sub in &film.intent.subjects {
            let (Some(id), Some(min)) = (op_id(&sub.of), sub.min_visible) else { continue };
            for run in subject_runs(film, id, sub.from, sub.to) {
                out.tested();
                let mut sheet = Sheet::new(film.samples[run[0]].ops.as_deref().unwrap_or(&[]));
                let mut share: Vec<Option<(f64, f64)>> = Vec::with_capacity(run.len());
                for s in &run {
                    let was = sheet.version;
                    sheet.turn(film.samples[*s].ops.as_deref().unwrap_or(&[]));
                    if let (true, Some(same)) = (sheet.version == was, share.last().copied()) {
                        share.push(same);
                        continue;
                    }
                    let idx: Vec<usize> = parts(film, *s, id, false).iter().map(|p| p.0).collect();
                    let look = |fine| visible(&sheet, &idx, frame, fine).map(|v| (v.0, v.1));
                    let coarse = look(TILES);
                    let unclear = coarse.is_some_and(|v| v.0 < min && (v.1 >= min || v.1 - v.0 > 0.02));
                    share.push(if unclear { look(FINE) } else { coarse });
                }
                let inside = |k: usize| {
                    union_of(&parts(film, run[k], id, false)).and_then(|r| meet(r, frame)).unwrap_or([0.0; 4])
                };
                if (0..run.len()).any(|k| share[k].is_none() && inside(k)[2] > 0.0) {
                    out.unsure(format!("\"{id}\" is a line, or has an effect that is not in the film, so how much of it is seen is not known"));
                }
                let mut said: Vec<String> = Vec::new();
                for k in (0..run.len()).filter(|k| share[*k].is_some_and(|s| s.0 < min && s.1 >= min)) {
                    let ops = film.samples[run[k]].ops.as_deref().unwrap_or(&[]);
                    let idx: Vec<usize> = parts(film, run[k], id, false).iter().map(|p| p.0).collect();
                    let why = may_hide(ops, &idx, inside(k));
                    if !said.contains(&why) {
                        let (lo, hi) = share[k].unwrap_or((0.0, 1.0));
                        out.unsure(format!(
                            "\"{id}\" shows between {:.0} and {:.0} percent of itself at {:.2} s, and {:.0} percent was declared: {why}",
                            lo * 100.0,
                            hi * 100.0,
                            film.samples[run[k]].t,
                            min * 100.0
                        ));
                        said.push(why);
                    }
                }
                let flags: Vec<bool> = share.iter().map(|s| s.is_some_and(|s| s.1 < min)).collect();
                let spans: Vec<(f64, f64)> =
                    within(flag_spans(film, &run, &flags).iter().map(|s| (s.0, s.1)).collect(), sub.from, sub.to);
                let boxes: Vec<Rect> =
                    run.iter().map(|s| union_of(&parts(film, *s, id, false)).expect("a region")).collect();
                let most = |k: usize| share[k].map_or(1.0, |s| s.1);
                let case = |k: usize| Case {
                    measured: most(k),
                    seen: vec![seen(id, film.samples[run[k]].t, boxes[k])],
                    message: format!(
                        "\"{id}\" shows at most {:.0} percent of itself, and at least {:.0} percent was declared",
                        most(k) * 100.0,
                        min * 100.0
                    ),
                };
                let e = Emit {
                    film,
                    law: &HIDDEN,
                    run: &run,
                    hold: 0.0,
                    scale: 1.0,
                    limit: min,
                    unit: "share",
                    level: Level::Fail,
                };
                e.spans(out, &spans, &|k| min - most(k), &case, &|_| false);
            }
        }
    }
}

// ---------------------------------------------------------------- box.opaque
static OPAQUE: Law = Law {
    id: "box.opaque",
    title: "A declared subject is not see-through",
    law: "The most opaque operation of a subject declared opaque has an alpha of at least 0.95, except for moments shorter than hold.",
    grade: Level::Fail,
    needs: &[Need::Ops, Need::Intent],
    params: &[
        Param { name: "alpha", default: 0.95, unit: "alpha", source: "below this a background shows through (choice)" },
        Param { name: "hold", default: 0.3, unit: "s", source: "a fade in or out is shorter than this (choice)" },
    ],
    proof: "The alpha of an operation is its own alpha times the alpha of its paint, a linear function of time between \
        samples. A fault is every operation of the subject under the limit, where linear functions are all above 0: exact. \
        For a gradient the largest stop counts, for an unknown paint the alpha of the operation alone, so a fault is real.",
    limits: "The alpha of the operations is tested, not what is under them: a subject over a similar colour may be see-through \
        and pass. Operations that are not drawn (alpha 0) count as see-through.",
    fix: "raise the alpha, or declare the subject without opaque if the fade is meant",
};
struct Opaque;
impl Check for Opaque {
    fn law(&self) -> &'static Law {
        &OPAQUE
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let (film, limit, hold) = (cx.film, cx.param(&OPAQUE, "alpha"), cx.param(&OPAQUE, "hold"));
        for sub in &film.intent.subjects {
            let (Some(id), true) = (op_id(&sub.of), sub.opaque) else { continue };
            let run_set = runs(film, |s| in_window(film, s, sub.from, sub.to) && !parts(film, s, id, true).is_empty());
            for run in run_set {
                out.tested();
                let alphas: Vec<Vec<f64>> = run
                    .iter()
                    .map(|s| parts(film, *s, id, true).iter().map(|p| alpha_range(p.1).1).collect())
                    .collect();
                let vals: Vec<Terms> = alphas.iter().map(|a| vec![a.iter().map(|v| limit - v).collect()]).collect();
                let best = |k: usize| alphas[k].iter().copied().fold(0.0, f64::max);
                let boxes: Vec<Rect> = run
                    .iter()
                    .map(|s| parts(film, *s, id, true).iter().map(|p| p.1.bbox).reduce(join).expect("an operation"))
                    .collect();
                let case = |k: usize| Case {
                    measured: best(k),
                    seen: vec![seen(id, film.samples[run[k]].t, boxes[k])],
                    message: format!(
                        "\"{id}\" has an alpha of {:.2} at most, and was declared opaque (at least {limit})",
                        best(k)
                    ),
                };
                let e =
                    Emit { film, law: &OPAQUE, run: &run, hold, scale: 1.0, limit, unit: "alpha", level: Level::Fail };
                e.spans(
                    out,
                    &within(fault_spans(film, &run, &vals), sub.from, sub.to),
                    &|k| limit - best(k),
                    &case,
                    &|k| shaky(film, run[k], id),
                );
            }
        }
    }
}

// ---------------------------------------------------------------- box.apart
static APART: Law = Law {
    id: "box.apart",
    title: "A declared pair does not overlap",
    law: "Two operations declared apart do not enter each other by more than tol.",
    grade: Level::Fail,
    needs: &[Need::Ops, Need::Intent],
    params: &[Param { name: "tol", default: 0.5, unit: "px", source: "half a pixel: nobody can see less (choice)" }],
    proof: "Every drawn operation of one id is paired with every drawn operation of the other. Two rectangles enter each \
        other by the smaller of their overlaps along x and along y; each overlap is the least of four linear functions of \
        time, so the fault is a set of linear conditions, solved exactly. Shapes with one convex ring are tested by \
        separating axes at the samples. The only error is rounding.",
    limits: "A ring that is not convex, or several rings, is not tested, and a ring is tested only at samples of a film of \
        frames, and only to INFO (it has no property test against a second method). An operation is its box cut by its clip, so a thin diagonal shape counts as its whole box unless it has a ring. Two that nearly touch do not overlap; a tol under 0 asks for a gap, so -10 wants 10 px between them. A text over a thing is not seen when nobody declared the two apart.",
    fix: "move one of them away, or end one of them before the other arrives",
};
struct Apart;
fn poly(o: &Op) -> Option<Vec<[f64; 2]>> {
    if o.rings.is_some() {
        return convex(o);
    }
    let b = region(o).unwrap_or([o.bbox[0], o.bbox[1], 0.0, 0.0]);
    Some(vec![[b[0], b[1]], [x1(b), b[1]], [x1(b), y1(b)], [b[0], y1(b)]])
}
/// Pairs of drawn operations with the ids a and b, each followed over the samples both exist in, inside a window.
fn pairs<'a>(
    film: &'a Film,
    a: &str,
    b: &str,
    from: Option<f64>,
    to: Option<f64>,
) -> Vec<(Vec<usize>, Vec<&'a Op>, Vec<&'a Op>)> {
    let (ta, tb) = (
        tracks(film, |o| o.id.as_deref() == Some(a) && drawn(o)),
        tracks(film, |o| o.id.as_deref() == Some(b) && drawn(o)),
    );
    let mut out = Vec::new();
    for x in &ta {
        for y in &tb {
            let lo = x.steps[0].sample.max(y.steps[0].sample);
            let hi = x.steps[x.steps.len() - 1].sample.min(y.steps[y.steps.len() - 1].sample);
            let run: Vec<usize> = (lo..=hi.max(lo)).filter(|s| *s <= hi && in_window(film, *s, from, to)).collect();
            if run.is_empty() {
                continue;
            }
            let get = |t: &crate::track::Track| -> Vec<&'a Op> {
                run.iter().map(|s| t.steps[*s - t.steps[0].sample].get(film)).collect()
            };
            out.push((run.clone(), get(x), get(y)));
        }
    }
    out
}
impl Check for Apart {
    fn law(&self) -> &'static Law {
        &APART
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let frames = film.header.sampling == film_core::model::Sampling::Frames;
        for p in &film.intent.apart {
            let (Some(a), Some(b)) = (op_id(&p.a), op_id(&p.b)) else { continue };
            let tol = p.tol.unwrap_or_else(|| cx.param(&APART, "tol"));
            if a == b {
                continue;
            }
            for (run, oa, ob) in pairs(film, a, b, p.from, p.to) {
                let turned = oa.iter().chain(&ob).any(|o| o.rings.is_some());
                if oa.iter().chain(&ob).any(|o| o.rings.is_some() && o.clip.is_some()) {
                    out.unsure(format!("\"{a}\" and \"{b}\": a shape with a ring and a clip is not tested"));
                    continue;
                }
                if turned && !frames {
                    out.unsure(format!("\"{a}\" and \"{b}\": a shape with a ring is tested only in a film of frames"));
                    continue;
                }
                let (pa, pb): (Vec<_>, Vec<_>) =
                    (oa.iter().map(|o| poly(o)).collect(), ob.iter().map(|o| poly(o)).collect());
                if pa.iter().chain(&pb).any(|q| q.is_none()) {
                    out.unsure(format!("\"{a}\" and \"{b}\": a shape that is not convex is not tested"));
                    continue;
                }
                out.tested();
                let rect = |o: &Op| region(o).unwrap_or([o.bbox[0], o.bbox[1], 0.0, 0.0]);
                let vals: Vec<Terms> = if turned {
                    (0..run.len())
                        .map(|k| {
                            vec![vec![depth(pa[k].as_ref().expect("convex"), pb[k].as_ref().expect("convex")) - tol]]
                        })
                        .collect()
                } else {
                    (0..run.len())
                        .map(|k| {
                            let (u, v) = (rect(oa[k]), rect(ob[k]));
                            let mut t = Vec::new();
                            for axis in 0..2 {
                                let ((a0, a1), (b0, b1)) = (edges(u, axis), edges(v, axis));
                                t.extend([a1 - b0 - tol, b1 - a0 - tol, a1 - a0 - tol, b1 - b0 - tol]);
                            }
                            vec![t]
                        })
                        .collect()
                };
                let dep = |k: usize| depth(pa[k].as_ref().expect("convex"), pb[k].as_ref().expect("convex"));
                let boxes: Vec<(Rect, Rect)> = (0..run.len()).map(|k| (rect(oa[k]), rect(ob[k]))).collect();
                let case = |k: usize| Case {
                    measured: dep(k),
                    seen: vec![
                        seen(a, film.samples[run[k]].t, boxes[k].0),
                        seen(b, film.samples[run[k]].t, boxes[k].1),
                    ],
                    message: format!(
                        "\"{a}\" ({}) and \"{b}\" ({}) overlap by {} px, and were declared apart",
                        rect_text(boxes[k].0),
                        rect_text(boxes[k].1),
                        px(dep(k))
                    ),
                };
                let all: Vec<Rect> = boxes.iter().flat_map(|b| [b.0, b.1]).collect();
                let e = Emit {
                    film,
                    law: &APART,
                    run: &run,
                    hold: 0.0,
                    scale: scale_of(film, &all),
                    limit: tol,
                    unit: "px",
                    level: if turned { Level::Info } else { Level::Fail },
                };
                e.spans(out, &within(fault_spans(film, &run, &vals), p.from, p.to), &dep, &case, &|k| {
                    oa[k].inexact || ob[k].inexact
                });
            }
        }
    }
}

// ---------------------------------------------------------------- box.inside
static INSIDE: Law = Law {
    id: "box.inside",
    title: "A declared inner box stays in its outer box",
    law: "The operations of a stay inside the region of b, to within tol, while both are drawn.",
    grade: Level::Fail,
    needs: &[Need::Ops, Need::Intent],
    params: &[Param { name: "tol", default: 0.5, unit: "px", source: "half a pixel: nobody can see less (choice)" }],
    proof: "Each edge of the union of the regions of a, and of b, is a linear function of time between samples. A fault is an \
        edge of a that lies past the same edge of b by more than tol: a linear condition, solved exactly up to rounding.",
    limits: "The outer shape is its box, so a label inside the corner of a round card passes. Only the times when both are \
        drawn are tested.",
    fix: "move or shrink the inner box, or make the outer box larger",
};
struct Inside;
impl Check for Inside {
    fn law(&self) -> &'static Law {
        &INSIDE
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        for p in &film.intent.inside {
            let (Some(a), Some(b)) = (op_id(&p.a), op_id(&p.b)) else { continue };
            let tol = p.tol.unwrap_or_else(|| cx.param(&INSIDE, "tol"));
            let both = |s: usize| {
                in_window(film, s, p.from, p.to)
                    && union_of(&parts(film, s, a, false)).is_some()
                    && union_of(&parts(film, s, b, false)).is_some()
            };
            for run in runs(film, both) {
                out.tested();
                let boxes: Vec<(Rect, Rect)> = run
                    .iter()
                    .map(|s| {
                        (
                            union_of(&parts(film, *s, a, false)).expect("a region"),
                            union_of(&parts(film, *s, b, false)).expect("a region"),
                        )
                    })
                    .collect();
                let sides = |(i, o): (Rect, Rect)| {
                    [o[0] - i[0] - tol, x1(i) - x1(o) - tol, o[1] - i[1] - tol, y1(i) - y1(o) - tol]
                };
                let vals: Vec<Terms> = boxes.iter().map(|b| sides(*b).iter().map(|v| vec![*v]).collect()).collect();
                let names = ["left", "right", "top", "bottom"];
                let worst = |k: usize| {
                    let s = sides(boxes[k]);
                    let i = (0..4).max_by(|x, y| s[*x].total_cmp(&s[*y])).expect("four sides");
                    (i, s[i] + tol)
                };
                let case = |k: usize| {
                    let (i, past) = worst(k);
                    Case {
                        measured: past,
                        seen: vec![
                            seen(a, film.samples[run[k]].t, boxes[k].0),
                            seen(b, film.samples[run[k]].t, boxes[k].1),
                        ],
                        message: format!(
                            "\"{a}\" ({}) reaches {} px past the {} edge of \"{b}\" ({}), and was declared inside",
                            rect_text(boxes[k].0),
                            px(past),
                            names[i],
                            rect_text(boxes[k].1)
                        ),
                    }
                };
                let all: Vec<Rect> = boxes.iter().flat_map(|b| [b.0, b.1]).collect();
                let e = Emit {
                    film,
                    law: &INSIDE,
                    run: &run,
                    hold: 0.0,
                    scale: scale_of(film, &all),
                    limit: tol,
                    unit: "px",
                    level: Level::Fail,
                };
                e.spans(out, &within(fault_spans(film, &run, &vals), p.from, p.to), &|k| worst(k).1, &case, &|k| {
                    shaky(film, run[k], a) || shaky(film, run[k], b)
                });
            }
        }
    }
}

// ---------------------------------------------------------------- box.contact
static CONTACT: Law = Law {
    id: "box.contact",
    title: "A declared contact rests without sliding",
    law: "The lower edge of a lies on the upper edge of on, within gap, with a over it, and does not slide along it by more than slide, from the start to the end of the contact.",
    grade: Level::Fail,
    needs: &[Need::Ops, Need::Intent],
    params: &[
        Param { name: "gap", default: 1.0, unit: "px", source: "a pixel off the ground is seen (choice); the contact line may set its own" },
        Param { name: "slide", default: 1.0, unit: "px", source: "the same (choice); the contact line may set its own" },
        Param { name: "tol", default: 0.5, unit: "px", source: "half a pixel: how far a may stand beside on before it is not over it (choice)" },
    ],
    proof: "The lower edge of a, the upper edge of on and the sides of both are linear in time between samples, and the \
        landing position is the first sample of the contact. A box that changes its width keeps some point of its lower \
        edge in place, unless both of its sides move the same way: so a has slid by at least the smaller movement of its \
        sides, less the larger movement of the sides of on. Floating, sinking, standing beside and sliding are each a \
        set of linear conditions, solved exactly up to rounding. The offset of the contact line is added to the lower \
        edge of a.",
    limits: "A subject of several operations is joined into one box, whose edges are straight between samples only when the same operation stays at the edge: in a sparse film give each part its own id. Only flat tops: the top of on is the top of its box, so a hill or a slope is not tested. Standing on a surface \
        that tilts is not seen. A box that slides while it changes its width is told as the least it can have slid, which may be \
        nothing. A disc that moves along may roll or slide, and its outline looks the same in both cases: UNSURE, unless the contact \
        line sets slide to how far it may go. A walker that is meant to slide its feet should not be declared.",
    fix: "move a so that its lower edge meets the top of on, or end the contact before it lifts",
};
struct Contact;
impl Check for Contact {
    fn law(&self) -> &'static Law {
        &CONTACT
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        for c in &film.intent.contacts {
            let (Some(a), Some(on)) = (op_id(&c.a), op_id(&c.on)) else { continue };
            let gap = c.gap.unwrap_or_else(|| cx.param(&CONTACT, "gap"));
            let slide = c.slide.unwrap_or_else(|| cx.param(&CONTACT, "slide"));
            let tol = cx.param(&CONTACT, "tol");
            let both = |s: usize| {
                in_window(film, s, Some(c.from), Some(c.to))
                    && union_of(&parts(film, s, a, false)).is_some()
                    && union_of(&parts(film, s, on, false)).is_some()
            };
            for run in runs(film, both) {
                out.tested();
                let boxes: Vec<(Rect, Rect)> = run
                    .iter()
                    .map(|s| {
                        (
                            union_of(&parts(film, *s, a, false)).expect("a region"),
                            union_of(&parts(film, *s, on, false)).expect("a region"),
                        )
                    })
                    .collect();
                // the landing: the first sample at or after the start of the contact
                let land = run.iter().position(|s| film.samples[*s].t >= c.from - 1e-9).unwrap_or(0);
                let sole = |b: &(Rect, Rect)| y1(b.0) + c.offset - b.1[1];
                let all: Vec<Rect> = boxes.iter().flat_map(|b| [b.0, b.1]).collect();
                let scale = scale_of(film, &all);
                let time = |k: usize| film.samples[run[k]].t;
                let both_seen = |k: usize| vec![seen(a, time(k), boxes[k].0), seen(on, time(k), boxes[k].1)];
                // floating or sinking
                let g = |k: usize| sole(&boxes[k]);
                let vals: Vec<Terms> = boxes.iter().map(|b| vec![vec![sole(b) - gap], vec![-sole(b) - gap]]).collect();
                let e = Emit {
                    film,
                    law: &CONTACT,
                    run: &run,
                    hold: 0.0,
                    scale,
                    limit: gap,
                    unit: "px",
                    level: Level::Fail,
                };
                let case = |k: usize| Case {
                    measured: g(k).abs(),
                    seen: both_seen(k),
                    message: format!(
                        "\"{a}\" {} \"{on}\" by {} px, and was declared in contact (limit {} px)",
                        if g(k) > 0.0 { "sinks into" } else { "floats over" },
                        px(g(k).abs()),
                        px(gap)
                    ),
                };
                e.spans(
                    out,
                    &within(fault_spans(film, &run, &vals), Some(c.from), Some(c.to)),
                    &|k| g(k).abs(),
                    &case,
                    &|k| shaky(film, run[k], a) || shaky(film, run[k], on),
                );
                // not over it
                let beside = |b: &(Rect, Rect)| (b.1[0] - x1(b.0)).max(b.0[0] - x1(b.1));
                let vals: Vec<Terms> =
                    boxes.iter().map(|b| vec![vec![b.1[0] - x1(b.0) - tol], vec![b.0[0] - x1(b.1) - tol]]).collect();
                let e = Emit {
                    film,
                    law: &CONTACT,
                    run: &run,
                    hold: 0.0,
                    scale,
                    limit: tol,
                    unit: "px",
                    level: Level::Fail,
                };
                let case = |k: usize| Case {
                    measured: beside(&boxes[k]),
                    seen: both_seen(k),
                    message: format!(
                        "\"{a}\" stands {} px beside \"{on}\" and not over it, and was declared in contact",
                        px(beside(&boxes[k]))
                    ),
                };
                e.spans(
                    out,
                    &within(fault_spans(film, &run, &vals), Some(c.from), Some(c.to)),
                    &|k| beside(&boxes[k]),
                    &case,
                    &|k| shaky(film, run[k], a) || shaky(film, run[k], on),
                );
                // sliding
                // how far both sides of a went since the landing, against both sides of on; the least of them to the right,
                // and the least of them to the left
                let went = |k: usize| {
                    let sides = |now: Rect, then: Rect| [now[0] - then[0], x1(now) - x1(then)];
                    let (p, q) = (sides(boxes[k].0, boxes[land].0), sides(boxes[k].1, boxes[land].1));
                    [p[0] - q[0], p[0] - q[1], p[1] - q[0], p[1] - q[1]]
                };
                let d = |k: usize| {
                    let w = went(k);
                    w.iter().copied().fold(f64::MAX, f64::min).max(-w.iter().copied().fold(f64::MIN, f64::max)).max(0.0)
                };
                let vals: Vec<Terms> = (0..run.len())
                    .map(|k| vec![went(k).map(|x| x - slide).to_vec(), went(k).map(|x| -x - slide).to_vec()])
                    .collect();
                let e = Emit {
                    film,
                    law: &CONTACT,
                    run: &run,
                    hold: 0.0,
                    scale,
                    limit: slide,
                    unit: "px",
                    level: Level::Fail,
                };
                let case = |k: usize| {
                    Case {
                    measured: d(k),
                    seen: both_seen(k),
                    message: format!(
                        "\"{a}\" has slid {} px along \"{on}\" since it landed, and was declared in contact (limit {} px)",
                        px(d(k)),
                        px(slide)
                    ),
                }
                };
                let spans = within(fault_spans(film, &run, &vals), Some(c.from), Some(c.to));
                // the outline of a wheel that rolls and of one that slides are the same
                let round = run.iter().all(|s| {
                    let p = parts(film, *s, a, false);
                    !p.is_empty() && p.iter().all(|p| is_round(p.1))
                });
                if let (true, Some(s)) = (round, spans.first()) {
                    let far = (0..run.len()).map(d).fold(0.0, f64::max);
                    out.unsure(format!(
                        "\"{a}\" goes {} px along \"{on}\" from {:.2} s on: it is round, so whether it rolls or slides cannot be seen in its outline. If it may go that far, set slide on the contact",
                        px(far),
                        s.0
                    ));
                    continue;
                }
                e.spans(out, &spans, &d, &case, &|k| shaky(film, run[k], a) || shaky(film, run[k], on));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::*;
    use film_core::{
        config::Config,
        model::{Contact, Intent, Line, Pair, Sample, Subject},
        testkit::*,
    };

    const SIZE: [f64; 2] = [1000.0, 1600.0];
    fn red(id: &str, b: Rect) -> Op {
        fill(id, b, [200.0, 50.0, 50.0, 1.0])
    }
    /// frames, 30 a second for 2 s, with ops from the time
    fn still(i: Intent, ops: impl Fn(f64) -> Vec<Op>) -> Film {
        let mut m = Make::frames(SIZE, 30.0, 2.0, |_, t| Sample { ops: Some(ops(t)), ..at(t) });
        m.def(Line::Intent(i));
        m.build()
    }
    /// sparse, with samples at 0, 1 and 2 s
    fn sparse(i: Intent, ops: impl Fn(f64) -> Vec<Op>) -> Film {
        let mut m = Make::sparse(SIZE, 30.0, 2.0);
        m.def(Line::Intent(i));
        for t in [0.0, 1.0, 2.0] {
            m.sample(Sample { ops: Some(ops(t)), ..at(t) });
        }
        m.build()
    }
    fn go(c: Box<dyn Check>, f: &Film) -> film_core::report::CheckReport {
        one(c, f, &Config::default())
    }
    fn subj(of: &str) -> Subject {
        subject(of)
    }
    fn big(check: &str) -> Config {
        limits(check, &[("tol", 1.0), ("gap", 2.0), ("slide", 2.0)])
    }

    // ---------- box.frame
    #[test]
    fn good_box_frame() {
        let whole =
            Intent { subjects: vec![Subject { frame: Some(Framing::Whole), ..subj("op:s") }], ..Default::default() };
        let any =
            Intent { subjects: vec![Subject { frame: Some(Framing::Any), ..subj("op:s") }], ..Default::default() };
        for f in [
            still(whole.clone(), |t| vec![red("s", [100.0 + 100.0 * t, 300.0, 200.0, 200.0])]),
            sparse(whole, |t| vec![red("s", [100.0 + 100.0 * t, 300.0, 200.0, 200.0])]),
            // half out of the frame is still in frame, and a pixel of a tolerance is forgiven
            still(any.clone(), |_| vec![red("s", [-100.0, 300.0, 200.0, 200.0])]),
            sparse(any, |_| vec![red("s", [-100.0, 300.0, 200.0, 200.0])]),
        ] {
            assert_eq!(go(Box::new(InFrame), &f).verdict, Verdict::Pass);
        }
        let edge =
            Intent { subjects: vec![Subject { frame: Some(Framing::Whole), ..subj("op:s") }], ..Default::default() };
        assert_eq!(
            go(Box::new(InFrame), &still(edge, |_| vec![red("s", [-0.4, 0.0, 1000.8, 1600.0])])).verdict,
            Verdict::Pass
        );
        // no frame promise, no test
        let none = Intent { subjects: vec![subj("op:s")], ..Default::default() };
        assert_eq!(
            go(Box::new(InFrame), &still(none, |_| vec![red("s", [-900.0, 0.0, 100.0, 100.0])])).verdict,
            Verdict::Skip
        );
    }
    #[test]
    fn bad_box_frame() {
        let whole =
            Intent { subjects: vec![Subject { frame: Some(Framing::Whole), ..subj("op:s") }], ..Default::default() };
        for f in [
            still(whole.clone(), |_| vec![red("s", [-40.0, 300.0, 200.0, 200.0])]),
            sparse(whole.clone(), |_| vec![red("s", [-40.0, 300.0, 200.0, 200.0])]),
        ] {
            let r = go(Box::new(InFrame), &f);
            assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1));
            assert_eq!((r.findings[0].from, r.findings[0].to, r.findings[0].measured), (0.0, 2.0, 40.0));
            assert!(r.findings[0].message.contains("40.0 px past the left"), "{}", r.findings[0].message);
        }
        // it slides out through the right side from 1 s on
        let r = go(Box::new(InFrame), &sparse(whole, |t| vec![red("s", [700.0 + 200.0 * t, 300.0, 200.0, 200.0])]));
        assert!((r.findings[0].from - 0.5025).abs() < 1e-9, "{}", r.findings[0].from);
        // wholly outside
        let any =
            Intent { subjects: vec![Subject { frame: Some(Framing::Any), ..subj("op:s") }], ..Default::default() };
        let r = go(Box::new(InFrame), &still(any, |_| vec![red("s", [1100.0, 300.0, 200.0, 200.0])]));
        assert_eq!(r.verdict, Verdict::Fail);
        assert!(r.findings[0].message.contains("wholly outside"));
    }
    #[test]
    fn prop_box_frame() {
        let (mut r, mut good, mut bad, mut left) = (Rng(31), 0, 0, 0);
        for round in 0..300 {
            let (sparse, mode) = (round % 2 == 0, if round % 3 == 0 { Framing::Any } else { Framing::Whole });
            let a = Anim::random(&mut r, sparse, 1, &mut |r, _| {
                let (w, h) = (r.range(50.0, 300.0), r.range(50.0, 300.0));
                if r.below(10) < 7 {
                    vec![r.range(0.0, 700.0), r.range(0.0, 1300.0), w, h]
                } else {
                    vec![r.range(-400.0, 1300.0), r.range(-400.0, 1900.0), w, h]
                }
            });
            let i = Intent { subjects: vec![Subject { frame: Some(mode), ..subj("op:s") }], ..Default::default() };
            let f = a.film(
                SIZE,
                &|m| {
                    m.def(Line::Intent(i.clone()));
                },
                &|w| vec![red("s", [w[0][0], w[0][1], w[0][2], w[0][3]])],
            );
            let pred = |w: &[Vec<f64>]| {
                let b = &w[0];
                let (x1_, y1_) = (b[0] + b[2], b[1] + b[3]);
                match mode {
                    Framing::Any => x1_.min(1000.0) - b[0].max(0.0) < 0.5 || y1_.min(1600.0) - b[1].max(0.0) < 0.5,
                    Framing::Whole => b[0] < -0.5 || x1_ > 1000.5 || b[1] < -0.5 || y1_ > 1600.5,
                }
            };
            let Some(runs) = brute(&a, 0.0, &pred) else {
                left += 1;
                continue;
            };
            let got = go(Box::new(InFrame), &f);
            agree(round, &got, &runs);
            if runs.is_empty() {
                good += 1
            } else {
                bad += 1;
                assert!(sparse || got.verdict == Verdict::Fail);
                properties(&|| Box::new(InFrame), &f, &got, &Config::default(), &big("box.frame"));
            }
        }
        println!("box.frame: {bad} films with the fault, {good} without, {left} left out near the limit");
        assert!(bad > 40 && good > 40 && left < 30);
    }

    // ---------- box.size
    #[test]
    fn good_box_size() {
        let i = Intent { subjects: vec![Subject { min_height: Some(0.2), ..subj("op:s") }], ..Default::default() };
        for f in [
            still(i.clone(), |_| vec![red("s", [100.0, 300.0, 100.0, 320.0])]),
            sparse(i.clone(), |_| vec![red("s", [100.0, 300.0, 100.0, 330.0])]),
            // taller than the frame, cut by it: still the frame's height
            still(i.clone(), |_| vec![red("s", [100.0, -300.0, 100.0, 3000.0])]),
        ] {
            assert_eq!(go(Box::new(MinSize), &f).verdict, Verdict::Pass);
        }
    }
    #[test]
    fn bad_box_size() {
        let i = Intent { subjects: vec![Subject { min_height: Some(0.2), ..subj("op:s") }], ..Default::default() };
        let r = go(Box::new(MinSize), &still(i.clone(), |_| vec![red("s", [100.0, 300.0, 100.0, 200.0])]));
        assert_eq!((r.verdict, r.findings[0].measured, r.findings[0].limit), (Verdict::Fail, 200.0, 320.0));
        // mostly below the frame: only 100 px of it shows
        let r = go(Box::new(MinSize), &still(i.clone(), |_| vec![red("s", [100.0, 1500.0, 100.0, 900.0])]));
        assert_eq!(r.verdict, Verdict::Fail);
        assert_eq!(r.findings[0].measured, 100.0);
        // wholly outside is box.frame's business
        assert_eq!(
            go(Box::new(MinSize), &still(i, |_| vec![red("s", [100.0, 1700.0, 100.0, 100.0])])).verdict,
            Verdict::Pass
        );
    }
    #[test]
    fn prop_box_size() {
        let (mut r, mut good, mut bad, mut left) = (Rng(32), 0, 0, 0);
        for round in 0..300 {
            let sparse = round % 2 == 0;
            let a = Anim::random(&mut r, sparse, 1, &mut |r, _| {
                let h = if r.below(10) < 7 { r.range(330.0, 800.0) } else { r.range(20.0, 700.0) };
                vec![r.range(0.0, 700.0), r.range(-200.0, 1300.0), r.range(100.0, 300.0), h]
            });
            let i = Intent { subjects: vec![Subject { min_height: Some(0.2), ..subj("op:s") }], ..Default::default() };
            let f = a.film(
                SIZE,
                &|m| {
                    m.def(Line::Intent(i.clone()));
                },
                &|w| vec![red("s", [w[0][0], w[0][1], w[0][2], w[0][3]])],
            );
            let pred = |w: &[Vec<f64>]| {
                let b = &w[0];
                let (x1_, y1_) = (b[0] + b[2], b[1] + b[3]);
                let seen = x1_.min(1000.0) - b[0].max(0.0) > 0.5 && y1_.min(1600.0) - b[1].max(0.0) > 0.5;
                seen && y1_.min(1600.0) - b[1].max(0.0) < 320.0 - 0.5
            };
            let Some(runs) = brute(&a, 0.0, &pred) else {
                left += 1;
                continue;
            };
            let got = go(Box::new(MinSize), &f);
            agree(round, &got, &runs);
            if runs.is_empty() {
                good += 1
            } else {
                bad += 1;
                assert!(sparse || got.verdict == Verdict::Fail);
                properties(&|| Box::new(MinSize), &f, &got, &Config::default(), &big("box.size"));
            }
        }
        println!("box.size: {bad} films with the fault, {good} without, {left} left out near the limit");
        assert!(bad > 40 && good > 40 && left < 30);
    }

    // ---------- box.hidden
    #[test]
    fn good_box_hidden() {
        let i = Intent { subjects: vec![Subject { min_visible: Some(0.6), ..subj("op:s") }], ..Default::default() };
        let cover = |w: f64| red("c", [100.0, 100.0, w, 100.0]);
        // 100 of 200 px hidden is half: 0.6 would fail, 0.4 does not
        let ok = Intent { subjects: vec![Subject { min_visible: Some(0.4), ..subj("op:s") }], ..Default::default() };
        assert_eq!(
            go(Box::new(Shows), &still(ok, |_| vec![red("s", [100.0, 100.0, 200.0, 100.0]), cover(100.0)])).verdict,
            Verdict::Pass
        );
        // a cover painted first does not hide
        assert_eq!(
            go(Box::new(Shows), &still(i.clone(), |_| vec![cover(300.0), red("s", [100.0, 100.0, 200.0, 100.0])]))
                .verdict,
            Verdict::Pass
        );
        // a half-see-through cover does not hide
        let ghost = Op { alpha: 0.5, ..cover(300.0) };
        assert_eq!(
            go(Box::new(Shows), &still(i.clone(), |_| vec![red("s", [100.0, 100.0, 200.0, 100.0]), ghost.clone()]))
                .verdict,
            Verdict::Pass
        );
        // an unknown picture over it: unsure, never a fault
        let photo = Op { kind: film_core::model::OpKind::Image, paint: None, ..cover(300.0) };
        assert_eq!(
            go(Box::new(Shows), &still(i, |_| vec![red("s", [100.0, 100.0, 200.0, 100.0]), photo.clone()])).verdict,
            Verdict::Unsure
        );
    }
    #[test]
    fn bad_box_hidden() {
        let i = Intent { subjects: vec![Subject { min_visible: Some(0.6), ..subj("op:s") }], ..Default::default() };
        let r = go(
            Box::new(Shows),
            &still(i.clone(), |_| vec![red("s", [100.0, 100.0, 200.0, 100.0]), red("c", [100.0, 100.0, 100.0, 100.0])]),
        );
        assert_eq!((r.verdict, r.findings.len(), r.findings[0].measured), (Verdict::Fail, 1, 0.5));
        // two covers that overlap each other count once
        let r = go(
            Box::new(Shows),
            &still(i, |_| {
                vec![
                    red("s", [0.0, 0.0, 100.0, 100.0]),
                    red("c", [0.0, 0.0, 60.0, 100.0]),
                    red("d", [30.0, 0.0, 30.0, 100.0]),
                ]
            }),
        );
        assert_eq!(r.findings[0].measured, 0.4);
    }
    fn disc(id: &str, c: [f64; 2], r: f64) -> Op {
        let at = |i: usize| {
            let a = i as f64 / 90.0 * std::f64::consts::TAU;
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        };
        Op { rings: Some(vec![(0..90).map(at).collect()]), ..red(id, [c[0] - r, c[1] - r, 2.0 * r, 2.0 * r]) }
    }
    #[test]
    fn round_shapes_hide_and_are_hidden_by_what_they_are() {
        let i = Intent { subjects: vec![Subject { min_visible: Some(0.6), ..subj("op:s") }], ..Default::default() };
        let run = |ops: Vec<Op>| go(Box::new(Shows), &still(i.clone(), |_| ops.clone()));
        let sun = disc("s", [500.0, 500.0], 100.0);
        // a disc right over a disc of the same size, then one that only their boxes would call a cover
        assert_eq!(run(vec![sun.clone(), disc("moon", [500.0, 500.0], 105.0)]).verdict, Verdict::Fail);
        assert_eq!(run(vec![sun.clone(), disc("moon", [650.0, 650.0], 100.0)]).verdict, Verdict::Pass);
        // half of it: the share is that of the disc
        let r = run(vec![sun.clone(), red("wall", [500.0, 300.0, 300.0, 400.0])]);
        assert_eq!(r.verdict, Verdict::Fail);
        // what the edges cross counts as seen, so the share is a little over the half
        assert!((0.5..0.53).contains(&r.findings[0].measured), "{r:?}");
    }
    #[test]
    fn box_hidden_says_what_it_cannot_know() {
        let i = Intent { subjects: vec![Subject { min_visible: Some(0.6), ..subj("op:s") }], ..Default::default() };
        let photo =
            Op { kind: film_core::model::OpKind::Image, paint: None, ..red("photo", [100.0, 100.0, 200.0, 100.0]) };
        let r = go(Box::new(Shows), &still(i, |_| vec![red("s", [100.0, 100.0, 200.0, 100.0]), photo.clone()]));
        assert_eq!(r.verdict, Verdict::Unsure);
        assert!(r.unsure.len() == 1 && r.unsure[0].contains("photo"), "{:?}", r.unsure);
    }
    #[test]
    fn prop_box_hidden() {
        let (mut r, mut good, mut bad) = (Rng(33), 0, 0);
        let inter = |a: [f64; 4], b: [f64; 4]| {
            ((a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0])).max(0.0)
                * ((a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1])).max(0.0)
        };
        for round in 0..300 {
            let a = Anim::random(&mut r, false, 2, &mut |r, who| {
                if who == 0 {
                    vec![r.range(-100.0, 800.0), r.range(-100.0, 1400.0), r.range(100.0, 400.0), r.range(100.0, 400.0)]
                } else {
                    vec![r.range(0.0, 900.0), r.range(0.0, 1500.0), r.range(100.0, 500.0), r.range(100.0, 500.0)]
                }
            });
            let i = Intent { subjects: vec![Subject { min_visible: Some(0.5), ..subj("op:s") }], ..Default::default() };
            let f = a.film(
                SIZE,
                &|m| {
                    m.def(Line::Intent(i.clone()));
                },
                &|w| {
                    vec![red("s", [w[0][0], w[0][1], w[0][2], w[0][3]]), red("c", [w[1][0], w[1][1], w[1][2], w[1][3]])]
                },
            );
            let frame = [0.0, 0.0, 1000.0, 1600.0];
            let pred = |w: &[Vec<f64>]| {
                let s = [w[0][0], w[0][1], w[0][2], w[0][3]];
                let c = [w[1][0], w[1][1], w[1][2], w[1][3]];
                let in_frame = inter(s, frame);
                if in_frame <= 0.0 {
                    return false;
                }
                // the part of the cover that lies on the part of the subject in the frame
                let sf = [
                    s[0].max(0.0),
                    s[1].max(0.0),
                    (s[0] + s[2]).min(1000.0) - s[0].max(0.0),
                    (s[1] + s[3]).min(1600.0) - s[1].max(0.0),
                ];
                1.0 - inter(sf, c) / in_frame < 0.5
            };
            let Some(runs) = brute(&a, 0.0, &pred) else { continue };
            let got = go(Box::new(Shows), &f);
            agree(round, &got, &runs);
            if runs.is_empty() {
                good += 1
            } else {
                bad += 1;
                assert_eq!(got.verdict, Verdict::Fail);
                properties(&|| Box::new(Shows), &f, &got, &Config::default(), &Config::default());
            }
        }
        println!("box.hidden: {bad} films with the fault, {good} without");
        assert!(bad > 40 && good > 40);
    }

    // ---------- box.opaque
    #[test]
    fn good_box_opaque() {
        let i = Intent { subjects: vec![Subject { opaque: true, ..subj("op:s") }], ..Default::default() };
        let b = [0.0, 0.0, 100.0, 100.0];
        for f in [
            still(i.clone(), |_| vec![red("s", b)]),
            // fading in for a quarter of a second is a move, not a fault
            still(i.clone(), |t| vec![Op { alpha: (t * 4.0).min(1.0), ..red("s", b) }]),
            // a faint shadow with the same id does not make it see-through
            still(i.clone(), |_| vec![Op { alpha: 0.2, ..red("s", b) }, red("s", b)]),
        ] {
            assert_eq!(go(Box::new(Opaque), &f).verdict, Verdict::Pass);
        }
    }
    #[test]
    fn bad_box_opaque() {
        let i = Intent { subjects: vec![Subject { opaque: true, ..subj("op:s") }], ..Default::default() };
        let r = go(Box::new(Opaque), &still(i.clone(), |_| vec![Op { alpha: 0.5, ..red("s", [0.0, 0.0, 9.0, 9.0]) }]));
        assert_eq!((r.verdict, r.findings.len(), r.findings[0].measured), (Verdict::Fail, 1, 0.5));
        // the alpha of the paint counts too
        let faint =
            Op { paint: Some(film_core::model::Paint::Solid([1.0, 1.0, 1.0, 0.4])), ..red("s", [0.0, 0.0, 9.0, 9.0]) };
        assert_eq!(go(Box::new(Opaque), &still(i, |_| vec![faint.clone()])).verdict, Verdict::Fail);
    }
    #[test]
    fn prop_box_opaque() {
        let (mut r, mut good, mut bad, mut left) = (Rng(34), 0, 0, 0);
        for round in 0..300 {
            let sparse = round % 2 == 0;
            let a = Anim::random(&mut r, sparse, 1, &mut |r, _| {
                vec![if r.below(20) < 17 { r.range(0.96, 1.0) } else { r.unit() }]
            });
            let i = Intent { subjects: vec![Subject { opaque: true, ..subj("op:s") }], ..Default::default() };
            let f = a.film(
                SIZE,
                &|m| {
                    m.def(Line::Intent(i.clone()));
                },
                &|w| vec![Op { alpha: w[0][0], ..red("s", [0.0, 0.0, 100.0, 100.0]) }],
            );
            let Some(runs) = brute(&a, 0.3, &|w: &[Vec<f64>]| w[0][0] < 0.95) else {
                left += 1;
                continue;
            };
            let got = go(Box::new(Opaque), &f);
            agree(round, &got, &runs);
            if runs.is_empty() {
                good += 1
            } else {
                bad += 1;
                assert!(sparse || got.verdict == Verdict::Fail);
                properties(&|| Box::new(Opaque), &f, &got, &Config::default(), &Config::default());
            }
        }
        println!("box.opaque: {bad} films with the fault, {good} without, {left} left out near the limit");
        assert!(bad > 40 && good > 40 && left < 40);
    }

    // ---------- box.apart
    fn apart() -> Intent {
        Intent {
            apart: vec![Pair { a: "op:a".into(), b: "op:b".into(), from: None, to: None, tol: None }],
            ..Default::default()
        }
    }
    #[test]
    fn good_box_apart() {
        for f in [
            still(apart(), |t| vec![red("a", [100.0 * t, 0.0, 100.0, 100.0]), red("b", [500.0, 0.0, 100.0, 100.0])]),
            sparse(apart(), |t| vec![red("a", [100.0 * t, 0.0, 100.0, 100.0]), red("b", [500.0, 0.0, 100.0, 100.0])]),
            // they touch, and share a corner: not an overlap
            still(apart(), |_| vec![red("a", [0.0, 0.0, 100.0, 100.0]), red("b", [100.0, 100.0, 100.0, 100.0])]),
            // a half pixel is forgiven
            still(apart(), |_| vec![red("a", [0.0, 0.0, 100.0, 100.0]), red("b", [99.5, 0.0, 100.0, 100.0])]),
        ] {
            assert_eq!(go(Box::new(Apart), &f).verdict, Verdict::Pass);
        }
        // boxes that overlap, but the shapes (two triangles) do not
        let tri = |id: &str, ring: Vec<[f64; 2]>, b: Rect| Op { rings: Some(vec![ring]), ..red(id, b) };
        let f = still(apart(), |_| {
            vec![
                tri("a", vec![[0.0, 0.0], [100.0, 0.0], [0.0, 100.0]], [0.0, 0.0, 100.0, 100.0]),
                tri("b", vec![[100.0, 100.0], [100.0, 10.0], [10.0, 100.0]], [10.0, 10.0, 90.0, 90.0]),
            ]
        });
        assert_eq!(go(Box::new(Apart), &f).verdict, Verdict::Pass);
    }
    #[test]
    fn bad_box_apart() {
        let r = go(
            Box::new(Apart),
            &still(apart(), |_| vec![red("a", [0.0, 0.0, 100.0, 100.0]), red("b", [60.0, 30.0, 100.0, 100.0])]),
        );
        assert_eq!((r.verdict, r.findings.len(), r.findings[0].measured), (Verdict::Fail, 1, 40.0));
        // 5 px apart: fine as it is, too near when 10 are asked for, and fine again with 4
        let near = still(apart(), |_| vec![red("a", [0.0, 0.0, 100.0, 100.0]), red("b", [105.0, 30.0, 100.0, 100.0])]);
        let ask = |tol: &str| Config::parse(&format!("[check.\"box.apart\"]\ntol = {tol}\n")).unwrap();
        for (tol, says) in [("0.5", Verdict::Pass), ("-10", Verdict::Fail), ("-4", Verdict::Pass)] {
            assert_eq!(one(Box::new(Apart), &near, &ask(tol)).verdict, says, "{tol}");
        }
        // it drives into it: from 0.5 s the overlap passes half a pixel
        let r = go(
            Box::new(Apart),
            &sparse(apart(), |t| vec![red("a", [450.0 * t, 0.0, 100.0, 100.0]), red("b", [500.0, 0.0, 100.0, 100.0])]),
        );
        let (f, t) = (r.findings[0].from, r.findings[0].to);
        assert!((f - 400.5 / 450.0).abs() < 1e-9 && (t - 599.5 / 450.0).abs() < 1e-9, "{f} {t}");
        // one sample (at 1 s) shows it, so in a sparse film it is only INFO
        assert_eq!(r.verdict, Verdict::Info);
        // triangles whose boxes overlap and whose bodies do too
        let tri = |id: &str, ring: Vec<[f64; 2]>, b: Rect| Op { rings: Some(vec![ring]), ..red(id, b) };
        let f = still(apart(), |_| {
            vec![
                tri("a", vec![[0.0, 0.0], [100.0, 0.0], [0.0, 100.0]], [0.0, 0.0, 100.0, 100.0]),
                tri("b", vec![[90.0, 90.0], [90.0, 0.0], [0.0, 90.0]], [0.0, 0.0, 90.0, 90.0]),
            ]
        });
        // a ring has no property test against a second method, so it is INFO only
        assert_eq!(go(Box::new(Apart), &f).verdict, Verdict::Info);
        // a pentagram is not a convex ring
        let star: Vec<[f64; 2]> = (0..5)
            .map(|k| {
                let t = k as f64 * 4.0 * std::f64::consts::PI / 5.0;
                [50.0 + 40.0 * t.cos(), 50.0 + 40.0 * t.sin()]
            })
            .collect();
        assert!(convex(&Op { rings: Some(vec![star]), ..red("s", [0.0, 0.0, 100.0, 100.0]) }).is_none());
        // sparse and with a ring: said, not guessed
        let g = sparse(apart(), |_| {
            vec![
                tri("a", vec![[0.0, 0.0], [100.0, 0.0], [0.0, 100.0]], [0.0, 0.0, 100.0, 100.0]),
                red("b", [0.0, 0.0, 9.0, 9.0]),
            ]
        });
        assert_eq!(go(Box::new(Apart), &g).verdict, Verdict::Unsure);
    }
    #[test]
    fn prop_box_apart() {
        let (mut r, mut good, mut bad, mut left) = (Rng(35), 0, 0, 0);
        for round in 0..300 {
            let sparse = round % 2 == 0;
            let a = Anim::random(&mut r, sparse, 2, &mut |r, who| {
                if who == 0 || r.below(10) < 3 {
                    vec![r.range(0.0, 600.0), r.range(0.0, 600.0), r.range(60.0, 260.0), r.range(60.0, 260.0)]
                } else {
                    vec![r.range(700.0, 900.0), r.range(700.0, 1300.0), r.range(60.0, 260.0), r.range(60.0, 260.0)]
                }
            });
            let f = a.film(
                SIZE,
                &|m| {
                    m.def(Line::Intent(apart()));
                },
                &|w| {
                    vec![red("a", [w[0][0], w[0][1], w[0][2], w[0][3]]), red("b", [w[1][0], w[1][1], w[1][2], w[1][3]])]
                },
            );
            let pred = |w: &[Vec<f64>]| {
                let (p, q) = (&w[0], &w[1]);
                let ox = (p[0] + p[2]).min(q[0] + q[2]) - p[0].max(q[0]);
                let oy = (p[1] + p[3]).min(q[1] + q[3]) - p[1].max(q[1]);
                ox > 0.5 && oy > 0.5
            };
            let Some(runs) = brute(&a, 0.0, &pred) else {
                left += 1;
                continue;
            };
            let got = go(Box::new(Apart), &f);
            agree(round, &got, &runs);
            if runs.is_empty() {
                good += 1
            } else {
                bad += 1;
                assert!(sparse || got.verdict == Verdict::Fail);
                properties(&|| Box::new(Apart), &f, &got, &Config::default(), &big("box.apart"));
            }
        }
        println!("box.apart: {bad} films with the fault, {good} without, {left} left out near the limit");
        assert!(bad > 40 && good > 40 && left < 30);
    }

    // ---------- box.inside
    fn inside() -> Intent {
        Intent {
            inside: vec![Pair { a: "op:a".into(), b: "op:b".into(), from: None, to: None, tol: None }],
            ..Default::default()
        }
    }
    #[test]
    fn good_box_inside() {
        for f in [
            still(inside(), |t| {
                vec![red("b", [100.0, 100.0, 400.0, 300.0]), red("a", [120.0 + 50.0 * t, 130.0, 200.0, 50.0])]
            }),
            sparse(inside(), |t| {
                vec![red("b", [100.0, 100.0, 400.0, 300.0]), red("a", [120.0 + 50.0 * t, 130.0, 200.0, 50.0])]
            }),
            // a half pixel out is forgiven; the same box exactly is inside
            still(inside(), |_| vec![red("b", [100.0, 100.0, 400.0, 300.0]), red("a", [99.6, 100.0, 400.4, 300.0])]),
        ] {
            assert_eq!(go(Box::new(Inside), &f).verdict, Verdict::Pass);
        }
    }
    #[test]
    fn bad_box_inside() {
        let r = go(
            Box::new(Inside),
            &still(inside(), |_| vec![red("b", [100.0, 100.0, 400.0, 300.0]), red("a", [120.0, 130.0, 420.0, 50.0])]),
        );
        assert_eq!((r.verdict, r.findings.len(), r.findings[0].measured), (Verdict::Fail, 1, 40.0));
        assert!(r.findings[0].message.contains("40.0 px past the right edge"), "{}", r.findings[0].message);
        let r = go(
            Box::new(Inside),
            &sparse(inside(), |t| {
                vec![red("b", [100.0, 100.0, 400.0, 300.0]), red("a", [120.0, 130.0 - 60.0 * t, 200.0, 50.0])]
            }),
        );
        assert_eq!(r.verdict, Verdict::Fail);
    }
    #[test]
    fn prop_box_inside() {
        let (mut r, mut good, mut bad, mut left) = (Rng(36), 0, 0, 0);
        for round in 0..300 {
            let sparse = round % 2 == 0;
            let a = Anim::random(&mut r, sparse, 2, &mut |r, who| {
                if who == 0 {
                    vec![r.range(180.0, 320.0), r.range(180.0, 320.0), r.range(100.0, 250.0), r.range(100.0, 250.0)]
                } else {
                    vec![r.range(190.0, 210.0), r.range(190.0, 210.0), r.range(400.0, 430.0), r.range(400.0, 430.0)]
                }
            });
            let f = a.film(
                SIZE,
                &|m| {
                    m.def(Line::Intent(inside()));
                },
                &|w| {
                    vec![red("b", [w[1][0], w[1][1], w[1][2], w[1][3]]), red("a", [w[0][0], w[0][1], w[0][2], w[0][3]])]
                },
            );
            let pred = |w: &[Vec<f64>]| {
                let (i, o) = (&w[0], &w[1]);
                i[0] < o[0] - 0.5
                    || i[1] < o[1] - 0.5
                    || i[0] + i[2] > o[0] + o[2] + 0.5
                    || i[1] + i[3] > o[1] + o[3] + 0.5
            };
            let Some(runs) = brute(&a, 0.0, &pred) else {
                left += 1;
                continue;
            };
            let got = go(Box::new(Inside), &f);
            agree(round, &got, &runs);
            if runs.is_empty() {
                good += 1
            } else {
                bad += 1;
                assert!(sparse || got.verdict == Verdict::Fail);
                properties(&|| Box::new(Inside), &f, &got, &Config::default(), &big("box.inside"));
            }
        }
        println!("box.inside: {bad} films with the fault, {good} without, {left} left out near the limit");
        assert!(bad > 40 && good > 40 && left < 30);
    }

    // ---------- box.contact
    fn contact() -> Intent {
        Intent {
            contacts: vec![Contact {
                a: "op:a".into(),
                on: "op:b".into(),
                from: 0.0,
                to: 2.0,
                offset: 0.0,
                gap: None,
                slide: None,
            }],
            ..Default::default()
        }
    }
    #[test]
    fn good_box_contact() {
        let road = red("b", [0.0, 1000.0, 1000.0, 200.0]);
        for f in [
            still(contact(), |_| vec![road.clone(), red("a", [100.0, 900.0, 100.0, 100.0])]),
            sparse(contact(), |_| vec![road.clone(), red("a", [100.0, 900.0, 100.0, 100.5])]),
            // the road moves, the crate rides on it
            still(contact(), |t| {
                vec![red("b", [100.0 * t, 1000.0, 600.0, 200.0]), red("a", [200.0 + 100.0 * t, 900.0, 100.0, 100.0])]
            }),
            // squash and stretch about its middle, with the sole on the road
            still(contact(), |t| {
                let w = 100.0 + 20.0 * (6.0 * t).sin();
                let h = 10000.0 / w;
                vec![road.clone(), red("a", [150.0 - w / 2.0, 1000.0 - h, w, h])]
            }),
            // an arm swings out to one side
            sparse(contact(), |t| vec![road.clone(), red("a", [100.0, 900.0, 100.0 + 40.0 * t, 100.0])]),
            // the whole picture is magnified about its middle
            still(contact(), |t| {
                let k = 1.0 + 0.1 * t;
                let zoom = |b: Rect| [500.0 + (b[0] - 500.0) * k, 1000.0 + (b[1] - 1000.0) * k, b[2] * k, b[3] * k];
                vec![red("b", zoom([0.0, 1000.0, 1000.0, 200.0])), red("a", zoom([100.0, 900.0, 100.0, 100.0]))]
            }),
        ] {
            assert_eq!(go(Box::new(Contact), &f).verdict, Verdict::Pass);
        }
    }
    #[test]
    fn bad_box_contact() {
        let road = red("b", [0.0, 1000.0, 1000.0, 200.0]);
        let r =
            go(Box::new(Contact), &still(contact(), |_| vec![road.clone(), red("a", [100.0, 870.0, 100.0, 100.0])]));
        assert_eq!((r.verdict, r.findings.len(), r.findings[0].measured), (Verdict::Fail, 1, 30.0));
        assert!(r.findings[0].message.contains("floats over"));
        let r =
            go(Box::new(Contact), &still(contact(), |_| vec![road.clone(), red("a", [100.0, 950.0, 100.0, 100.0])]));
        assert!(r.findings[0].message.contains("sinks into") && r.findings[0].measured == 50.0);
        // it slides 3 px a frame from the start
        let r = go(
            Box::new(Contact),
            &still(contact(), |t| vec![road.clone(), red("a", [100.0 + 90.0 * t, 900.0, 100.0, 100.0])]),
        );
        assert_eq!(r.verdict, Verdict::Fail);
        assert!(r.findings[0].message.contains("slid"), "{}", r.findings[0].message);
        // it slides and stretches: its left side goes 20 px and its right side 60
        let r = go(
            Box::new(Contact),
            &still(contact(), |t| vec![road.clone(), red("a", [100.0 + 10.0 * t, 900.0, 100.0 + 20.0 * t, 100.0])]),
        );
        assert_eq!(r.verdict, Verdict::Fail);
        assert!((r.findings[0].measured - 10.0 * 59.0 / 30.0).abs() < 1e-6, "{:?}", r.findings);
        // it walks off the end of the road
        let r = go(
            Box::new(Contact),
            &sparse(contact(), |t| vec![road.clone(), red("a", [100.0 + 600.0 * t, 900.0, 100.0, 100.0])]),
        );
        assert!(r.findings.iter().any(|f| f.message.contains("beside")), "{:?}", r.findings);
    }
    #[test]
    fn prop_box_contact() {
        let (mut r, mut good, mut bad, mut left) = (Rng(37), 0, 0, 0);
        for round in 0..300 {
            let sparse = round % 2 == 0;
            let a = Anim::random(&mut r, sparse, 1, &mut |r, _| {
                let e = match r.below(20) {
                    0..=15 => 0.0,
                    16 => 0.3,
                    17 => -0.3,
                    18 => 2.0,
                    _ => -2.0,
                };
                let dx = match r.below(40) {
                    0..=35 => 0.0,
                    36 => 0.4,
                    37 => -0.4,
                    38 => 3.0,
                    _ => 500.0,
                };
                let grow = if r.below(6) == 0 { r.range(-8.0, 8.0) } else { 0.0 };
                vec![300.0 + dx - grow * r.unit(), 1000.0 + e - 100.0, 100.0 + grow, 100.0]
            });
            let f = a.film(
                SIZE,
                &|m| {
                    m.def(Line::Intent(contact()));
                },
                &|w| vec![red("b", [200.0, 1000.0, 400.0, 100.0]), red("a", [w[0][0], w[0][1], w[0][2], w[0][3]])],
            );
            let first = a.keys[0][0].clone();
            let pred = |w: &[Vec<f64>]| {
                let x = &w[0];
                let gap = x[1] + x[3] - 1000.0;
                let beside = (200.0 - (x[0] + x[2])).max(x[0] - 600.0);
                // every point of the sole has moved: 101 of them stand for all
                let slid = (0..=100).map(|i| i as f64 / 100.0).all(|u| {
                    let (now, then) = (x[0] + u * x[2], first[0] + u * first[2]);
                    (now - then).abs() > 1.0
                });
                gap.abs() > 1.0 || beside > 0.5 || slid
            };
            let Some(runs) = brute(&a, 0.0, &pred) else {
                left += 1;
                continue;
            };
            let got = go(Box::new(Contact), &f);
            agree(round, &got, &runs);
            if runs.is_empty() {
                good += 1
            } else {
                bad += 1;
                assert!(sparse || got.verdict == Verdict::Fail);
                properties(&|| Box::new(Contact), &f, &got, &Config::default(), &big("box.contact"));
            }
        }
        println!("box.contact: {bad} films with the fault, {good} without, {left} left out near the limit");
        assert!(bad > 40 && good > 40 && left < 30);
    }
}
