//! Shared 2D geometry and the solver that turns "a fault holds at every sample" into exact spans of time.
use crate::{
    shape::{Outline, Sheet},
    sweep::{strips, Edge, Sweep},
    track::{cover_kind, Cover},
};
use film_core::{
    color::paint_range,
    contract::{Basis, Finding, Law, Level, Out, Seen},
    film::Film,
    math::noise,
    model::{Op, OpKind, Rect, Sampling},
    solve::{all_positive_linear, merge},
};

pub fn x1(r: Rect) -> f64 {
    r[0] + r[2]
}
pub fn y1(r: Rect) -> f64 {
    r[1] + r[3]
}
/// the two edges of a rectangle along an axis (0: x, 1: y)
pub fn edges(r: Rect, axis: usize) -> (f64, f64) {
    (r[axis], r[axis] + r[axis + 2])
}
/// The common part, when it has an area.
pub fn meet(a: Rect, b: Rect) -> Option<Rect> {
    let (x0, y0, x1_, y1_) = (a[0].max(b[0]), a[1].max(b[1]), x1(a).min(x1(b)), y1(a).min(y1(b)));
    (x1_ > x0 && y1_ > y0).then_some([x0, y0, x1_ - x0, y1_ - y0])
}
/// the smallest rectangle that holds both
pub fn join(a: Rect, b: Rect) -> Rect {
    let (x0, y0) = (a[0].min(b[0]), a[1].min(b[1]));
    [x0, y0, x1(a).max(x1(b)) - x0, y1(a).max(y1(b)) - y0]
}
/// Is r wholly inside o?
pub fn holds(o: Rect, r: Rect) -> bool {
    o[0] <= r[0] && o[1] <= r[1] && x1(o) >= x1(r) && y1(o) >= y1(r)
}

/// Exact area of a union of rectangles (strips between the vertical edges).
pub fn area_union(rects: &[Rect]) -> f64 {
    let mut xs: Vec<f64> = rects.iter().flat_map(|r| [r[0], x1(*r)]).collect();
    xs.sort_by(f64::total_cmp);
    xs.dedup();
    let mut total = 0.0;
    for w in xs.windows(2) {
        let mut spans: Vec<(f64, f64)> =
            rects.iter().filter(|r| r[0] <= w[0] && x1(**r) >= w[1] && r[3] > 0.0).map(|r| (r[1], y1(*r))).collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut at, mut len) = (f64::MIN, 0.0);
        for (a, b) in spans {
            let a = a.max(at);
            if b > a {
                len += b - a;
                at = b;
            }
        }
        total += len * (w[1] - w[0]);
    }
    total
}

/// What an operation can show: its box cut by its clip. None when nothing is left.
pub fn region(o: &Op) -> Option<Rect> {
    match o.clip {
        Some(c) => meet(o.bbox, c),
        None => (o.bbox[2] > 0.0 && o.bbox[3] > 0.0).then_some(o.bbox),
    }
}
/// Smallest and largest alpha of an operation, operation alpha and paint alpha together. Unknown paint: 0 to alpha.
pub fn alpha_range(o: &Op) -> (f64, f64) {
    let (_, a) = paint_range(o.paint.as_ref());
    (o.alpha * a.0, o.alpha * a.1)
}
/// Is the operation drawn at all? An unknown paint may be drawn.
pub fn drawn(o: &Op) -> bool {
    alpha_range(o).1 > 0.0
}

/// Runs of neighbouring samples with no cut between them in which keep(sample) holds.
pub fn runs(film: &Film, keep: impl Fn(usize) -> bool) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut open = false;
    for i in 0..film.samples.len() {
        if !keep(i) {
            open = false;
            continue;
        }
        if open && i > 0 && film.cut_after(i - 1) {
            open = false;
        }
        if !open {
            out.push(vec![]);
            open = true;
        }
        out.last_mut().expect("a run").push(i);
    }
    out
}

/// The values of a fault at one sample: a list of terms, each a list of numbers. The fault holds when, in some term,
/// every number is above 0. Every number must be a linear function of the picture, so that it is linear in time too.
pub type Terms = Vec<Vec<f64>>;

/// Times in which the fault holds, exactly (up to rounding), for a run of neighbouring samples; `vals[i]` belongs to `run[i]`.
/// A frame is still until the next one. In a sparse film the numbers move in straight lines between samples, and only the
/// last sample is held to the end; a pair of samples whose terms differ in shape is not interpolated (silence).
pub fn fault_spans(film: &Film, run: &[usize], vals: &[Terms]) -> Vec<(f64, f64)> {
    let frames = film.header.sampling == Sampling::Frames;
    let mut spans = Vec::new();
    for (i, &s) in run.iter().enumerate() {
        let (from, to) = film.hold(s);
        let next = (!frames && i + 1 < run.len()).then_some(i + 1);
        if next.is_none() && !frames && s + 1 < film.samples.len() {
            continue;
        }
        let e = next.unwrap_or(i);
        if vals[i].len() != vals[e].len() {
            continue;
        }
        for (ta, tb) in vals[i].iter().zip(&vals[e]) {
            if ta.len() != tb.len() {
                continue;
            }
            let ends: Vec<(f64, f64)> = ta.iter().copied().zip(tb.iter().copied()).collect();
            if let Some(sp) = all_positive_linear(&ends, from, to) {
                spans.push(sp);
            }
        }
    }
    merge(spans, 1e-9)
}

/// The parts of spans that lie inside the window of an intent line.
pub fn within(spans: Vec<(f64, f64)>, from: Option<f64>, to: Option<f64>) -> Vec<(f64, f64)> {
    spans
        .into_iter()
        .map(|(a, b)| (from.map_or(a, |f| a.max(f)), to.map_or(b, |t| b.min(t))))
        .filter(|(a, b)| a < b)
        .collect()
}

/// Spans of consecutive samples whose flag is set: from the first of them to the end of the last one's hold. In a sparse
/// film a state is known at its sample only, so the span ends at the last flagged sample (the last of the film excepted).
/// Returns the positions in run too.
pub fn flag_spans(film: &Film, run: &[usize], flags: &[bool]) -> Vec<(f64, f64, usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < run.len() {
        if !flags[i] {
            i += 1;
            continue;
        }
        let a = i;
        while i + 1 < run.len() && flags[i + 1] {
            i += 1;
        }
        // a frame is held to the next one; a sample of a sparse film is known at its own time only, unless it is the last
        let held = film.header.sampling == Sampling::Frames || run[i] + 1 == film.samples.len();
        let end = if held { film.hold(run[i]).1 } else { film.samples[run[i]].t };
        out.push((film.samples[run[a]].t, end, a, i));
        i += 1;
    }
    out
}

/// Positions in run of the samples that lie in [from, to), and the basis they give. A fault shown by one frame is
/// certain in a film of frames. In a sparse film it takes two samples; otherwise it follows from the straight path.
pub fn shown(film: &Film, run: &[usize], from: f64, to: f64) -> (Vec<usize>, Basis) {
    // the very last sample of a film has no time of its own to be held for, so it counts when the span reaches it
    let last = |k: usize| k + 1 == run.len() && run[k] + 1 == film.samples.len();
    let inside: Vec<usize> = (0..run.len())
        .filter(|k| {
            let t = film.samples[run[*k]].t;
            t >= from - 1e-9 && (t < to || (last(*k) && t <= to + 1e-9))
        })
        .collect();
    let need = if film.header.sampling == Sampling::Frames { 1 } else { 2 };
    let basis = if inside.len() >= need { Basis::Sample } else { Basis::Between };
    (inside, basis)
}

/// A convex polygon of an operation: its single ring, or its box. None for several rings or a shape with a dent.
pub fn convex(o: &Op) -> Option<Vec<[f64; 2]>> {
    let ring = match &o.rings {
        None => {
            let b = o.bbox;
            return Some(vec![[b[0], b[1]], [x1(b), b[1]], [x1(b), y1(b)], [b[0], y1(b)]]);
        }
        Some(r) if r.len() == 1 && r[0].len() >= 3 => r[0].clone(),
        _ => return None,
    };
    let n = ring.len();
    let mut sign = 0.0f64;
    for i in 0..n {
        let (a, b, c) = (ring[i], ring[(i + 1) % n], ring[(i + 2) % n]);
        let cr = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
        if cr.abs() < 1e-12 {
            continue;
        }
        if sign == 0.0 {
            sign = cr.signum();
        } else if cr.signum() != sign {
            return None;
        }
    }
    // a ring that crosses itself (a pentagram) turns by more than one full turn
    let mut turn = 0.0f64;
    for i in 0..n {
        let (a, b, c) = (ring[i], ring[(i + 1) % n], ring[(i + 2) % n]);
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
        turn += (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
    }
    if (turn.abs() - 2.0 * std::f64::consts::PI).abs() > 1e-6 {
        return None;
    }
    Some(ring)
}

/// How deep two convex polygons enter each other: the smallest overlap of their shadows on the edge normals.
/// 0 or less when they are apart (the negative of the gap along the best separating normal).
pub fn depth(p: &[[f64; 2]], q: &[[f64; 2]]) -> f64 {
    let mut best = f64::INFINITY;
    for poly in [p, q] {
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            let n = [b[1] - a[1], a[0] - b[0]];
            let len = (n[0] * n[0] + n[1] * n[1]).sqrt();
            if len < 1e-12 {
                continue;
            }
            let shadow = |pl: &[[f64; 2]]| {
                pl.iter()
                    .map(|v| (v[0] * n[0] + v[1] * n[1]) / len)
                    .fold((f64::MAX, f64::MIN), |m, d| (m.0.min(d), m.1.max(d)))
            };
            let (s, t) = (shadow(p), shadow(q));
            best = best.min(s.1.min(t.1) - s.0.max(t.0));
        }
    }
    if best.is_finite() {
        best
    } else {
        0.0
    }
}

/// The picture of a fault at one sample, as a finding will show it.
pub struct Case {
    pub measured: f64,
    pub seen: Vec<Seen>,
    pub message: String,
}

/// Makes the findings of one law over one run of samples. Section 3 of the design: a fault shown by a sample is certain,
/// a fault that follows from the straight path between samples is not.
pub struct Emit<'a> {
    pub film: &'a Film,
    pub law: &'static Law,
    pub run: &'a [usize],
    /// shortest time a fault may last
    pub hold: f64,
    /// the largest coordinate in play, for the rounding allowance
    pub scale: f64,
    pub limit: f64,
    pub unit: &'static str,
    pub level: Level,
}
impl Emit<'_> {
    /// bad(k): how bad position k of the run is (larger is worse). case(k): what to say about it. doubt(k): something
    /// not known here may change the picture there, so the answer is UNSURE.
    pub fn spans(
        &self,
        out: &mut Out,
        spans: &[(f64, f64)],
        bad: &dyn Fn(usize) -> f64,
        case: &dyn Fn(usize) -> Case,
        doubt: &dyn Fn(usize) -> bool,
    ) {
        let (film, run) = (self.film, self.run);
        let time = |k: usize| film.samples[run[k]].t;
        for &(from, to) in spans {
            if to - from < self.hold - 1e-9 {
                continue;
            }
            let (inside, basis) = shown(film, run, from, to);
            let pos = match inside.iter().copied().max_by(|a, b| bad(*a).total_cmp(&bad(*b))) {
                Some(k) => k,
                None => {
                    let mid = (from + to) / 2.0;
                    let k = (0..run.len()).rev().find(|k| time(*k) <= mid).unwrap_or(0);
                    let e = (k + 1).min(run.len() - 1);
                    if bad(e) > bad(k) {
                        e
                    } else {
                        k
                    }
                }
            };
            let c = case(pos);
            let near = |k: &usize| time(*k) >= from - 1e-9 && time(*k) <= to + 1e-9;
            if (0..run.len()).filter(near).any(doubt) {
                out.unsure(format!("{}, unless something that is not in the film changes the picture", c.message));
                continue;
            }
            out.push(Finding {
                check: self.law.id,
                level: self.level,
                from,
                to,
                line: film.lines[run[inside.first().copied().unwrap_or(pos)]],
                seen: c.seen,
                measured: c.measured,
                limit: self.limit,
                unit: self.unit,
                bound: noise(self.scale),
                basis,
                message: c.message,
                waived: None,
            });
        }
    }
}

/// Crossed tiles along the outline of one shape, for the share of a subject that is seen: at first, and where that is too
/// coarse to decide.
pub const TILES: usize = 48;
pub const FINE: usize = 400;

/// A share of its box that later layers cannot hide more of, without a look at where they lie: the sum of the areas of all
/// that may be over it, 1 when it cannot be said so quickly. Then visible() finds at least the rest of it.
pub fn hidden_at_most(sheet: &Sheet, i: usize, frame: Rect) -> f64 {
    let o = &sheet.ops[i];
    let Some(r) = region(o).and_then(|r| meet(r, frame)).filter(|_| o.rings.is_none() && !o.inexact) else {
        return 1.0;
    };
    let size = |p: &Op| {
        let Some(q) = region(p).and_then(|q| meet(q, r)) else { return 0.0 };
        if cover_kind(p) == Cover::No {
            return 0.0;
        }
        let shape = p.rings.as_ref().filter(|r| r.len() == 1 && r[0].len() <= 8).and_then(|_| convex(p));
        shape.map_or(f64::MAX, |s| area(&s)).min(q[2] * q[3])
    };
    (sheet.ops[i + 1..].iter().map(size).sum::<f64>() / (r[2] * r[3])).min(1.0)
}
/// The area of a polygon that does not cross itself.
pub fn area(p: &[[f64; 2]]) -> f64 {
    let o = p[0];
    let twice = p.windows(2).map(|w| (w[0][0] - o[0]) * (w[1][1] - o[1]) - (w[1][0] - o[0]) * (w[0][1] - o[1]));
    (twice.sum::<f64>() / 2.0).abs()
}

/// How much of the subject (the operations subj of one sample), cut to the frame, is not painted over by later
/// operations: (least, most, area). The most counts only layers that are surely solid, and only where their shape covers, so
/// a fault found with it cannot be wrong; the least counts every layer that might hide. None when the subject is not in the
/// frame, when it is a line, or when an effect on it is not known.
pub fn visible(sheet: &Sheet, subj: &[usize], frame: Rect, fine: usize) -> Option<(f64, f64, f64)> {
    let ops = sheet.ops;
    let line = |o: &Op| o.kind == OpKind::Stroke && o.rings.is_some();
    if subj.iter().any(|i| line(&ops[*i]) || ops[*i].inexact) {
        return None;
    }
    // (operation, rectangle, does its shape cover all of it)
    let parts: Vec<(usize, Rect, bool)> = subj
        .iter()
        .filter_map(|i| region(&ops[*i]).and_then(|r| meet(r, frame)).map(|r| (*i, r)))
        .flat_map(|(i, r)| sheet.shape(i).tiles(r, fine).into_iter().map(move |t| (i, t.0, t.1)))
        .collect();
    let top = parts.iter().map(|p| p.0).min()?;
    let around = parts.iter().map(|p| p.1).reduce(join)?;
    let mut covers: Vec<(usize, Rect, Cover)> = Vec::new();
    for (i, o) in ops.iter().enumerate().skip(top + 1) {
        // the place first: most things in a full frame are elsewhere
        let Some(r) = region(o).and_then(|r| meet(r, around)) else { continue };
        let k = cover_kind(o);
        if k != Cover::No && !subj.contains(&i) {
            covers.extend(
                sheet.shape(i).tiles(r, fine).into_iter().map(|t| (i, t.0, if t.1 { k } else { Cover::Maybe })),
            );
        }
    }
    // areas: (least, most) that is seen, and (least, most) that is hidden
    let (mut seen, mut hidden) = ((0.0, 0.0), (0.0, 0.0));
    let xs = strips(parts.iter().map(|p| p.1).chain(covers.iter().map(|c| c.1)));
    let (mut own, mut over) = (Sweep::new(parts.iter().map(|p| p.1)), Sweep::new(covers.iter().map(|c| c.1)));
    // what lies at the height that the walk down a strip has come to
    let (mut here, mut above): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
    let turn = |list: &mut Vec<usize>, e: Edge| match e.step {
        1 => list.push(e.of),
        _ => list.retain(|i| *i != e.of),
    };
    for xw in xs.windows(2) {
        let (cx, wide) = ((xw[0] + xw[1]) / 2.0, xw[1] - xw[0]);
        own.go(cx);
        over.go(cx);
        here.clear();
        above.clear();
        let (mut a, mut b) = (own.edges().peekable(), over.edges().peekable());
        let mut y = f64::MIN;
        // nothing of the subject is left after its last edge
        while let Some(to) = a.peek().map(|e| b.peek().map_or(e.y, |f| f.y.min(e.y))) {
            // the topmost part that may be there, and the topmost one that surely is
            if let (Some(may), true) = (here.iter().map(|p| parts[*p].0).max(), to > y) {
                let sure = here.iter().filter(|p| parts[**p].2).map(|p| parts[*p].0).max();
                let hides = |of: usize, want: Cover| above.iter().any(|c| covers[*c].0 > of && covers[*c].2 >= want);
                let (never, always) = (hides(may, Cover::Yes), sure.is_some_and(|s| !hides(s, Cover::Maybe)));
                let area = wide * (to - y);
                match (never, always) {
                    (true, _) => {
                        hidden.0 += if sure.is_some() { area } else { 0.0 };
                        hidden.1 += area;
                    }
                    (_, true) => {
                        seen.0 += area;
                        seen.1 += area;
                    }
                    _ => {
                        seen.1 += area;
                        hidden.1 += area;
                    }
                }
            }
            y = to;
            while let Some(e) = a.next_if(|e| e.y <= y) {
                turn(&mut here, e);
            }
            while let Some(e) = b.next_if(|e| e.y <= y) {
                turn(&mut above, e);
            }
        }
    }
    let share = |v: f64, h: f64| if v + h > 0.0 { v / (v + h) } else { 0.0 };
    let area = seen.1 + hidden.0;
    (area > 0.0).then(|| (share(seen.0, hidden.1), if seen.1 > 0.0 { share(seen.1, hidden.0) } else { 0.0 }, area))
}

/// The topmost later operation that may hide a part of the rectangle and may not, in the words of a report.
pub fn may_hide(ops: &[Op], subj: &[usize], r: Rect) -> String {
    let top = subj.iter().copied().min().unwrap_or(0);
    for (_, o) in ops.iter().enumerate().rev().filter(|(i, _)| *i > top && !subj.contains(i)) {
        let meets = region(o).and_then(|q| meet(q, r)).is_some_and(|q| o.inexact || Outline::new(o).meets(q));
        let n = o.id.as_ref().map_or("something without an id".to_string(), |i| format!("\"{i}\""));
        if meets && cover_kind(o) == Cover::Maybe {
            return if o.paint.is_none() {
                format!("{n} is drawn over it, and whether light passes through its picture is not in the film")
            } else if o.inexact {
                format!("{n} is drawn over it, and has a clip or an effect that is not in the film")
            } else {
                format!("{n} is drawn over it, and how much shows through it is not known")
            };
        }
    }
    "so much of it lies at the edge of what covers it that the share cannot be told".into()
}
