//! Checks on the legibility of text: text.overlap, text.contrast, text.font, text.size, text.time, text.hidden.
//! "Settled" text is as in text.rs: it has at least SETTLED of the highest alpha it reaches while it is on screen.
use crate::{
    geom::*,
    ground::{light_left, reads, reads_at, reads_well, why, Place, Reads},
    shape::Sheet,
    shown::{Fate, Life, PACE},
    text::{SEEN, SETTLED},
    track::{alpha, covered, tracks, Cover, Step, Track},
};
use film_core::{
    contract::*,
    film::Film,
    math::max_abs,
    model::{Op, OpKind, Paint, Rect, Sampling},
};
use std::collections::HashMap;

/// The checks of this file.
pub fn checks() -> Vec<Box<dyn Check>> {
    vec![Box::new(Overlap), Box::new(Contrast), Box::new(Font), Box::new(Size), Box::new(Time), Box::new(Hidden)]
}

pub fn is_text(o: &Op) -> bool {
    o.kind == OpKind::Text && o.text.as_ref().is_some_and(|t| !t.string.trim().is_empty())
}
pub fn string(o: &Op) -> &str {
    &o.text.as_ref().expect("a text").string
}
fn px(x: f64) -> String {
    format!("{x:.1}")
}
fn rect_text(r: Rect) -> String {
    format!("{:.0},{:.0} {:.0}x{:.0}", r[0], r[1], r[2], r[3])
}
pub fn name_of(o: &Op) -> String {
    match &o.id {
        Some(i) => format!("op:{i}"),
        None => format!("text:{}", string(o)),
    }
}
/// where the text shows: its box cut by its clip; a box with no size when nothing is left
pub fn shows(o: &Op) -> Rect {
    region(o).unwrap_or([o.bbox[0], o.bbox[1], 0.0, 0.0])
}
/// the alpha floor above which a track is settled, and its peak
pub fn floor_of(t: &Track, film: &Film) -> (f64, f64) {
    let peak = t.steps.iter().map(|s| alpha(s.get(film))).fold(0.0, f64::max);
    (peak, peak * SETTLED * (1.0 - 1e-9))
}

/// The string as a reader takes it: one kind of space, no case.
pub fn plain(o: &Op) -> String {
    string(o).split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}
/// How far a word that is drawn again may stand out of its line, as a share of the font size of the line.
const PLACE: f64 = 0.25;

/// When two texts are two: while, in some list, every number is above 0. All numbers are linear in time.
/// No list: they are one text drawn twice. An empty list: they are always two.
/// A text whose string is part of the other one and whose box lies in the box of the other is that part drawn again (the
/// spoken word of a caption). Two single letters are neighbours in a word unless the middle of one lies in the box of
/// the other, since the boxes of slanted and kerned letters overlap.
fn two_texts(a: &Op, sa: &str, b: &Op, sb: &str) -> Terms {
    if sa == sb {
        return vec![];
    }
    let one = |s: &str| s.chars().count() == 1;
    if one(sa) && one(sb) {
        let holds_middle = |of: Rect, r: Rect| {
            let (x, y) = (of[0] + of[2] / 2.0, of[1] + of[3] / 2.0);
            vec![x - r[0], x1(r) - x, y - r[1], y1(r) - y]
        };
        return vec![holds_middle(a.bbox, b.bbox), holds_middle(b.bbox, a.bbox)];
    }
    let (part, line, inside) = if sa.len() < sb.len() { (a, b, sb.contains(sa)) } else { (b, a, sa.contains(sb)) };
    if !inside {
        return vec![vec![]];
    }
    let (p, l, by) = (part.bbox, line.bbox, PLACE * line.text.as_ref().expect("a text").px);
    [l[0] - by - p[0], l[1] - by - p[1], x1(p) - x1(l) - by, y1(p) - y1(l) - by].map(|x| vec![x]).to_vec()
}

/// Two texts at one sample of which one is turned at least: their own slanted boxes.
struct Turned {
    a: Vec<P>,
    b: Vec<P>,
    /// they may enter each other by this much
    allowed: f64,
}
type P = [f64; 2];
impl Turned {
    /// None when they are one text, or neighbours in a word.
    fn new(a: &Op, sa: &str, b: &Op, sb: &str, share: f64) -> Option<Turned> {
        let whole = |o: &Op| {
            let b = o.bbox;
            convex(o).unwrap_or_else(|| vec![[b[0], b[1]], [x1(b), b[1]], [x1(b), y1(b)], [b[0], y1(b)]])
        };
        let (p, q) = (whole(a), whole(b));
        let size = |o: &Op| o.text.as_ref().map_or(0.0, |t| t.px);
        let one = |s: &str| s.chars().count() == 1;
        let two = if one(sa) && one(sb) && sa != sb {
            // the middle of a slanted box, as a box of no size, lies in the other one
            let middle = |p: &[P]| {
                let n = p.len() as f64;
                [0, 1].map(|i| p.iter().map(|c| c[i]).sum::<f64>() / n)
            };
            let holds = |p: &[P], m: P| depth(p, &[m, m, m]) >= 0.0 && depth(p, &[m, m, m]).is_finite();
            holds(&p, middle(&q)) || holds(&q, middle(&p))
        } else {
            two_texts(a, sa, b, sb).iter().any(|t| t.iter().all(|x| *x > 0.0))
        };
        two.then(|| Turned { a: p, b: q, allowed: share * size(a).min(size(b)) })
    }
    fn deep(&self) -> f64 {
        depth(&self.a, &self.b)
    }
    /// Do they stay apart, or enter each other by no more than is allowed, from here to there? Corners move in straight
    /// lines, so along one direction the overlap is a convex function of time: what holds at both ends holds between them.
    fn apart(&self, to: &Turned) -> bool {
        let allowed = self.allowed.min(to.allowed);
        let sides = [&self.a, &self.b, &to.a, &to.b].into_iter().flat_map(|p| {
            (0..p.len()).filter_map(|i| {
                let (u, v) = (p[i], p[(i + 1) % p.len()]);
                let n = [v[1] - u[1], u[0] - v[0]];
                let l = n[0].hypot(n[1]);
                (l > 1e-9).then(|| [n[0] / l, n[1] / l])
            })
        });
        let ends = |p: &[P], n: P| {
            p.iter().map(|c| c[0] * n[0] + c[1] * n[1]).fold((f64::MAX, f64::MIN), |m, d| (m.0.min(d), m.1.max(d)))
        };
        sides.into_iter().any(|n| {
            let over = |t: &Turned| {
                let (p, q) = (ends(&t.a, n), ends(&t.b, n));
                [p.1 - q.0, q.1 - p.0]
            };
            let (x, y) = (over(self), over(to));
            (0..2).any(|i| x[i] <= allowed && y[i] <= allowed)
        })
    }
}

/// Do both say one text: one of them drawn twice, a word of a line drawn again, or neighbours in a word?
pub fn one_text(a: &Op, b: &Op) -> bool {
    !two_texts(a, &plain(a), b, &plain(b)).iter().any(|t| t.iter().all(|x| *x > 0.0))
}

// ---------------------------------------------------------------- text.overlap
static OVERLAP: Law = Law {
    id: "text.overlap",
    title: "Two texts do not run into each other",
    law: "Two different settled texts, neither of them faint nor a pale backdrop of the other, do not overlap by more than a quarter of the smaller font size, unless an opaque layer lies between them.",
    grade: Level::Fail,
    needs: &[Need::Ops],
    params: &[
        Param { name: "share", default: 0.25, unit: "of font size", source: "tight lines share a few percent, letters collide well before a quarter (choice)" },
        Param { name: "hold", default: 0.3, unit: "s", source: "shorter moments are part of a move (choice)" },
        Param { name: "faint", default: 0.3, unit: "alpha", source: "a text that never gets over this alpha is decoration, such as a big pale number behind a heading (choice)" },
    ],
    proof: "The ink boxes (cut by their clips) move in straight lines between samples, and so do font sizes and alphas. Two boxes \
        enter each other by the smaller of their overlaps along x and along y, and each overlap is the least of four linear \
        functions of time; the fault, that this exceeds the share of one font size or of the other (that is, of the smaller) \
        while both texts are settled, is two sets of linear conditions, solved exactly up to rounding (1e-9 of the largest \
        coordinate). Whether a word lies in the box of its line, and whether the middle of a letter lies in the box of the \
        other, are linear conditions too. A turned text has its four corners: two such texts are apart when a line along a side \
        of one of them parts them, and as corners move in straight lines, one that parts them at two samples does so between them.",
    limits: "The ink box is trusted, so a box wider than its letters gives a false overlap and the recorder must give ink. Not tested: a pair \
        with the same string or the same id (a shadow); a text whose string is part of the other one and which lies in the box \
        of the other (the spoken word of a caption, drawn again), so such a word over the wrong place of its own line is not \
        found; two single letters of which neither has its middle in the box of the other (neighbours in a word); a faint \
        text; a pale backdrop (at least 2.5 times as large, drawn first, with a contrast against its ground under the limit of \
        text.contrast, while the text over it reads well), such as a big number behind a heading; whether the letters of two turned texts touch when their slanted boxes enter each other by more than that, which gives UNSURE. A solid layer painted between two texts hides their overlap; a layer that may hide it gives UNSURE.",
    fix: "move one of them, or end the first before the second appears",
};
struct Overlap;
impl Check for Overlap {
    fn law(&self) -> &'static Law {
        &OVERLAP
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let (share, hold) = (cx.param(&OVERLAP, "share"), cx.param(&OVERLAP, "hold"));
        let least = cx.param(&OVERLAP, "faint").max(SEEN);
        let (limit, part) = (cx.param(&CONTRAST, "min_ratio"), cx.param(&CONTRAST, "share"));
        let tr = tracks(film, is_text);
        let info: Vec<(f64, f64)> = tr.iter().map(|t| floor_of(t, film)).collect();
        // for each text: its string and its alpha at every step, and the box that holds all it does
        let said: Vec<Vec<String>> = tr.iter().map(|t| t.steps.iter().map(|s| plain(s.get(film))).collect()).collect();
        let seen: Vec<Vec<f64>> = tr.iter().map(|t| t.steps.iter().map(|s| alpha(s.get(film))).collect()).collect();
        let reach: Vec<Option<Rect>> =
            tr.iter().map(|t| t.steps.iter().map(|s| s.get(film).bbox).reduce(join)).collect();
        // is a text a pale backdrop in a sample? Asked once, since a text may meet many others
        let mut backdrop: HashMap<(usize, usize), bool> = HashMap::new();
        for i in 0..tr.len() {
            for j in i + 1..tr.len() {
                let (a, b) = (&tr[i], &tr[j]);
                if info[i].0 < least || info[j].0 < least {
                    continue;
                }
                let first = |t: &Track| t.steps[0].sample;
                let last = |t: &Track| t.steps[t.steps.len() - 1].sample;
                let (lo, hi) = (first(a).max(first(b)), last(a).min(last(b)));
                if lo > hi {
                    continue;
                }
                let (oa, ob) = (a.steps[0].get(film), b.steps[0].get(film));
                if oa.id.is_some() && oa.id == ob.id {
                    continue;
                }
                let run: Vec<usize> = (lo..=hi).collect();
                let get = |t: &Track, s: usize| t.steps[s - first(t)];
                let (at_a, at_b) = (lo - first(a), lo - first(b));
                // two texts that never come near each other: they were tested, and quickly
                if reach[i].zip(reach[j]).and_then(|(p, q)| meet(p, q)).is_none() {
                    let shown = |k: usize| seen[i][at_a + k] > info[i].1 && seen[j][at_b + k] > info[j].1;
                    if (0..run.len()).any(|k| shown(k) && said[i][at_a + k] != said[j][at_b + k]) {
                        out.tested();
                    }
                    continue;
                }
                let two: Vec<Terms> = (0..run.len())
                    .map(|k| {
                        let (p, q) = (get(a, run[k]).get(film), get(b, run[k]).get(film));
                        two_texts(p, &said[i][at_a + k], q, &said[j][at_b + k])
                    })
                    .collect();
                let is_two = |k: usize| two[k].iter().any(|t| t.iter().all(|x| *x > 0.0));
                if two.iter().all(|t| t.is_empty()) {
                    continue;
                }
                if run.iter().any(|s| get(a, *s).get(film).rings.is_some() || get(b, *s).get(film).rings.is_some()) {
                    let of = |t: &Track, k: usize| get(t, run[k]).get(film);
                    let shown = |k: usize| seen[i][at_a + k] > info[i].1 && seen[j][at_b + k] > info[j].1;
                    let turned =
                        |k: usize| Turned::new(of(a, k), &said[i][at_a + k], of(b, k), &said[j][at_b + k], share);
                    let pairs: Vec<Option<Turned>> =
                        (0..run.len()).map(|k| shown(k).then(|| turned(k)).flatten()).collect();
                    let frames = film.header.sampling == Sampling::Frames;
                    let hidden = |k: usize| {
                        let (p, q) = (get(a, run[k]).op, get(b, run[k]).op);
                        let ops = film.samples[run[k]].ops.as_deref().unwrap_or(&[]);
                        let both = meet(shows(of(a, k)), shows(of(b, k)));
                        both.is_none_or(|r| covered(&ops[..p.max(q)], p.min(q), r) == Cover::Yes)
                    };
                    if pairs.iter().any(|p| p.is_some()) {
                        out.tested();
                    }
                    let mut open = None;
                    for (k, p) in pairs.iter().enumerate() {
                        let Some(p) = p else { continue };
                        let next = pairs.get(k + 1).and_then(|n| n.as_ref()).filter(|_| !frames);
                        if open.is_none() && !p.apart(next.unwrap_or(p)) && !hidden(k) {
                            open = Some(k);
                        }
                    }
                    if let Some(k) = open {
                        let (p, t) = (pairs[k].as_ref().map_or(0.0, |p| p.deep()), film.samples[run[k]].t);
                        out.unsure(format!(
                            "\"{}\" or \"{}\" is turned, and at {t:.2} s {}: whether their letters touch is not worked out",
                            string(of(a, k)),
                            string(of(b, k)),
                            if p > 0.0 { format!("their slanted boxes enter each other by {} px", px(p)) } else { "they pass close to each other between two samples".into() }
                        ));
                    }
                    continue;
                }
                let st = |t: &Track, s: usize| {
                    let o = get(t, s).get(film);
                    (shows(o), o.text.as_ref().expect("a text").px, alpha(o))
                };
                let mut maybe = vec![false; run.len()];
                let mut gate = vec![1.0; run.len()];
                for (k, s) in run.iter().enumerate() {
                    let (sa, sb) = (get(a, *s), get(b, *s));
                    let (ra, rb) = (st(a, *s).0, st(b, *s).0);
                    if let Some(x) = meet(ra, rb) {
                        let ops = film.samples[*s].ops.as_deref().unwrap_or(&[]);
                        let (low, up) = (sa.op.min(sb.op), sa.op.max(sb.op));
                        // a big pale number under a heading: the heading reads well over it
                        let deep = x[2].min(x[3]) > share * st(a, *s).1.min(st(b, *s).1);
                        let is_pale = || {
                            let sheet = Sheet::new(ops);
                            behind(film, &sheet, low, limit, part) && pale(film, &sheet, low, limit, part)
                        };
                        if deep && *backdrop.entry((*s, low)).or_insert_with(is_pale) {
                            gate[k] = -1.0;
                            continue;
                        }
                        match covered(&ops[..up], low, x) {
                            Cover::Yes => gate[k] = -1.0,
                            Cover::Maybe => maybe[k] = true,
                            Cover::No => {}
                        }
                    }
                }
                let settled = |k: usize| st(a, run[k]).2 > info[i].1 && st(b, run[k]).2 > info[j].1 && gate[k] > 0.0;
                if !(0..run.len()).any(settled) {
                    continue;
                }
                if (0..run.len()).any(|k| settled(k) && is_two(k)) {
                    out.tested();
                }
                // deeper than a quarter of the smaller size: deeper than a quarter of the one size, or of the other
                let vals: Vec<Terms> = (0..run.len())
                    .map(|k| {
                        let ((ra, pa, aa), (rb, pb, ab)) = (st(a, run[k]), st(b, run[k]));
                        [share * pa, share * pb]
                            .iter()
                            .flat_map(|thr| two[k].iter().map(move |t| (thr, t)))
                            .map(|(thr, t)| {
                                let mut c = vec![aa - info[i].1, ab - info[j].1, gate[k]];
                                c.extend(t);
                                for axis in 0..2 {
                                    let ((a0, a1), (b0, b1)) = (edges(ra, axis), edges(rb, axis));
                                    c.extend([a1 - b0 - thr, b1 - a0 - thr, a1 - a0 - thr, b1 - b0 - thr]);
                                }
                                c
                            })
                            .collect()
                    })
                    .collect();
                let depth_at = |k: usize| {
                    let (ra, rb) = (st(a, run[k]).0, st(b, run[k]).0);
                    let o = |axis: usize| {
                        let ((a0, a1), (b0, b1)) = (edges(ra, axis), edges(rb, axis));
                        a1.min(b1) - a0.max(b0)
                    };
                    o(0).min(o(1))
                };
                let thr_at = |k: usize| share * st(a, run[k]).1.min(st(b, run[k]).1);
                let time = |k: usize| film.samples[run[k]].t;
                let case = |k: usize| {
                    let (ra, rb) = (st(a, run[k]).0, st(b, run[k]).0);
                    let (sa_, sb_) = (string(get(a, run[k]).get(film)), string(get(b, run[k]).get(film)));
                    Case {
                        measured: depth_at(k),
                        seen: vec![
                            Seen { id: name_of(get(a, run[k]).get(film)), t: time(k), bbox: Some(ra) },
                            Seen { id: name_of(get(b, run[k]).get(film)), t: time(k), bbox: Some(rb) },
                        ],
                        message: format!(
                            "\"{sa_}\" and \"{sb_}\" overlap by {} px ({}), and {} px is the most for font sizes {} and {}",
                            px(depth_at(k)),
                            rect_text(meet(ra, rb).unwrap_or([0.0; 4])),
                            px(thr_at(k)),
                            px(st(a, run[k]).1),
                            px(st(b, run[k]).1)
                        ),
                    }
                };
                let all: Vec<Rect> = (0..run.len()).flat_map(|k| [st(a, run[k]).0, st(b, run[k]).0]).collect();
                let c = max_abs(&film.header.size).max(all.iter().map(|r| max_abs(r)).fold(0.0, f64::max));
                let e =
                    Emit { film, law: &OVERLAP, run: &run, hold, scale: c, limit: 0.0, unit: "px", level: Level::Fail };
                let n0 = out.findings.len();
                e.spans(out, &fault_spans(film, &run, &vals), &|k| depth_at(k) - thr_at(k), &case, &|k| {
                    maybe[k] || get(a, run[k]).get(film).inexact || get(b, run[k]).get(film).inexact
                });
                for f in &mut out.findings[n0..] {
                    let k = (0..run.len()).find(|k| time(*k) == f.seen[0].t).unwrap_or(0);
                    f.limit = thr_at(k);
                }
            }
        }
    }
}

// ---------------------------------------------------------------- text.contrast
static CONTRAST: Law = Law {
    id: "text.contrast",
    title: "Text differs from what lies under it",
    law: "Settled text that is meant to be read now has no tenth of its ink box on which its WCAG contrast ratio against what lies under it is under 3.",
    grade: Level::Fail,
    needs: &[Need::Ops],
    params: &[
        Param { name: "min_ratio", default: 3.0, unit: "ratio", source: "WCAG 2.2 SC 1.4.3, large text (18 point, or 14 point bold). The user's own number replaces it and turns the INFO band into a FAIL limit" },
        Param { name: "info_ratio", default: 4.5, unit: "ratio", source: "WCAG 2.2 SC 1.4.3, all other text. A film has no points, so whether a text is large is not known: a ratio from min_ratio up to this is INFO unless the user stated min_ratio" },
        Param { name: "share", default: 0.1, unit: "of the ink box", source: "a tenth of the letters is a word, not a speck (choice)" },
        Param { name: "hold", default: 0.3, unit: "s", source: "shorter moments are part of a move (choice)" },
        Param { name: "faint", default: 0.3, unit: "alpha", source: "WCAG 2.2 SC 1.4.3 leaves out pure decoration. A text that never gets over this alpha is taken as such, and only gives INFO (choice)" },    ],
    proof: "Layers are composited on sRGB codes, as a canvas does. The ink box, cut to the frame, is cut along the edge of every layer \
        under it; a layer with an outline is first cut into rectangles that it covers and small ones that the outline crosses. \
        In each cell the ground is a colour known as a range per channel (a solid layer gives one value, a gradient the range that \
        it has under the text, an unknown paint everything). Luminance rises with each channel and contrast is monotone in each luminance, so the \
        best contrast a cell can have is exact in the range. A FAIL needs the best case of cells holding the share of the \
        ink box to be under the limit; where only the worst case is under it the answer is UNSURE.",
    limits: "WCAG leaves out decoration, logos and controls that are off, and a film does not say which text is one. So a low contrast \
        is told as INFO, not FAIL, for: a text that never gets over the alpha faint; a text without a letter or a number (a big \
        quote mark); a text with one at least 2.5 times smaller over it that reads well (a big number behind a heading); a text \
        that never gets to an alpha of 0.95 and would read well at 1 (a watermark, a line that is not sung yet); and a text that \
        later comes to read well, for as long as it takes to read it, because its own colour changes or that of the thing it stands on, \
        smaller than half the frame (a button that is off, a placeholder that gives way to what is typed). \
        Any other text is judged by what the viewer gets. It must be readable for as long as it takes to read it (hold, or 20 \
        characters a second) at one time, or every moment at which it is hard to read is a FAIL. Before that time and after it, \
        two things are told apart. It is not shown where it has the colour of its ground: a contrast up to 1.05 and no channel \
        more than 8 codes apart, on all but a hundredth of its box (choice: at 1.10 a big pale title is seen). Before \
        it has been read that is INFO, however long it lasts, when it comes to be readable because the text or a thing under it \
        moves or fades, and UNSURE when it can be read from one frame to the next: a cut to another scene and a ground that \
        comes too late are the same in the film. A change more than 8 times as large as the change next to it is such a jump, also \
        when the thing drifts or creeps on after it (choice: an exponential ease-out over four frames has 5.7). After it has been read it is INFO, and may come at once. The message says until \
        when it is not visible, for how long, and when it is faint for hold seconds or longer in between. Otherwise the text is seen and not readable: that is INFO for a second in one \
        stretch (choice: a slow slide or wipe takes less) when what makes it readable, or ends that, moves or fades, and a FAIL \
        when it is longer or comes from one frame to the next. A film with few samples does not tell how a text comes in or \
        goes, and gives UNSURE. A real fault of one of these kinds is told as INFO only: a title that is \
        white on white for three seconds after it was read is not reported as a fault. A soft shadow or glow that carries the letters gives UNSURE; an outline that is \
        wide enough (4 percent of the font size on each side) is what the letters are read against. When a text is drawn twice in \
        one place, the last copy counts. A text over text of its own colour is left to text.overlap. A solid layer painted over the \
        text hides its cells from the count; one that lets light through and lies over all of the text takes light from it, like a \
        fade; any other later layer makes its cells possible only, and where it is a known colour that lets light through (rain, \
        confetti) no larger share than its own shapes cover. An unknown blend mode or effect makes the ground unknown. \
        With more than 500 things over and under one text the answer is UNSURE. \
        Decided at the samples; a sample holds until the next. Without header.background the ground under everything is unknown.",
    fix: "darken or lighten the text or what lies under it, or put a plain layer between them",
};
struct Contrast;
impl Check for Contrast {
    fn law(&self) -> &'static Law {
        &CONTRAST
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let stated = cx.stated(&CONTRAST, "min_ratio");
        let (limit, info) = (cx.param(&CONTRAST, "min_ratio"), cx.param(&CONTRAST, "info_ratio"));
        let (share, hold) = (cx.param(&CONTRAST, "share"), cx.param(&CONTRAST, "hold"));
        let (least, faint_stated) = (cx.param(&CONTRAST, "faint"), cx.stated(&CONTRAST, "faint"));
        let frame = [0.0, 0.0, film.header.size[0], film.header.size[1]];
        let all = tracks(film, is_text);
        // a scene that fades in over a text takes light from it like a fade of the text itself
        let mut lights: Vec<Vec<f64>> = all.iter().map(|t| Vec::with_capacity(t.steps.len())).collect();
        walk(film, &all, |sheet, n, k| {
            let i = all[n].steps[k].op;
            let ink = region(&sheet.ops[i]).and_then(|r| meet(r, frame));
            lights[n].push(ink.map_or(0.0, |r| alpha(&sheet.ops[i]) * light_left(sheet, i, r)));
        });
        let peaks: Vec<f64> = lights.iter().map(|l| l.iter().copied().fold(0.0, f64::max)).collect();
        // how each text reads at each sample
        let mut told: Vec<Vec<Told>> = all.iter().map(|t| Vec::with_capacity(t.steps.len())).collect();
        let mut last: Vec<Option<Last>> = all.iter().map(|_| None).collect();
        walk(film, &all, |sheet, n, k| {
            let (peak, i) = (peaks[n], all[n].steps[k].op);
            if peak < SEEN || lights[n][k] <= peak * SETTLED * (1.0 - 1e-9) || drawn_again(sheet.ops, i, frame) {
                return told[n].push(Told::default());
            }
            let Some(at) = Place::of(film, sheet, i) else { return told[n].push(Told::default()) };
            let (key, was) = (at.key(sheet, i), last[n].take());
            let o = &sheet.ops[i];
            let halo = o.text.as_ref().is_some_and(|x| x.halo);
            // with the same things in its place it reads the same
            let same = was.filter(|l| l.key == key);
            let mut step = Told::default();
            step.reads = match &same {
                Some(l) => l.step.reads,
                None if reads_well(film, sheet, &at, i, limit.max(info)) => Some(Reads::WELL),
                None => reads_at(film, sheet, &at, i, limit, info, false),
            };
            step.low = step.reads.is_some_and(|r| r.sure >= share) && !halo;
            // what is measured under the limit, and why it is still no fault
            step.meant = if peak < least {
                Some(format!("at an alpha of {peak:.2} at most it is taken as decoration"))
            } else if !step.low {
                None
            } else if let Some(l) = same.as_ref().filter(|l| l.version == sheet.version) {
                l.step.meant.clone()
            } else if !string(o).chars().any(|c| c.is_alphanumeric()) {
                Some("it has no letter and no number, so it is taken as decoration".into())
            } else if behind(film, sheet, i, limit, share) {
                Some("a smaller text lies over it and reads well, so it is taken as decoration".into())
            } else if peak < SETTLED
                && !faint_stated
                && reads_at(film, sheet, &at, i, limit, info, true).is_some_and(|r| r.possible < share)
            {
                Some(format!(
                    "its colour reads well and only its alpha of {peak:.2} is low, so it is taken as dimmed on purpose"
                ))
            } else {
                None
            };
            if peak >= least && !step.low && step.reads.is_some_and(|r| r.possible >= share) {
                let known = same.and_then(|l| l.step.doubt);
                step.doubt = Some(known.unwrap_or_else(|| why(film, sheet, i, limit)));
            }
            last[n] = Some(Last { key, version: sheet.version, step: step.clone() });
            told[n].push(step);
        });
        for (t, told) in all.iter().zip(told) {
            let run: Vec<usize> = t.steps.iter().map(|s| s.sample).collect();
            let op = |k: usize| t.steps[k].get(film);
            let rows: Vec<Option<Reads>> = told.iter().map(|s| s.reads).collect();
            if rows.iter().all(|r| r.is_none()) {
                continue;
            }
            out.tested();
            let halo = |k: usize| op(k).text.as_ref().is_some_and(|x| x.halo);
            let low = |k: usize| told[k].low;
            let well = |k: usize| rows[k].is_some_and(|r| r.possible < share);
            let mut meant: Vec<Option<String>> = told.iter().map(|s| s.meant.clone()).collect();
            let life = Life { film, track: t, rows: &rows, low: &low, limit, share, hold };
            // a text that gets its colour, or a button that gets its own, was waiting for it; one that nobody could see was not
            let waits: Vec<bool> = (0..run.len()).map(|k| low(k) && meant[k].is_none()).collect();
            for (_, _, a, b) in flag_spans(film, &run, &waits).into_iter().filter(|s| !life.never_seen(s.2, s.3 + 1)) {
                let Some(w) = wakes(film, t, b, &rows, &well, hold) else { continue };
                if tone(op(w)) != tone(op(b)) || switched(film, t.steps[b], t.steps[w]) {
                    let at = film.samples[run[w]].t;
                    let gone = life.hidden(a, b + 1).map_or(String::new(), |g| format!("it is {g}; "));
                    let why = format!("{gone}it reads well from {at:.1} s on, so it is taken as not active yet");
                    meant[a..=b].fill(Some(why));
                }
            }
            // everything else is judged by what the viewer gets
            let mut open: Vec<Option<String>> = vec![None; run.len()];
            for (k, v) in life.judge().into_iter().enumerate() {
                match v {
                    Some(Fate::Meant(why)) if meant[k].is_none() => meant[k] = Some(why),
                    Some(Fate::Unsure(why)) if meant[k].is_none() => open[k] = Some(why),
                    _ => {}
                }
            }
            let fail: Vec<bool> = (0..run.len()).map(|k| low(k) && meant[k].is_none() && open[k].is_none()).collect();
            let mild: Vec<bool> = (0..run.len()).map(|k| low(k) && meant[k].is_some()).collect();
            let soft: Vec<bool> = (0..run.len())
                .map(|k| !stated && !low(k) && !halo(k) && rows[k].is_some_and(|r| r.soft >= share))
                .collect();
            // one sentence for each reason, with the first and the last time it holds
            let mut said: Vec<(&str, &str, usize, usize)> = Vec::new();
            for (k, reason) in told
                .iter()
                .zip(&open)
                .enumerate()
                .filter_map(|(k, (s, o))| Some((k, o.as_deref().or(s.doubt.as_deref())?)))
            {
                let name = string(op(k));
                match said.iter_mut().find(|s| s.0 == name && s.1 == reason) {
                    Some(s) => s.3 = k,
                    None => said.push((name, reason, k, k)),
                }
            }
            for (name, reason, a, b) in said {
                let (from, to) = (film.samples[run[a]].t, film.hold(run[b]).1);
                out.unsure(format!("\"{name}\" may be hard to read from {from:.1} s to {to:.1} s: {reason}"));
            }
            let boxes: Vec<Rect> = (0..run.len()).map(|k| shows(op(k))).collect();
            let c = max_abs(&film.header.size).max(boxes.iter().map(|r| max_abs(r)).fold(0.0, f64::max));
            for (flags, level, lim) in
                [(&fail, Level::Fail, limit), (&mild, Level::Info, limit), (&soft, Level::Info, info)]
            {
                let spans: Vec<(f64, f64)> = flag_spans(film, &run, flags).iter().map(|s| (s.0, s.1)).collect();
                let of = |k: usize| {
                    rows[k].map_or((f64::MAX, 0.0), |r| {
                        if lim == limit {
                            (r.best_sure, r.sure)
                        } else {
                            (r.best_soft, r.soft)
                        }
                    })
                };
                let case = |k: usize| Case {
                    measured: of(k).0,
                    seen: vec![Seen { id: name_of(op(k)), t: film.samples[run[k]].t, bbox: Some(boxes[k]) }],
                    message: format!(
                        "\"{}\" has a contrast of {:.2}:1 at best on {:.0} percent of its box, and {lim}:1 is {}{}",
                        string(op(k)),
                        of(k).0,
                        of(k).1 * 100.0,
                        if stated {
                            "the limit you stated"
                        } else if lim == limit {
                            "the least for large text"
                        } else {
                            "the least for normal text (INFO)"
                        },
                        meant[k].as_ref().map_or(String::new(), |m| format!("; {m} (INFO)"))
                    ),
                };
                let e = Emit { film, law: &CONTRAST, run: &run, hold, scale: c, limit: lim, unit: "ratio", level };
                e.spans(out, &spans, &|k| lim - of(k).0, &case, &|_| false);
            }
        }
    }
}
/// What text.contrast finds for one text at one sample.
#[derive(Clone, Default)]
struct Told {
    /// None: it is not settled, or not seen
    reads: Option<Reads>,
    low: bool,
    /// why a low contrast is no fault
    meant: Option<String>,
    /// why it cannot be told
    doubt: Option<String>,
}
/// The same for the sample before, and what it depends on.
struct Last {
    key: Vec<u32>,
    version: u32,
    step: Told,
}
/// Goes through the film once, sample by sample, and calls f for every text there: the sheet, the number of its track and
/// the position in the track. What an operation of a sample costs to work out is so paid once for all texts.
fn walk<'a>(film: &'a Film, all: &[Track], mut f: impl FnMut(&Sheet<'a>, usize, usize)) {
    let mut here: Vec<Vec<(usize, usize)>> = vec![Vec::new(); film.samples.len()];
    for (n, t) in all.iter().enumerate() {
        for (k, s) in t.steps.iter().enumerate() {
            here[s.sample].push((n, k));
        }
    }
    let mut sheet: Option<Sheet<'a>> = None;
    for (s, texts) in film.samples.iter().zip(here).filter(|x| !x.1.is_empty()) {
        let ops = s.ops.as_deref().unwrap_or(&[]);
        match &mut sheet {
            Some(sheet) => sheet.turn(ops),
            None => sheet = Some(Sheet::new(ops)),
        }
        let sheet = sheet.as_ref().expect("just set");
        texts.into_iter().for_each(|(n, k)| f(sheet, n, k));
    }
}
/// Is the text drawn once more, later and over all of itself? Then this copy is its shadow or its outline, and the last copy
/// is what a reader reads.
fn drawn_again(ops: &[Op], oi: usize, frame: Rect) -> bool {
    let o = &ops[oi];
    let (Some(r), by) = (region(o).and_then(|r| meet(r, frame)), PLACE * o.text.as_ref().map_or(0.0, |t| t.px)) else {
        return false;
    };
    ops[oi + 1..].iter().any(|p| {
        // the strings last: with many texts in a frame they are the slow part
        is_text(p)
            && alpha(p) >= SEEN
            && region(p).is_some_and(|q| holds([q[0] - by, q[1] - by, q[2] + 2.0 * by, q[3] + 2.0 * by], r))
            && plain(p) == plain(o)
    })
}
/// How many times larger a text must be than the text over it to be its backdrop: a big number or a big word behind a heading.
const BACKDROP: f64 = 2.5;
/// Is the text hard to tell from its ground?
pub fn pale(film: &Film, sheet: &Sheet, oi: usize, limit: f64, share: f64) -> bool {
    reads(film, sheet, oi, limit, limit, false).is_some_and(|r| r.sure >= share)
}
/// Does a much smaller text lie over this one, and read well there?
fn behind(film: &Film, sheet: &Sheet, oi: usize, limit: f64, share: f64) -> bool {
    let (ops, o) = (sheet.ops, &sheet.ops[oi]);
    let px = |p: &Op| p.text.as_ref().map_or(f64::MAX, |t| t.px);
    let Some(r) = region(o) else { return false };
    (oi + 1..ops.len()).any(|j| {
        let p = &ops[j];
        is_text(p)
            && px(p) * BACKDROP <= px(o)
            && alpha(p) >= SETTLED
            && region(p).is_some_and(|q| meet(q, r).is_some())
            && reads(film, sheet, j, limit, limit, false).is_some_and(|x| x.possible < share)
    })
}
/// Does the text stand on a thing of its own, such as a button, that has another colour at the other step? The ground of a
/// scene is no such thing: it fills half of the frame or more.
fn switched(film: &Film, a: Step, b: Step) -> bool {
    let whole = film.header.size[0] * film.header.size[1];
    let under = |s: Step| {
        let ink = region(s.get(film))?;
        let ops = film.samples[s.sample].ops.as_deref().unwrap_or(&[]);
        let holds_it = |o: &&Op| {
            matches!(o.kind, OpKind::Fill | OpKind::Image) && alpha(o) > 0.0 && region(o).is_some_and(|r| holds(r, ink))
        };
        ops[..s.op].iter().rev().find(holds_it).filter(|o| o.bbox[2] * o.bbox[3] < whole / 2.0)
    };
    let (Some(p), Some(q)) = (under(a), under(b)) else { return false };
    let near = |x: f64, y: f64| (x - y).abs() <= 0.1 * x.max(y);
    (&p.id, p.kind) == (&q.id, q.kind) && near(p.bbox[2], q.bbox[2]) && near(p.bbox[3], q.bbox[3]) && tone(p) != tone(q)
}
/// The colours of an operation, wherever they lie in it.
pub fn tone(o: &Op) -> (Option<Vec<[f64; 4]>>, f64) {
    let colours = o.paint.as_ref().map(|p| match p {
        Paint::Solid(c) => vec![*c],
        Paint::Linear { stops, .. } => stops.iter().map(|s| s.1).collect(),
        Paint::Range { range } => range.to_vec(),
    });
    (colours, o.alpha)
}
/// The step at which a text that is hard to read up to step b comes to read well, for long enough to be read (20 characters a
/// second, as in text.time): the same words, or other words that got a new colour on the same ground (a placeholder that gives
/// way to what is typed). None: it does not.
fn wakes(
    film: &Film,
    t: &Track,
    b: usize,
    rows: &[Option<Reads>],
    well: &dyn Fn(usize) -> bool,
    hold: f64,
) -> Option<usize> {
    let op = |k: usize| t.steps[k].get(film);
    // a text that was settled at once has no colours of its ground written down
    let under = |k: usize| {
        rows[k].and_then(|r| r.under).or_else(|| {
            let sheet = Sheet::new(film.samples[t.steps[k].sample].ops.as_deref().unwrap_or(&[]));
            reads(film, &sheet, t.steps[k].op, 0.0, 0.0, false).and_then(|r| r.under)
        })
    };
    let ground = rows[b].and_then(|r| r.under);
    let run: Vec<usize> = t.steps.iter().map(|s| s.sample).collect();
    let need = |k: usize| hold.max(string(op(k)).chars().count() as f64 / PACE);
    let flags =
        |same: &dyn Fn(usize) -> bool| (0..rows.len()).map(|k| k > b && well(k) && same(k)).collect::<Vec<bool>>();
    let first =
        |flags: &[bool]| flag_spans(film, &run, flags).into_iter().find(|s| s.1 - s.0 >= need(s.2) - 1e-9).map(|s| s.2);
    let words = plain(op(b));
    let one = |k: usize| plain(op(k)) == words;
    // the ground is only asked for where the words differ and something at all could come of it
    let may = |k: usize| one(k) || tone(op(k)) != tone(op(b));
    first(&flags(&may))?;
    first(&flags(&|k| one(k) || (may(k) && under(k) == ground)))
}

// ---------------------------------------------------------------- text.font
static FONT: Law = Law {
    id: "text.font",
    title: "Every font that a text asks for did load",
    law: "The first font family named by a text is there, as far as the recording can tell.",
    grade: Level::Fail,
    needs: &[Need::Ops],
    params: &[],
    proof: "A plain fact of the recording: the header lists each family and whether it is there. The canvas recorder finds out by \
        measuring: a text set in the family and then in each of three plain fonts is as wide as in those fonts alone, for all of \
        them, only when the family is not there. A text whose first family has loaded false was drawn in another face, with other \
        widths, so every box and line break of it is suspect.",
    limits: "A family that is not listed is not tested (the recorder did not say). One that is listed without loaded gives UNSURE. \
        A family that is listed more than once \
        has loaded when one of its lines says so. Only the first name of a stack is read. A font that comes with some systems \
        and not with others (Georgia, Segoe UI and the like; the list is in the code) gives INFO: a stack that starts with it is written to \
        fall back. Names are compared without regard to case.",
    fix: "load the font before recording, or name a font that is installed",
};
struct Font;
/// Fonts that come with Windows, macOS, iOS, Android or a Linux desktop, from the font lists of their makers. A page that
/// names one of these first and a plain font last asks for "the usual one here".
const SYSTEM: &[&str] = &[
    "-apple-system",
    "BlinkMacSystemFont",
    "SF Pro",
    "SF Pro Text",
    "SF Pro Display",
    "SF Mono",
    "New York",
    "Helvetica",
    "Helvetica Neue",
    "Arial",
    "Arial Black",
    "Arial Narrow",
    "Avenir",
    "Avenir Next",
    "Futura",
    "Gill Sans",
    "Optima",
    "Baskerville",
    "Didot",
    "Hoefler Text",
    "Palatino",
    "American Typewriter",
    "Menlo",
    "Monaco",
    "Segoe UI",
    "Segoe UI Variable",
    "Segoe Print",
    "Segoe Script",
    "Times",
    "Times New Roman",
    "Georgia",
    "Garamond",
    "Cambria",
    "Calibri",
    "Candara",
    "Constantia",
    "Corbel",
    "Consolas",
    "Courier",
    "Courier New",
    "Verdana",
    "Tahoma",
    "Trebuchet MS",
    "Impact",
    "Comic Sans MS",
    "Book Antiqua",
    "Palatino Linotype",
    "Century Gothic",
    "Franklin Gothic Medium",
    "Lucida Console",
    "Lucida Grande",
    "Lucida Sans",
    "Lucida Sans Unicode",
    "Lucida Bright",
    "Bahnschrift",
    "Roboto",
    "Droid Sans",
    "Ubuntu",
    "Cantarell",
    "Oxygen",
    "Oxygen-Sans",
    "Liberation Sans",
    "Liberation Serif",
    "Liberation Mono",
    "DejaVu Sans",
    "DejaVu Serif",
    "DejaVu Sans Mono",
    "Apple Color Emoji",
    "Segoe UI Emoji",
    "Noto Color Emoji",
];
fn first_family(f: &str) -> String {
    f.split(',').next().unwrap_or("").trim().trim_matches(|c| c == '"' || c == '\'').trim().to_string()
}
impl Check for Font {
    fn law(&self) -> &'static Law {
        &FONT
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        if film.header.fonts.is_empty() {
            out.skip("the film lists no fonts, so there is nothing to compare");
            return;
        }
        let state = |fam: &str| {
            // a family may be listed once for each weight or file: one of them loaded is enough to draw with it
            let of: Vec<Option<bool>> =
                (film.header.fonts.iter()).filter(|f| f.family.eq_ignore_ascii_case(fam)).map(|f| f.loaded).collect();
            let known = if of.contains(&Some(true)) {
                Some(true)
            } else if of.contains(&None) {
                None
            } else {
                Some(false)
            };
            (!of.is_empty()).then_some(known)
        };
        let mut names: Vec<String> = film
            .samples
            .iter()
            .flat_map(|s| s.ops.iter().flatten())
            .filter(|o| is_text(o))
            .filter_map(|o| o.text.as_ref().and_then(|t| t.family.as_deref()).map(first_family))
            .collect();
        names.sort();
        names.dedup();
        for fam in names.into_iter().filter(|f| !f.is_empty()) {
            let Some(loaded) = state(&fam) else { continue };
            let has = |s: usize| {
                film.samples[s].ops.iter().flatten().any(|o| {
                    is_text(o)
                        && o.text
                            .as_ref()
                            .and_then(|t| t.family.as_deref())
                            .is_some_and(|f| first_family(f).eq_ignore_ascii_case(&fam))
                })
            };
            let system = SYSTEM.iter().any(|s| s.eq_ignore_ascii_case(&fam));
            if loaded.is_none() {
                out.unsure(format!("whether texts are drawn with {fam} is not known: the recorder could not tell it from the fonts that would take its place"));
            }
            for run in runs(film, has) {
                out.tested();
                if loaded != Some(false) {
                    continue;
                }
                let at = |s: usize| {
                    film.samples[s]
                        .ops
                        .iter()
                        .flatten()
                        .find(|o| {
                            is_text(o)
                                && o.text
                                    .as_ref()
                                    .and_then(|t| t.family.as_deref())
                                    .is_some_and(|f| first_family(f).eq_ignore_ascii_case(&fam))
                        })
                        .expect("a text")
                };
                let o = at(run[0]);
                out.push(Finding {
                    check: FONT.id,
                    level: if system { Level::Info } else { Level::Fail },
                    from: film.samples[run[0]].t,
                    to: film.hold(run[run.len() - 1]).1,
                    line: film.lines[run[0]],
                    seen: vec![Seen { id: name_of(o), t: film.samples[run[0]].t, bbox: Some(o.bbox) }],
                    measured: 1.0,
                    limit: 0.0,
                    unit: "fact",
                    bound: 0.0,
                    basis: Basis::Record,
                    message: if system {
                        format!("\"{}\" is set in {fam}, which comes with some systems and was not on this one, so another font was drawn (INFO)", string(o))
                    } else {
                        format!("\"{}\" is set in {fam}, which was not there, so another font was drawn", string(o))
                    },
                    waived: None,
                });
            }
        }
    }
}

// ---------------------------------------------------------------- text.size
static SIZE: Law = Law {
    id: "text.size",
    title: "Text is big enough",
    law: "Settled text has a font size of at least min_share of the frame height.",
    grade: Level::Fail,
    needs: &[Need::Ops],
    params: &[
        Param { name: "min_share", default: 0.02, unit: "of frame height", source: "no standard fits all screens: this default only gives INFO (choice). A FAIL needs the user's own number" },
        Param { name: "tol", default: 0.5, unit: "px", source: "half a pixel: nobody can see less (choice)" },
        Param { name: "hold", default: 0.3, unit: "s", source: "shorter moments are part of a move (choice)" },
    ],
    proof: "The font size is a number in the recording, linear between samples, so the time it is under the limit is where a \
        linear function is above 0, solved exactly up to rounding. The limit is the user's own number, or an INFO default.",
    limits: "The font size, not the size of the letters on screen: a font with small letters looks smaller. Fading text is not \
        tested.",
    fix: "make the text larger",
};
struct Size;
impl Check for Size {
    fn law(&self) -> &'static Law {
        &SIZE
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let level = if cx.stated(&SIZE, "min_share") { Level::Fail } else { Level::Info };
        let (share, tol, hold) = (cx.param(&SIZE, "min_share"), cx.param(&SIZE, "tol"), cx.param(&SIZE, "hold"));
        let want = share * film.header.size[1];
        for t in tracks(film, is_text) {
            let (peak, floor) = floor_of(&t, film);
            if peak < SEEN {
                continue;
            }
            let run: Vec<usize> = t.steps.iter().map(|s| s.sample).collect();
            let size = |k: usize| t.steps[k].get(film).text.as_ref().expect("a text").px;
            let ok = |k: usize| alpha(t.steps[k].get(film)) > floor;
            if !(0..run.len()).any(ok) {
                continue;
            }
            out.tested();
            let vals: Vec<Terms> =
                (0..run.len()).map(|k| vec![vec![alpha(t.steps[k].get(film)) - floor, want - tol - size(k)]]).collect();
            let boxes: Vec<Rect> = (0..run.len()).map(|k| shows(t.steps[k].get(film))).collect();
            let name = string(t.steps[0].get(film)).to_string();
            let case = |k: usize| Case {
                measured: size(k),
                seen: vec![Seen { id: name_of(t.steps[k].get(film)), t: film.samples[run[k]].t, bbox: Some(boxes[k]) }],
                message: format!(
                    "\"{name}\" is set at {} px, and {} px ({share} of the frame height) is the least",
                    px(size(k)),
                    px(want)
                ),
            };
            let c = max_abs(&film.header.size);
            let e = Emit { film, law: &SIZE, run: &run, hold, scale: c, limit: want, unit: "px", level };
            e.spans(out, &fault_spans(film, &run, &vals), &|k| want - size(k), &case, &|k| {
                t.steps[k].get(film).inexact
            });
        }
    }
}

// ---------------------------------------------------------------- text.time
static TIME: Law = Law {
    id: "text.time",
    title: "Text stays long enough to be read",
    law: "A text that stays settled for a stretch of time has at most max_cps characters for each second of it.",
    grade: Level::Fail,
    needs: &[Need::Ops],
    params: &[Param { name: "max_cps", default: 20.0, unit: "characters a second", source: "our choice; this default only gives INFO. A FAIL needs the user's own number" }],
    proof: "The stretch is a run of samples, each holding until the next, and its length is a difference of two sample times; the \
        characters are counted in the string. The quotient is exact arithmetic. The limit is the user's own number, or an INFO default.",
    limits: "Reading speed depends on the reader, the language and the words. The time is the settled time, without fades, and a \
        text that is redrawn with a new string starts a new stretch. Text that is being typed or taken back letter by letter is \
        read when it is whole, so its steps are not tested. A row of short texts in one place, such as a counter, is told once. In \
        a sparse film a sample holds until the next, which can only make a stretch longer.",
    fix: "keep the text longer, or say less",
};
struct Time;
/// A stretch of time in which a text goes by too fast.
struct Fast {
    text: String,
    chars: f64,
    from: f64,
    to: f64,
    cps: f64,
    line: usize,
    seen: Seen,
    basis: Basis,
}
/// Makes one finding of a row of stretches, and empties it.
fn tell(row: &mut Vec<Fast>, max: f64, level: Level, out: &mut Out) {
    let n = row.len();
    let worst = row.iter().map(|f| f.cps).fold(0.0, f64::max);
    let Some((first, last)) = row.first().zip(row.last()) else { return };
    let message = if n == 1 {
        format!(
            "\"{}\" has {} characters and stays {:.2} s, which is {:.1} characters a second ({max} is the most)",
            first.text,
            first.chars,
            first.to - first.from,
            first.cps
        )
    } else {
        format!(
            "{n} texts follow each other in one place, from \"{}\" to \"{}\", at up to {worst:.1} characters a second ({max} is the most)",
            first.text, last.text
        )
    };
    out.push(Finding {
        check: TIME.id,
        level,
        from: first.from,
        to: last.to,
        line: first.line,
        seen: vec![first.seen.clone()],
        measured: worst,
        limit: max,
        unit: "characters a second",
        bound: 1e-9 * max.max(1.0),
        basis: if row.iter().all(|f| f.basis == Basis::Sample) { Basis::Sample } else { Basis::Between },
        message,
        waived: None,
    });
    row.clear();
}
impl Check for Time {
    fn law(&self) -> &'static Law {
        &TIME
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let level = if cx.stated(&TIME, "max_cps") { Level::Fail } else { Level::Info };
        let max = cx.param(&TIME, "max_cps");
        for t in tracks(film, is_text) {
            let (peak, floor) = floor_of(&t, film);
            if peak < SEEN {
                continue;
            }
            let run: Vec<usize> = t.steps.iter().map(|s| s.sample).collect();
            let key = |k: usize| (alpha(t.steps[k].get(film)) > floor, string(t.steps[k].get(film)).to_string());
            // is it a step of typing: is the next or the last text in this place the same with more letters?
            let step = |k: usize, e: usize| {
                let longer = |i: usize| {
                    let (s, of) = (string(t.steps[k].get(film)), string(t.steps[i].get(film)));
                    of.len() > s.len() && of.starts_with(s)
                };
                (e + 1 < run.len() && longer(e + 1)) || (k > 0 && longer(k - 1))
            };
            // too short stretches, each right after the other: a counter is one finding
            let mut row: Vec<Fast> = Vec::new();
            let mut k = 0;
            while k < run.len() {
                let (on, text) = key(k);
                let mut e = k;
                while e + 1 < run.len() && key(e + 1) == (on, text.clone()) {
                    e += 1;
                }
                if on {
                    out.tested();
                    let (from, to) = (film.samples[run[k]].t, film.hold(run[e]).1);
                    // the stretch ends when the picture changes, which is the next sample
                    let chars = text.chars().count() as f64;
                    let cps = if to > from { chars / (to - from) } else { f64::MAX };
                    if cps > max && !step(k, e) {
                        let o = t.steps[k].get(film);
                        let frames = film.header.sampling == Sampling::Frames;
                        let basis = if frames || e > k { Basis::Sample } else { Basis::Between };
                        if row.last().is_some_and(|l| l.to < from) {
                            tell(&mut row, max, level, out);
                        }
                        let seen = Seen { id: name_of(o), t: from, bbox: Some(shows(o)) };
                        row.push(Fast { text, chars, from, to, cps, line: film.lines[run[k]], seen, basis });
                    }
                }
                k = e + 1;
            }
            tell(&mut row, max, level, out);
        }
    }
}

// ---------------------------------------------------------------- text.hidden
static HIDDEN: Law = Law {
    id: "text.hidden",
    title: "Text is not partly covered",
    law: "Settled text is not covered by solid layers painted later over 5 to 95 percent of its ink box.",
    grade: Level::Info,
    needs: &[Need::Ops],
    params: &[
        Param {
            name: "least",
            default: 0.05,
            unit: "of the ink box",
            source: "under this the cover is an edge (choice)",
        },
        Param {
            name: "most",
            default: 0.95,
            unit: "of the ink box",
            source: "over this the text is hidden, which is another matter (choice)",
        },
        Param { name: "hold", default: 0.3, unit: "s", source: "shorter moments are part of a move (choice)" },
    ],
    proof: "Every layer is cut into rectangles that it covers and small ones that its outline crosses. Only what a solid layer covers for certain counts.",
    limits: "INFO only: a cover may be meant (a text sliding in from under a card). Text with rings is not tested. A text that is covered \
        whole is not seen, since it may wait there on purpose: declare it a subject with min_visible, and box.hidden finds it. \
        A text drawn over a thing, or close beside it, is not seen here either: declare the two apart, and box.apart measures it.",
    fix: "draw the text last, or move the cover",
};
struct Hidden;
impl Check for Hidden {
    fn law(&self) -> &'static Law {
        &HIDDEN
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let (least, most, hold) = (cx.param(&HIDDEN, "least"), cx.param(&HIDDEN, "most"), cx.param(&HIDDEN, "hold"));
        let frame = [0.0, 0.0, film.header.size[0], film.header.size[1]];
        let all = tracks(film, is_text);
        let floors: Vec<(f64, f64)> = all.iter().map(|t| floor_of(t, film)).collect();
        let mut shares: Vec<Vec<Option<f64>>> = all.iter().map(|t| Vec::with_capacity(t.steps.len())).collect();
        let mut last: Vec<Option<(Vec<u32>, Option<f64>)>> = vec![None; all.len()];
        walk(film, &all, |sheet, n, k| {
            let ((peak, floor), i) = (floors[n], all[n].steps[k].op);
            if peak < SEEN || alpha(&sheet.ops[i]) <= floor {
                return shares[n].push(None);
            }
            let key = match Place::of(film, sheet, i).filter(|_| sheet.ops[i].rings.is_none()) {
                Some(at) => at.key(sheet, i),
                None => vec![sheet.version],
            };
            let same = last[n].take().filter(|l| l.0 == key);
            let hidden = match same {
                Some(l) => l.1,
                None if hidden_at_most(sheet, i, frame) < least => Some(0.0),
                None => visible(sheet, &[i], frame, TILES).map(|v| 1.0 - v.1),
            };
            shares[n].push(hidden);
            last[n] = Some((key, hidden));
        });
        for (t, hidden) in all.iter().zip(shares) {
            let run: Vec<usize> = t.steps.iter().map(|s| s.sample).collect();
            if hidden.iter().all(|h| h.is_none()) {
                continue;
            }
            out.tested();
            let flags: Vec<bool> = hidden.iter().map(|h| h.is_some_and(|h| h >= least && h <= most)).collect();
            let spans: Vec<(f64, f64)> = flag_spans(film, &run, &flags).iter().map(|s| (s.0, s.1)).collect();
            let name = string(t.steps[0].get(film)).to_string();
            let case = |k: usize| Case {
                measured: hidden[k].unwrap_or(0.0),
                seen: vec![Seen {
                    id: name_of(t.steps[k].get(film)),
                    t: film.samples[run[k]].t,
                    bbox: Some(shows(t.steps[k].get(film))),
                }],
                message: format!(
                    "\"{name}\" is covered over {:.0} percent of its box by layers painted later",
                    hidden[k].unwrap_or(0.0) * 100.0
                ),
            };
            let e = Emit {
                film,
                law: &HIDDEN,
                run: &run,
                hold,
                scale: 1.0,
                limit: least,
                unit: "share",
                level: Level::Info,
            };
            e.spans(out, &spans, &|k| hidden[k].unwrap_or(0.0), &case, &|_| false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::*;
    use film_core::{
        config::Config,
        film::Film,
        model::{Line, Sample},
        testkit::*,
    };

    const SIZE: [f64; 2] = [1000.0, 1600.0];
    fn frames(setup: impl Fn(&mut Make), ops: impl Fn(usize, f64) -> Vec<Op>) -> Film {
        let mut m = Make::frames(SIZE, 30.0, 2.0, |k, t| Sample { ops: Some(ops(k, t)), ..at(t) });
        setup(&mut m);
        m.build()
    }
    fn sparse(setup: impl Fn(&mut Make), ops: impl Fn(f64) -> Vec<Op>) -> Film {
        let mut m = Make::sparse(SIZE, 30.0, 2.0);
        for t in [0.0, 1.0, 2.0] {
            m.sample(Sample { ops: Some(ops(t)), ..at(t) });
        }
        setup(&mut m);
        m.build()
    }
    fn go(c: Box<dyn Check>, f: &Film) -> film_core::report::CheckReport {
        one(c, f, &Config::default())
    }
    fn white_bg(m: &mut Make) {
        m.header.background = Some([255.0, 255.0, 255.0, 1.0]);
    }
    fn say(id: &str, s: &str, b: Rect, col: [f64; 3]) -> Op {
        Op { paint: Some(Paint::Solid([col[0], col[1], col[2], 1.0])), ..words(id, s, b) }
    }
    fn big(check: &str, p: &[(&str, f64)]) -> Config {
        let mut v = p.to_vec();
        v.push(("tol", 1.0));
        limits(check, &v)
    }

    // ---------- text.overlap
    /// a word of this size around a middle, turned by so many degrees
    fn slanted(id: &str, s: &str, m: [f64; 2], w: f64, h: f64, deg: f64) -> Op {
        let (c, n) = (deg.to_radians().cos(), deg.to_radians().sin());
        let ring: Vec<[f64; 2]> = [[-w, -h], [w, -h], [w, h], [-w, h]]
            .iter()
            .map(|p| [m[0] + (p[0] * c - p[1] * n) / 2.0, m[1] + (p[0] * n + p[1] * c) / 2.0])
            .collect();
        let ends = |i: usize| ring.iter().fold((f64::MAX, f64::MIN), |e, p| (e.0.min(p[i]), e.1.max(p[i])));
        let (x, y) = (ends(0), ends(1));
        let mut o = words(id, s, [x.0, y.0, x.1 - x.0, y.1 - y.0]);
        o.text.as_mut().unwrap().px = h;
        Op { rings: Some(vec![ring]), ..o }
    }
    #[test]
    fn turned_texts_are_tested_by_their_own_corners() {
        let ask = |a: Op, b: Op| go(Box::new(Overlap), &frames(|_| {}, |_, _| vec![a.clone(), b.clone()]));
        // side by side along a slope: their upright boxes overlap widely, they themselves are 60 px apart
        let line = |y: f64| slanted("a", "first line", [400.0, 400.0 + y], 500.0, 60.0, 35.0);
        let below =
            |y: f64| Op { id: Some("b".into()), ..slanted("b", "second one", [400.0, 400.0 + y], 500.0, 60.0, 35.0) };
        let r = ask(line(0.0), below(150.0));
        assert_eq!((r.verdict, r.tested > 0), (Verdict::Pass, true), "{r:?}");
        let r = ask(line(0.0), below(30.0));
        assert_eq!(r.verdict, Verdict::Unsure);
        assert!(r.unsure[0].contains("their slanted boxes enter each other by 35.4 px"), "{:?}", r.unsure);
        // the letters of a word along an arc are neighbours
        let arc: Vec<Op> = (0..9)
            .map(|i| {
                let a = -60.0 + 15.0 * i as f64;
                let m = [500.0 + 300.0 * a.to_radians().sin(), 800.0 - 300.0 * a.to_radians().cos()];
                slanted(&format!("l{i}"), &"ROUNDTRIP"[i..=i], m, 84.0, 90.0, a)
            })
            .collect();
        let r = go(Box::new(Overlap), &frames(|_| {}, |_, _| arc.clone()));
        assert!(matches!(r.verdict, Verdict::Pass | Verdict::Skip), "{r:?}");
        // between two samples they pass through each other
        let pass = |t: f64| vec![line(0.0), below(300.0 * (t - 1.0) * 4.0 / 3.0 - 100.0 * (1.0 - t))];
        assert_eq!(go(Box::new(Overlap), &sparse(|_| {}, pass)).verdict, Verdict::Unsure);
    }
    /// The slow second method: points along both, at many moments.
    #[test]
    fn prop_turned_texts_that_are_called_apart_are_apart() {
        let mut r = Rng(3);
        let (mut free, mut met) = (0, 0);
        for round in 0..2000 {
            let mut word = |s: &str| {
                slanted(
                    "w",
                    s,
                    [r.range(0.0, 300.0), r.range(0.0, 300.0)],
                    r.range(60.0, 250.0),
                    r.range(20.0, 60.0),
                    r.range(-90.0, 90.0),
                )
            };
            let ends = [[word("one"), word("two")], [word("one"), word("two")]];
            let of = |k: usize| Turned::new(&ends[k][0], "one", &ends[k][1], "two", 0.0).unwrap();
            let (p, q) = (of(0), of(1));
            let mut hit = false;
            for s in 0..=20 {
                let u = s as f64 / 20.0;
                let at = |a: &[P], b: &[P]| -> Vec<P> {
                    a.iter().zip(b).map(|(a, b)| [0, 1].map(|i| a[i] + (b[i] - a[i]) * u)).collect()
                };
                let (a, b) = (at(&p.a, &q.a), at(&p.b, &q.b));
                let shape = crate::shape::Outline::new(&Op { rings: Some(vec![b]), ..fill("b", [0.0; 4], [0.0; 4]) });
                for i in 0..400 {
                    let (x, y) = ((i % 20) as f64 / 19.0, (i / 20) as f64 / 19.0);
                    let c = [0, 1].map(|k| {
                        (a[0][k] * (1.0 - x) + a[1][k] * x) * (1.0 - y) + (a[3][k] * (1.0 - x) + a[2][k] * x) * y
                    });
                    hit |= shape.has(c);
                }
            }
            assert!(!(hit && p.apart(&q)), "round {round}");
            free += p.apart(&q) as usize;
            met += hit as usize;
        }
        println!("turned texts: {free} pairs apart, {met} that meet");
        assert!(free > 300 && met > 300);
    }
    #[test]
    fn good_text_overlap() {
        let a = |id: &str| words(id, "Leaves at nine", [100.0, 100.0, 500.0, 80.0]);
        // 5 px of 40 px type is a tight line
        let b = |y: f64| words("b", "Platform 4", [100.0, y, 300.0, 40.0]);
        for f in [
            frames(|_| {}, |_, _| vec![a("a"), b(175.0)]),
            sparse(|_| {}, |_| vec![a("a"), b(175.0)]),
            frames(|_| {}, |_, _| vec![a("a"), b(400.0)]),
        ] {
            assert_eq!(go(Box::new(Overlap), &f).verdict, Verdict::Pass);
        }
        // one text drawn twice (a shadow), or a solid card between them: nothing to decide
        let shadow = frames(
            |_| {},
            |_, _| {
                vec![words("s", "Same", [100.0, 100.0, 300.0, 40.0]), words("t", "Same", [102.0, 102.0, 300.0, 40.0])]
            },
        );
        assert_eq!(go(Box::new(Overlap), &shadow).verdict, Verdict::Skip);
        let card = frames(
            |_| {},
            |_, _| vec![a("a"), fill("card", [0.0, 0.0, 1000.0, 1600.0], [9.0, 9.0, 9.0, 1.0]), b(150.0)],
        );
        assert_eq!(go(Box::new(Overlap), &card).verdict, Verdict::Skip);
        // a hair above the limit: 10 px of 40 is exactly a quarter
        assert_eq!(go(Box::new(Overlap), &frames(|_| {}, |_, _| vec![a("a"), b(170.0)])).verdict, Verdict::Pass);
    }
    #[test]
    fn good_text_drawn_again() {
        let skip = |f: Film, why: &str| {
            assert_eq!(go(Box::new(Overlap), &f).verdict, Verdict::Skip, "{why}");
        };
        // the spoken word of a caption is drawn again over its line, in another colour and a little larger
        let line = words("line", "hello big world", [100.0, 100.0, 600.0, 80.0]);
        let word = |id: &str, s: &str, x: f64, k: f64| {
            words(id, s, [x - 5.0 * k, 100.0 - 4.0 * k, 220.0 + 10.0 * k, 80.0 + 8.0 * k])
        };
        for named in ["word", ""] {
            skip(frames(|_| {}, |_, _| vec![line.clone(), word(named, "world", 480.0, 0.0)]), "in its place");
            skip(frames(|_| {}, |_, _| vec![line.clone(), word(named, "WORLD ", 480.0, 1.0)]), "a little larger");
        }
        let walk = |k: usize, _: f64| {
            let (s, x) = [("hello", 100.0), ("big", 300.0), ("world", 480.0)][k / 20];
            vec![line.clone(), word("spoken", s, x, 1.0)]
        };
        skip(frames(|_| {}, walk), "word after word");
        // a big pale number behind a heading
        let pale = |alpha: f64| Op { alpha, ..words("n", "01", [80.0, 60.0, 300.0, 200.0]) };
        skip(frames(|_| {}, |_, _| vec![pale(0.12), words("h", "First stop", [100.0, 120.0, 500.0, 80.0])]), "pale");
        // the letters of one word, each its own operation, with slanted boxes that overlap by 30 px
        let letter = |i: usize, s: &str| words(&format!("l{i}"), s, [100.0 + 50.0 * i as f64, 100.0, 80.0, 100.0]);
        skip(frames(|_| {}, |_, _| vec![letter(0, "A"), letter(1, "V"), letter(2, "A")]), "letters");
    }
    #[test]
    fn bad_text_drawn_again() {
        let fails = |f: Film, why: &str| assert_eq!(go(Box::new(Overlap), &f).verdict, Verdict::Fail, "{why}");
        let line = words("line", "hello big world", [100.0, 100.0, 600.0, 80.0]);
        let word = |s: &str, y: f64| words("word", s, [480.0, y, 220.0, 80.0]);
        fails(
            frames(|_| {}, |_, _| vec![line.clone(), word("world", 130.0)]),
            "the word hangs out of its line by 30 px",
        );
        fails(frames(|_| {}, |_, _| vec![line.clone(), word("moon", 100.0)]), "another word");
        let n = |alpha: f64| Op { alpha, ..words("n", "01", [80.0, 60.0, 300.0, 200.0]) };
        fails(frames(|_| {}, |_, _| vec![n(0.6), words("h", "First stop", [100.0, 120.0, 500.0, 80.0])]), "not pale");
        let letter = |id: &str, s: &str, x: f64| words(id, s, [x, 100.0, 80.0, 100.0]);
        fails(frames(|_| {}, |_, _| vec![letter("a", "A", 100.0), letter("b", "B", 130.0)]), "one letter on another");
        // the user counts the pale number as text
        let pale = frames(|_| {}, |_, _| vec![n(0.12), words("h", "First stop", [100.0, 120.0, 500.0, 80.0])]);
        let r = one(Box::new(Overlap), &pale, &limits("text.overlap", &[("faint", 0.1)]));
        assert_eq!(r.verdict, Verdict::Fail);
    }
    #[test]
    fn bad_text_overlap() {
        let a = words("a", "Leaves at nine", [100.0, 100.0, 500.0, 80.0]);
        let b = |y: f64| words("b", "Platform 4", [100.0, y, 300.0, 40.0]);
        let r = go(Box::new(Overlap), &frames(|_| {}, |_, _| vec![a.clone(), b(150.0)]));
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1));
        let f = &r.findings[0];
        assert_eq!((f.from, f.to, f.measured, f.limit), (0.0, 2.0, 30.0, 10.0));
        assert!(f.message.contains("overlap by 30.0 px"), "{}", f.message);
        // it slides in: the overlap passes 10 px when its top is above 170 px
        let r = go(Box::new(Overlap), &sparse(|_| {}, |t| vec![a.clone(), b(220.0 - 55.0 * t)]));
        assert_eq!(r.verdict, Verdict::Fail);
        assert!((r.findings[0].from - 50.0 / 55.0).abs() < 1e-9, "{}", r.findings[0].from);
        // a card that might hide it (a photo): unsure
        let photo = Op { kind: OpKind::Image, paint: None, ..fill("p", [0.0, 0.0, 1000.0, 1600.0], [0.0; 4]) };
        let r = go(Box::new(Overlap), &frames(|_| {}, |_, _| vec![a.clone(), photo.clone(), b(150.0)]));
        assert_eq!(r.verdict, Verdict::Unsure);
    }
    #[test]
    fn prop_text_overlap() {
        let (mut r, mut good, mut bad, mut left) = (Rng(41), 0, 0, 0);
        for round in 0..300 {
            let sparse = round % 2 == 0;
            let a = Anim::random(&mut r, sparse, 2, &mut |r, who| {
                match round % 3 {
                    // a line, and a word of it that mostly lies in it
                    0 if who == 0 => vec![r.range(90.0, 110.0), r.range(95.0, 105.0), 500.0, r.range(50.0, 70.0)],
                    0 => vec![r.range(20.0, 590.0), r.range(70.0, 130.0), r.range(60.0, 140.0), r.range(40.0, 60.0)],
                    // two letters side by side
                    1 => {
                        vec![100.0 + r.range(0.0, 60.0), r.range(95.0, 105.0), r.range(60.0, 80.0), r.range(60.0, 80.0)]
                    }
                    _ => vec![
                        r.range(0.0, 500.0),
                        r.range(0.0, 400.0),
                        r.range(100.0, 500.0),
                        if who == 0 { r.range(30.0, 90.0) } else { r.range(20.0, 60.0) },
                    ],
                }
            });
            let names = [["first of all", "of"], ["A", "V"], ["first", "second"]][round % 3];
            let f = a.film(SIZE, &|_| {}, &|w| {
                vec![
                    words("a", names[0], [w[0][0], w[0][1], w[0][2], w[0][3]]),
                    words("b", names[1], [w[1][0], w[1][1], w[1][2], w[1][3]]),
                ]
            });
            let pred = |w: &[Vec<f64>]| {
                let (p, q) = (&w[0], &w[1]);
                let ox = (p[0] + p[2]).min(q[0] + q[2]) - p[0].max(q[0]);
                let oy = (p[1] + p[3]).min(q[1] + q[3]) - p[1].max(q[1]);
                let one_text = match round % 3 {
                    // the corners of the word lie in the line, let out by a quarter of its size
                    0 => [[q[0], q[1]], [q[0] + q[2], q[1] + q[3]]].iter().all(|c| {
                        let (dx, dy) = (c[0] - p[0] - p[2] / 2.0, c[1] - p[1] - p[3] / 2.0);
                        dx.abs() <= p[2] / 2.0 + p[3] / 4.0 && dy.abs() <= p[3] / 2.0 + p[3] / 4.0
                    }),
                    1 => {
                        let far = |axis: usize| (p[axis] + p[axis + 2] / 2.0 - q[axis] - q[axis + 2] / 2.0).abs();
                        let out_of = |b: &[f64]| far(0) >= b[2] / 2.0 || far(1) >= b[3] / 2.0;
                        out_of(p) && out_of(q)
                    }
                    _ => false,
                };
                !one_text && ox.min(oy) > 0.25 * p[3].min(q[3])
            };
            let Some(runs) = brute(&a, 0.3, &pred) else {
                left += 1;
                continue;
            };
            let got = go(Box::new(Overlap), &f);
            agree(round, &got, &runs);
            if runs.is_empty() {
                good += 1
            } else {
                bad += 1;
                assert!(sparse || got.verdict == Verdict::Fail);
                properties(&|| Box::new(Overlap), &f, &got, &Config::default(), &Config::default());
            }
        }
        println!("text.overlap: {bad} films with the fault, {good} without, {left} left out near the limit");
        assert!(bad > 40 && good > 40 && left < 40);
    }

    // ---------- text.contrast
    fn contrast_film(text: [f64; 3], ground: [f64; 4]) -> Film {
        frames(white_bg, |_, _| {
            vec![
                fill("card", [100.0, 100.0, 600.0, 300.0], ground),
                say("t", "Next one at ten", [150.0, 200.0, 400.0, 60.0], text),
            ]
        })
    }
    #[test]
    fn good_faint_text_is_decoration() {
        let pale = |alpha: f64| {
            frames(white_bg, move |_, _| {
                let n = Op { alpha, ..say("n", "01", [80.0, 60.0, 300.0, 200.0], [30.0; 3]) };
                vec![n, say("h", "First stop", [100.0, 520.0, 500.0, 80.0], [10.0; 3])]
            })
        };
        let r = go(Box::new(Contrast), &pale(0.12));
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Info, 1), "{r:?}");
        assert!(r.findings[0].message.contains("decoration"), "{}", r.findings[0].message);
        // a watermark: its colour reads well, and its alpha was turned down
        let r = go(Box::new(Contrast), &pale(0.35));
        assert_eq!(r.verdict, Verdict::Info);
        assert!(r.findings[0].message.contains("dimmed on purpose"), "{}", r.findings[0].message);
        let grey = |alpha: f64| {
            frames(white_bg, move |_, _| vec![Op { alpha, ..say("n", "Tide", [80.0, 60.0, 300.0, 200.0], [200.0; 3]) }])
        };
        assert_eq!(go(Box::new(Contrast), &grey(0.6)).verdict, Verdict::Fail, "its colour is too pale at any alpha");
        let strict = limits("text.contrast", &[("faint", 0.1)]);
        assert_eq!(one(Box::new(Contrast), &pale(0.12), &strict).verdict, Verdict::Fail, "the user counts it as text");
    }
    #[test]
    fn good_text_contrast() {
        for (text, ground) in [
            ([255.0; 3], [20.0, 30.0, 60.0, 1.0]),
            ([20.0; 3], [250.0, 250.0, 245.0, 1.0]),
            ([255.0; 3], [118.0, 118.0, 118.0, 1.0]),
        ] {
            assert_eq!(
                go(Box::new(Contrast), &contrast_film(text, ground)).verdict,
                Verdict::Pass,
                "{text:?} {ground:?}"
            );
        }
        // 5 percent of the box over a bad ground is a speck: the card covers a sliver of the text
        let f = frames(white_bg, |_, _| {
            vec![
                fill("c", [150.0, 200.0, 20.0, 60.0], [255.0, 255.0, 255.0, 1.0]),
                say("t", "Next one at ten", [150.0, 200.0, 400.0, 60.0], [255.0; 3]),
            ]
        });
        // white on white everywhere: that is a fault; but a bad part of 4 percent is not
        assert_eq!(go(Box::new(Contrast), &f).verdict, Verdict::Fail);
        let f = frames(
            |m| m.header.background = Some([20.0, 30.0, 60.0, 1.0]),
            |_, _| {
                vec![
                    fill("c", [150.0, 200.0, 20.0, 60.0], [255.0, 255.0, 255.0, 1.0]),
                    say("t", "Next one at ten", [150.0, 200.0, 400.0, 60.0], [255.0; 3]),
                ]
            },
        );
        assert_eq!(go(Box::new(Contrast), &f).verdict, Verdict::Pass);
    }
    #[test]
    fn bad_text_contrast() {
        // light grey on white: 1.6 to 1
        let r = go(Box::new(Contrast), &contrast_film([200.0; 3], [255.0, 255.0, 255.0, 1.0]));
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1));
        assert!((r.findings[0].measured - 1.6).abs() < 0.1, "{}", r.findings[0].measured);
        // grey 119 on white is 4.48: INFO, and a FAIL when the user asks for 4.5
        let f = contrast_film([119.0; 3], [255.0, 255.0, 255.0, 1.0]);
        assert_eq!(go(Box::new(Contrast), &f).verdict, Verdict::Info);
        let r = one(Box::new(Contrast), &f, &limits("text.contrast", &[("min_ratio", 4.5)]));
        assert_eq!(r.verdict, Verdict::Fail);
        // a half see-through card over the background: the ground is a mix, so it is computed
        let r = go(Box::new(Contrast), &contrast_film([230.0; 3], [255.0, 255.0, 255.0, 0.5]));
        assert_eq!(r.verdict, Verdict::Fail);
        // no background and nothing under the text: the ground is not known
        let f = frames(|_| {}, |_, _| vec![say("t", "Next one at ten", [150.0, 200.0, 400.0, 60.0], [255.0; 3])]);
        assert_eq!(go(Box::new(Contrast), &f).verdict, Verdict::Unsure);
        // a halo may carry the letters
        let halo = |_: usize, _: f64| {
            let mut t = say("t", "Next one at ten", [150.0, 200.0, 400.0, 60.0], [255.0; 3]);
            t.text.as_mut().expect("a text").halo = true;
            vec![t]
        };
        assert_eq!(go(Box::new(Contrast), &frames(white_bg, halo)).verdict, Verdict::Unsure);
        // a sparse film needs two samples
        let s = sparse(white_bg, |_| vec![say("t", "Next one at ten", [150.0, 200.0, 400.0, 60.0], [255.0; 3])]);
        assert_eq!(go(Box::new(Contrast), &s).verdict, Verdict::Fail);
    }
    #[test]
    fn prop_text_contrast() {
        use film_core::color::{contrast, luminance, over};
        use std::{cell::Cell, collections::HashMap};
        let inter = |a: [f64; 4], b: [f64; 4]| -> [f64; 4] {
            let (x0, y0) = (a[0].max(b[0]), a[1].max(b[1]));
            [x0, y0, ((a[0] + a[2]).min(b[0] + b[2]) - x0).max(0.0), ((a[1] + a[3]).min(b[1] + b[3]) - y0).max(0.0)]
        };
        let area = |a: [f64; 4]| a[2] * a[3];
        let (mut r, mut good, mut bad, mut left, mut shown) = (Rng(42), 0, 0, 0, 0);
        for round in 0..300 {
            let col = |r: &mut Rng| [r.range(0.0, 255.0), r.range(0.0, 255.0), r.range(0.0, 255.0)];
            let (bg, c1, c2) = (col(&mut r), col(&mut r), col(&mut r));
            let text = if r.below(2) == 0 { [255.0; 3] } else { col(&mut r) };
            let (a1, a2) = (
                if r.below(2) == 0 { 1.0 } else { r.range(0.3, 0.9) },
                if r.below(2) == 0 { 1.0 } else { r.range(0.3, 0.9) },
            );
            let a = Anim::random(&mut r, false, 2, &mut |r, _| {
                vec![r.range(100.0, 500.0), r.range(220.0, 400.0), r.range(50.0, 400.0), r.range(20.0, 200.0)]
            });
            let ink = [300.0, 300.0, 300.0, 60.0];
            let f = a.film(SIZE, &|m| m.header.background = Some([bg[0], bg[1], bg[2], 1.0]), &|w| {
                vec![
                    fill("r1", [w[0][0], w[0][1], w[0][2], w[0][3]], [c1[0], c1[1], c1[2], a1]),
                    fill("r2", [w[1][0], w[1][1], w[1][2], w[1][3]], [c2[0], c2[1], c2[2], a2]),
                    say("t", "Next one", ink, text),
                ]
            });
            let ratio = |g: [f64; 3]| contrast(luminance(text), luminance(g));
            let g1 = over(c1, a1, bg);
            let ground = [bg, g1, over(c2, a2, bg), over(c2, a2, g1)];
            let ambiguous = Cell::new(false);
            let memo = std::cell::RefCell::new(HashMap::new());
            let pred = |w: &[Vec<f64>]| {
                let key: Vec<u64> = w.iter().flatten().map(|x| x.to_bits()).collect();
                if let Some(v) = memo.borrow().get(&key) {
                    return *v;
                }
                let (r1, r2) = ([w[0][0], w[0][1], w[0][2], w[0][3]], [w[1][0], w[1][1], w[1][2], w[1][3]]);
                let (i1, i2) = (inter(ink, r1), inter(ink, r2));
                let a12 = area(inter(i1, r2));
                let areas = [area(ink) - area(i1) - area(i2) + a12, area(i1) - a12, area(i2) - a12, a12];
                let bad_area: f64 = (0..4).filter(|k| ratio(ground[*k]) < 3.0).map(|k| areas[k]).sum();
                let share = bad_area / area(ink);
                if (share - 0.1).abs() < 1e-3
                    || (0..4).any(|k| areas[k] > 1e-6 && (ratio(ground[k]) - 3.0).abs() < 1e-6)
                {
                    ambiguous.set(true)
                }
                let v = share >= 0.1;
                memo.borrow_mut().insert(key, v);
                v
            };
            let runs = brute(&a, 0.3, &pred);
            let Some(mut runs) = runs.filter(|_| !ambiguous.get()) else {
                left += 1;
                continue;
            };
            // "Next one" takes 0.4 s to read: twelve frames, all together. Things only move here, so what is hard to read before
            // that is a way in, and what is hard to read after it a way out, and each stretch may take thirty frames
            let low: Vec<bool> = (0..48).map(|k| pred(&a.world(k as f64 / 30.0))).collect();
            let start = low.windows(12).position(|w| w.iter().all(|l| !l));
            let end = start.map(|s| (s..48).find(|k| low[*k]).unwrap_or(48));
            let before = runs.len();
            runs.retain(|r| {
                let (from, to) = ((r.0 * 30.0).round() as usize, (r.1 * 30.0).round() as usize);
                match (start, end) {
                    (Some(s), Some(e)) if to <= s || from >= e => to - from > 30,
                    _ => true,
                }
            });
            shown += before - runs.len();
            let got = go(Box::new(Contrast), &f);
            agree_where(round, &got, &runs, &|f| f.level == Level::Fail);
            if runs.is_empty() {
                good += 1
            } else {
                bad += 1;
                assert_eq!(got.verdict, Verdict::Fail);
                properties(&|| Box::new(Contrast), &f, &got, &Config::default(), &Config::default());
            }
        }
        println!("text.contrast: {bad} films with the fault, {good} without, {left} left out near the limit, {shown} times on its way in or out");
        assert!(bad > 40 && good > 40 && shown > 10 && left < 100);
    }

    fn round_card(id: &str, b: Rect, r: f64, c: [f64; 4]) -> Op {
        let q = [
            (x1(b) - r, b[1] + r, -90.0),
            (x1(b) - r, y1(b) - r, 0.0),
            (b[0] + r, y1(b) - r, 90.0),
            (b[0] + r, b[1] + r, 180.0),
        ];
        let ring = q.iter().flat_map(|(x, y, a)| {
            (0..=8).map(move |i| {
                let t = (a + 90.0 * i as f64 / 8.0f64).to_radians();
                [x + r * t.cos(), y + r * t.sin()]
            })
        });
        Op { rings: Some(vec![ring.collect()]), ..fill(id, b, c) }
    }
    #[test]
    fn text_on_a_card_with_round_corners_is_settled() {
        let dark = |m: &mut Make| m.header.background = Some([10.0, 20.0, 30.0, 1.0]);
        let on = |card: Op, c: [f64; 3]| {
            frames(dark, move |_, _| vec![card.clone(), say("t", "Next one", [150.0, 200.0, 400.0, 60.0], c)])
        };
        let white = [240.0, 240.0, 240.0, 1.0];
        for card in [
            round_card("card", [100.0, 100.0, 600.0, 300.0], 40.0, white),
            round_card("pill", [100.0, 170.0, 500.0, 120.0], 60.0, white),
            round_card("disc", [50.0, 0.0, 600.0, 600.0], 300.0, white),
        ] {
            let r = go(Box::new(Contrast), &on(card.clone(), [15.0; 3]));
            assert_eq!(r.verdict, Verdict::Pass, "{r:?}");
            let r = go(Box::new(Contrast), &on(card, [255.0; 3]));
            assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
        }
    }
    #[test]
    fn text_outside_the_frame_is_not_judged() {
        let ground = |_: &mut Make| {};
        let roll = |t: f64| {
            vec![
                fill("bg", [0.0, 0.0, 1000.0, 1600.0], [0.0, 0.0, 0.0, 1.0]),
                say("c", "Drawn by nobody", [200.0, 1700.0 - 900.0 * t, 500.0, 60.0], [255.0; 3]),
            ]
        };
        assert_eq!(go(Box::new(Contrast), &frames(ground, |_, t| roll(t))).verdict, Verdict::Pass);
    }
    #[test]
    fn a_scene_that_fades_in_over_a_text_takes_it_away() {
        let f = frames(
            |_| {},
            |_, t| {
                let k = ((t - 0.5) / 1.0).clamp(0.0, 1.0);
                vec![
                    fill("a", [0.0, 0.0, 1000.0, 1600.0], [120.0, 30.0, 60.0, 1.0]),
                    say("winter", "Winter", [200.0, 700.0, 500.0, 100.0], [255.0; 3]),
                    Op { alpha: k, ..fill("b", [0.0, 0.0, 1000.0, 1600.0], [20.0, 80.0, 107.0, 1.0]) },
                    Op { alpha: k, ..say("summer", "Summer", [200.0, 700.0, 500.0, 100.0], [255.0; 3]) },
                ]
            },
        );
        let r = go(Box::new(Contrast), &f);
        assert_eq!(r.verdict, Verdict::Pass, "{r:?}");
    }
    #[test]
    fn good_a_low_contrast_that_is_meant() {
        let info = |f: Film, part: &str| {
            let r = go(Box::new(Contrast), &f);
            assert_eq!(r.verdict, Verdict::Info, "{part}: {r:?}");
            assert!(r.findings.iter().any(|f| f.message.contains(part)), "{part}: {r:?}");
        };
        let b = [150.0, 200.0, 400.0, 60.0];
        // a button that is off, and then on
        let button = |t: f64| if t < 1.0 { [199.0, 199.0, 204.0, 1.0] } else { [0.0, 90.0, 200.0, 1.0] };
        info(
            frames(white_bg, |_, t| {
                vec![fill("b", [100.0, 150.0, 600.0, 160.0], button(t)), say("s", "Send", b, [255.0; 3])]
            }),
            "not active yet",
        );
        // it slides in from a light place to a dark one
        let halves = |x: f64, w: f64| {
            let of = |id: &str, x: f64, c: f64| fill(id, [x, 0.0, 500.0, 1600.0], [c, c, c, 1.0]);
            vec![of("light", 0.0, 250.0), of("dark", 500.0, 10.0), say("c", "Read me", [x, 200.0, w, 60.0], [255.0; 3])]
        };
        info(frames(white_bg, |_, t| halves((20.0 + 1000.0 * t).min(560.0), 300.0)), "not visible until 0.2 s");
        // a placeholder that gives way to what is typed
        let typed = |t: f64| {
            if t < 1.0 {
                say("f", "Write a message", b, [170.0; 3])
            } else {
                say("f", "Hi Sam", b, [10.0; 3])
            }
        };
        info(frames(white_bg, |_, t| vec![typed(t)]), "not active yet");
        // a big number and a quote mark in a solid pale colour
        let number = say("n", "01", [80.0, 60.0, 700.0, 500.0], [227.0, 230.0, 236.0]);
        let head = say("h", "Choose a site", [200.0, 250.0, 700.0, 120.0], [20.0, 32.0, 60.0]);
        info(frames(white_bg, |_, _| vec![number.clone(), head.clone()]), "a smaller text lies over it");
        assert_eq!(
            go(Box::new(Overlap), &frames(white_bg, |_, _| vec![number.clone(), head.clone()])).verdict,
            Verdict::Skip
        );
        info(frames(white_bg, |_, _| vec![say("q", "\u{201c}", b, [220.0; 3])]), "no letter and no number");
    }
    #[test]
    fn bad_a_low_contrast_that_is_not_meant() {
        let b = [150.0, 200.0, 400.0, 60.0];
        let fails = |f: Film, why: &str| {
            let r = go(Box::new(Contrast), &f);
            assert_eq!(r.verdict, Verdict::Fail, "{why}: {r:?}");
            r
        };
        // white on a light ground until the scene turns dark: for that time it was not to be read
        let scene = |t: f64| if t < 1.0 { [245.0, 245.0, 245.0, 1.0] } else { [20.0, 20.0, 60.0, 1.0] };
        let r = fails(
            frames(
                |_| {},
                |_, t| vec![fill("bg", [0.0, 0.0, 1000.0, 1600.0], scene(t)), say("s", "Read me now", b, [255.0; 3])],
            ),
            "the scene turns dark too late",
        );
        assert_eq!((r.findings[0].from, r.findings[0].to), (0.0, 1.0));
        // it slides in for half a second, rests on the light half, and goes on to the dark one
        let place = |t: f64| {
            if t < 0.5 {
                400.0 * t
            } else if t < 1.4 {
                200.0
            } else {
                600.0
            }
        };
        let r = fails(
            frames(
                |_| {},
                |_, t| {
                    let half = |id: &str, x: f64, c: f64| fill(id, [x, 0.0, 500.0, 1600.0], [c, c, c, 1.0]);
                    vec![
                        half("light", 0.0, 236.0),
                        half("dark", 500.0, 10.0),
                        say("s", "Read me", [place(t), 200.0, 290.0, 60.0], [255.0; 3]),
                    ]
                },
            ),
            "it rests where it cannot be read",
        );
        assert_eq!(r.findings[0].from, 0.0);
        // the card under a text turns white: it read well before, not after
        let card = |t: f64| if t < 0.9 { [10.0, 70.0, 120.0, 1.0] } else { [240.0, 240.0, 240.0, 1.0] };
        fails(
            frames(white_bg, |_, t| {
                vec![fill("c", [100.0, 150.0, 600.0, 160.0], card(t)), say("s", "Send", b, [255.0; 3])]
            }),
            "after",
        );
        // one caption place: the first caption is unreadable, and another one on another ground is not
        let r = fails(
            frames(white_bg, |_, t| {
                let g = if t < 1.0 { 250.0 } else { 20.0 };
                vec![
                    fill("scene", [0.0, 0.0, 1000.0, 1600.0], [g, g, g, 1.0]),
                    say("cap", if t < 1.0 { "The first" } else { "The second" }, b, [255.0; 3]),
                ]
            }),
            "another caption does not excuse this one",
        );
        assert!(r.findings[0].message.starts_with("\"The first\""), "{:?}", r.findings);
        // the words are named as they are at that time
        let r = fails(
            frames(white_bg, |_, t| {
                vec![say("l", if t < 1.0 { "Short" } else { "Longer" }, b, if t < 1.0 { [0.0; 3] } else { [230.0; 3] })]
            }),
            "named",
        );
        assert!(r.findings[0].message.starts_with("\"Longer\""), "{:?}", r.findings);
        // a big strong title under a small text is no backdrop, and they collide
        let strong = frames(white_bg, |_, _| {
            vec![
                say("n", "NEWS", [80.0, 60.0, 700.0, 500.0], [30.0; 3]),
                say("h", "Choose a site", [200.0, 250.0, 700.0, 120.0], [255.0; 3]),
            ]
        });
        assert_eq!(go(Box::new(Overlap), &strong).verdict, Verdict::Fail);
    }
    /// A white text on a white page, and what comes in behind it.
    #[test]
    fn a_ground_that_comes_in_is_judged_by_what_the_viewer_gets() {
        let b = [150.0, 200.0, 400.0, 60.0];
        let dark = |id: &str, b: Rect, a: f64| fill(id, b, [10.0, 20.0, 30.0, a]);
        let page = |c: f64| fill("bg", [0.0, 0.0, 1000.0, 1600.0], [c, c, c, 1.0]);
        let film = |under: &dyn Fn(f64) -> Vec<Op>| {
            frames(|_| {}, |_, t| under(t).into_iter().chain([say("s", "Read me now", b, [255.0; 3])]).collect())
        };
        let is = |v: Verdict, why: &str, under: &dyn Fn(f64) -> Vec<Op>| {
            let r = go(Box::new(Contrast), &film(under));
            assert_eq!(r.verdict, v, "{why}: {r:?}");
        };
        let grow = |t: f64, from: f64, to: f64| ((t - from) / (to - from)).clamp(0.0, 1.0);
        let panel = |t: f64, from: f64, to: f64| dark("p", [100.0, 150.0, 500.0 * grow(t, from, to), 160.0], 1.0);
        is(Verdict::Info, "a panel after a short wait", &|t| vec![page(255.0), panel(t, 0.3, 0.9)]);
        is(Verdict::Info, "nobody sees it, however long", &|t| vec![page(255.0), panel(t, 0.9, 1.3)]);
        is(Verdict::Info, "it is seen for a moment", &|t| vec![page(236.0), panel(t, 0.3, 0.9)]);
        is(Verdict::Fail, "it is seen for too long", &|t| vec![page(236.0), panel(t, 0.9, 1.3)]);
        is(Verdict::Info, "it is drawn only when it begins", &|t| {
            [page(255.0)].into_iter().chain((t > 0.45).then(|| panel(t, 0.4, 0.8))).collect()
        });
        is(Verdict::Info, "a panel that fades in", &|t| {
            vec![page(255.0), dark("p", [100.0, 150.0, 500.0, 160.0], grow(t, 0.2, 0.9))]
        });
        is(Verdict::Info, "the whole page fades to dark", &|t| vec![page(255.0 * (1.0 - grow(t, 0.2, 0.9)))]);
        is(Verdict::Unsure, "a cut to a dark page", &|t| vec![page(if t < 0.55 { 255.0 } else { 20.0 })]);
        is(Verdict::Fail, "a cut from a page on which it is seen", &|t| {
            vec![page(if t < 0.55 { 236.0 } else { 20.0 })]
        });
        // something else moves all the time, and the page still changes at once
        is(Verdict::Unsure, "a cut with a ball that rolls by", &|t| {
            let ball = fill("ball", [100.0 + 200.0 * t, 190.0, 30.0, 60.0], [250.0, 250.0, 250.0, 1.0]);
            vec![page(if t < 0.55 { 255.0 } else { 20.0 }), ball]
        });
        // it is there at once, and what moves after that is not what makes the text readable
        let drifts = |t: f64| dark("p", [100.0 - 20.0 * t, 150.0, 500.0, 160.0], if t < 0.55 { 0.0 } else { 1.0 });
        let creeps = |t: f64| {
            let w = if t < 0.55 { 0.0 } else { 440.0 + 60.0 * grow(t, 0.55, 0.95) };
            dark("p", [100.0, 150.0, w, 160.0], 1.0)
        };
        is(Verdict::Unsure, "a panel at once, and it drifts", &|t| vec![page(255.0), drifts(t)]);
        is(Verdict::Fail, "a panel at once on a page on which the text is seen", &|t| vec![page(236.0), drifts(t)]);
        is(Verdict::Unsure, "most of a panel at once, and it creeps on", &|t| vec![page(255.0), creeps(t)]);
        is(Verdict::Unsure, "it is drawn only from then on, and drifts", &|t| {
            [page(255.0)].into_iter().chain((t > 0.55).then(|| drifts(t))).collect()
        });
        is(Verdict::Unsure, "a flash before the cut", &|t| {
            vec![page(if (0.49..0.52).contains(&t) || t > 0.59 { 20.0 } else { 255.0 })]
        });
        // every second and every third frame is drawn
        for every in [2.0, 3.0] {
            let held = |t: f64| ((t * 30.0 + 0.01) / every).floor() * every / 30.0;
            is(Verdict::Info, "a panel on every second frame", &|t| vec![page(236.0), panel(held(t), 0.3, 0.9)]);
            is(Verdict::Info, "a fade on every second frame", &|t| vec![page(236.0 * (1.0 - grow(held(t), 0.2, 0.9)))]);
        }
        is(Verdict::Fail, "the panel leaves before it is read", &|t| {
            let w = 500.0 * grow(t, 0.0, 0.5) * (1.0 - grow(t, 0.7, 0.8));
            vec![page(255.0), dark("p", [100.0, 150.0, w, 160.0], 1.0)]
        });
        // after it has been read it may go, at once or slowly, and come again
        is(Verdict::Info, "a cut to a white page", &|t| vec![page(if t < 0.9 { 20.0 } else { 255.0 })]);
        is(Verdict::Fail, "a pale rest stays", &|t| vec![page(if t < 0.9 { 20.0 } else { 236.0 })]);
        let fades = |t: f64, from: f64| page(236.0 - 216.0 * (1.0 - grow(t, from, from + 0.3)));
        is(Verdict::Fail, "a pale rest stays after a fade", &|t| vec![fades(t, 0.7)]);
        is(Verdict::Info, "a short pale rest after a fade", &|t| vec![fades(t, 1.2)]);
        is(Verdict::Fail, "a short pale rest at once", &|t| vec![page(if t < 1.3 { 20.0 } else { 236.0 })]);
        // twice 0.6 s, with a time in between in which nobody sees it
        is(Verdict::Info, "each stretch counts by itself", &|t| {
            vec![page(if (0.6..0.8).contains(&t) { 255.0 } else { 236.0 }), panel(t, 0.8, 1.3)]
        });
        is(Verdict::Info, "it is taken away for a time", &|t| {
            let w = 500.0 * (1.0 - grow(t, 0.6, 0.7) + grow(t, 1.1, 1.2));
            vec![page(255.0), dark("p", [100.0, 150.0, w, 160.0], 1.0)]
        });
    }
    /// Panels of any speed, or none, that come in behind a text after any wait and leave again, on a white page and on a grey
    /// one. The slow second method knows how wide the panel is at each frame and goes by the frames alone: which of them can
    /// be read, which show nothing at all, and how many there are of each.
    #[test]
    fn prop_a_ground_that_comes_and_goes_is_judged_frame_by_frame() {
        #[derive(PartialEq, Clone, Copy, Debug)]
        enum Is {
            Read,
            Seen,
            Unseen,
        }
        let mut r = Rng(77);
        let (mut spared, mut faults, mut open) = (0, 0, 0);
        for round in 0..600 {
            let (wait, stays) = (r.range(-0.2, 0.9), r.range(0.1, 1.2));
            let takes = if r.below(3) == 0 { 0.0 } else { r.range(0.1, 1.6) };
            let leaves = if r.below(3) == 0 { 0.0 } else { r.range(0.1, 0.5) };
            let page = if r.below(2) == 0 { 255.0 } else { 236.0 };
            let part = |t: f64, from: f64, long: f64| {
                if long == 0.0 {
                    (t >= from) as usize as f64
                } else {
                    ((t - from) / long).clamp(0.0, 1.0)
                }
            };
            let wide = |t: f64| 500.0 * (part(t, wait, takes) - part(t, wait + takes + stays, leaves));
            // the text lies from 150 to 550, the panel from 100 on
            let bare = |t: f64| 1.0 - ((wide(t) - 50.0) / 400.0).clamp(0.0, 1.0);
            let shares: Vec<f64> = (0..60).map(|k| bare(k as f64 / 30.0)).collect();
            if shares.iter().any(|s| (s - 0.1).abs() < 1e-3 || (s - 0.99).abs() < 1e-3) {
                continue;
            }
            let is: Vec<Is> = shares
                .iter()
                .map(|s| match s {
                    s if *s < 0.1 => Is::Read,
                    s if *s > 0.99 && page == 255.0 => Is::Unseen,
                    _ => Is::Seen,
                })
                .collect();
            // eleven letters take 0.55 s: 17 frames together
            let start = is.windows(17).position(|w| w.iter().all(|i| *i == Is::Read));
            let end = start.map(|s| (s..60).find(|k| is[*k] != Is::Read).unwrap_or(60));
            let mut want = [None; 60];
            let mut doubt = false;
            let long = |v: &[Is]| v.iter().filter(|i| **i == Is::Seen).count();
            match (start, end) {
                (Some(s), Some(e)) => {
                    let hard = is[..s].iter().filter(|i| **i != Is::Read).count();
                    let jump = takes == 0.0;
                    for k in 0..s {
                        want[k] = match long(&is[..s]) {
                            _ if is[k] == Is::Read => None,
                            n if n > 30 => Some(if is[k] == Is::Seen { Level::Fail } else { Level::Info }),
                            n if jump && n >= 9 => Some(Level::Fail),
                            _ if jump => None,
                            _ => Some(Level::Info),
                        };
                    }
                    doubt = jump && hard >= 9 && long(&is[..s]) < 9;
                    let rest = is[e..].iter().position(|i| *i != Is::Seen).map_or(60, |n| e + n);
                    for (k, w) in want.iter_mut().enumerate().skip(e) {
                        *w = Some(if k < rest && (rest - e > 30 || leaves == 0.0) { Level::Fail } else { Level::Info });
                    }
                }
                _ => (0..60).filter(|k| is[*k] != Is::Read).for_each(|k| want[k] = Some(Level::Fail)),
            }
            let f = frames(
                |m| m.header.background = Some([page, page, page, 1.0]),
                |_, t| {
                    let panel = fill("p", [100.0, 150.0, wide(t), 160.0], [10.0, 20.0, 30.0, 1.0]);
                    vec![panel, say("s", "Read me now", [150.0, 200.0, 400.0, 60.0], [255.0; 3])]
                },
            );
            let got = go(Box::new(Contrast), &f);
            for level in [Level::Fail, Level::Info] {
                // the stretches of 9 frames or more
                let mut spans = vec![];
                let mut k = 0;
                while k < 60 {
                    let to = (k..60).find(|j| want[*j] != Some(level)).unwrap_or(60);
                    if to - k >= 9 {
                        spans.push((k, to));
                    }
                    k = to.max(k + 1);
                }
                let said: Vec<(usize, usize)> = (got.findings.iter().filter(|f| f.level == level))
                    .map(|f| ((f.from * 30.0).round() as usize, (f.to * 30.0).round() as usize))
                    .collect();
                assert_eq!(said, spans, "round {round}, {level:?}: {is:?} {got:?}");
                spared += (level == Level::Info) as usize * spans.len();
                faults += (level == Level::Fail) as usize * spans.len();
            }
            assert_eq!(!got.unsure.is_empty(), doubt, "round {round}: {is:?} {got:?}");
            open += doubt as usize;
        }
        println!("ground: {spared} times let off, {faults} faults, {open} not sure");
        assert!(spared > 100 && faults > 100 && open > 20);
    }
    #[test]
    fn not_shown_means_the_same_colour_and_not_only_the_same_luminance() {
        let b = [150.0, 200.0, 400.0, 60.0];
        // red on a green of its luminance: a contrast of 1.00:1, and everybody sees it
        let of = |page: [f64; 3], text: [f64; 3]| {
            let f = frames(
                |m| m.header.background = Some([page[0], page[1], page[2], 1.0]),
                |_, t| {
                    let w = 500.0 * ((t - 1.0) / 0.4).clamp(0.0, 1.0);
                    vec![fill("p", [100.0, 150.0, w, 160.0], [255.0, 255.0, 255.0, 1.0]), say("s", "Read me", b, text)]
                },
            );
            go(Box::new(Contrast), &f)
        };
        let red = [255.0, 0.0, 0.0];
        let r = of([0.0, 148.0, 0.0], red);
        assert!(r.verdict == Verdict::Fail && r.findings[0].measured < 1.05, "{r:?}");
        assert_eq!(of(red, red).verdict, Verdict::Info);
        // a ground of which only a range is known: whether the text is seen on it cannot be said
        let f = frames(white_bg, |_, t| {
            let w = 500.0 * ((t - 1.2) / 0.4).clamp(0.0, 1.0);
            let range = Paint::Range { range: [[225.0, 225.0, 225.0, 1.0], [255.0, 255.0, 255.0, 1.0]] };
            let page = Op { paint: Some(range), ..fill("bg", [0.0, 0.0, 1000.0, 1600.0], [0.0; 4]) };
            vec![page, fill("p", [100.0, 150.0, w, 160.0], [10.0, 20.0, 30.0, 1.0]), say("s", "Read me", b, [255.0; 3])]
        });
        let r = go(Box::new(Contrast), &f);
        assert!(r.verdict == Verdict::Unsure && r.unsure[0].contains("whether it can be seen there at all"), "{r:?}");
        // a caption lost in the colour of its page, which gets its own colour slowly or at once: no button that is off
        let caption = |soft: f64| {
            let f = frames(white_bg, |_, t| {
                let c = 255.0 * (1.0 - ((t - 1.0) / soft).clamp(0.0, 1.0));
                vec![say("s", "Read me", b, [c; 3])]
            });
            go(Box::new(Contrast), &f)
        };
        let r = caption(0.4);
        assert!(
            r.verdict == Verdict::Info && r.findings[0].message.contains("not visible until 1.0 s (for 1.0 s)"),
            "{r:?}"
        );
        let r = caption(1e-6);
        assert!(r.verdict == Verdict::Unsure && r.unsure[0].contains("from one frame to the next"), "{r:?}");
        // faint twice, with a time in between and after it in which nobody sees it: the message names all of them
        let f = frames(
            |_| {},
            |_, t| {
                let seen = (0.2..0.59).contains(&t) || (0.8..1.19).contains(&t);
                let c = if seen { 220.0 } else { 255.0 };
                let w = 500.0 * ((t - 1.3) / 0.1).clamp(0.0, 1.0);
                let page = fill("bg", [0.0, 0.0, 1000.0, 1600.0], [c, c, c, 1.0]);
                vec![page, fill("p", [100.0, 150.0, w, 160.0], [10.0, 20.0, 30.0, 1.0]), say("s", "Hi", b, [255.0; 3])]
            },
        );
        let r = go(Box::new(Contrast), &f);
        assert!(r.verdict == Verdict::Info && r.findings.len() == 1, "{r:?}");
        assert!(
            r.findings[0].message.contains(" in all), faint from 0.2 to 0.6 s and from 0.8 to 1.2 s, and reads"),
            "{r:?}"
        );
        // three samples in two seconds do not tell how a ground comes in
        let page = |t: f64| {
            fill(
                "bg",
                [0.0, 0.0, 1000.0, 1600.0],
                if t < 0.5 { [255.0, 255.0, 255.0, 1.0] } else { [20.0, 20.0, 20.0, 1.0] },
            )
        };
        let r = go(Box::new(Contrast), &sparse(white_bg, |t| vec![page(t), say("s", "Read me", b, [255.0; 3])]));
        assert!(r.verdict == Verdict::Unsure && r.unsure[0].contains("so few samples"), "{r:?}");
    }
    #[test]
    fn a_text_in_a_thick_line_is_read_against_the_line() {
        let bar = |c: [f64; 3]| Op {
            kind: OpKind::Stroke,
            width: Some(150.0),
            rings: Some(vec![vec![[50.0, 230.0], [900.0, 230.0]]]),
            ..fill("b", [50.0, 155.0, 850.0, 150.0], [c[0], c[1], c[2], 1.0])
        };
        let film = |c: [f64; 3], y: f64| {
            frames(white_bg, move |_, _| vec![bar(c), say("t", "Rest first", [150.0, y, 400.0, 60.0], [255.0; 3])])
        };
        assert_eq!(go(Box::new(Contrast), &film([244.0; 3], 200.0)).verdict, Verdict::Fail);
        assert_eq!(go(Box::new(Contrast), &film([20.0; 3], 200.0)).verdict, Verdict::Pass);
        assert_eq!(go(Box::new(Contrast), &film([20.0; 3], 275.0)).verdict, Verdict::Fail, "half of it is on the page");
    }
    #[test]
    fn letters_with_an_outline_are_read_against_it() {
        let b = [150.0, 200.0, 400.0, 60.0];
        let line = |w: f64, c: [f64; 3]| Op { width: Some(w), ..say("t", "Wait for it", b, c) };
        let film = |w: f64, c: [f64; 3]| {
            frames(white_bg, move |_, _| vec![line(w, c), say("t", "Wait for it", b, [255.0; 3])])
        };
        assert_eq!(
            go(Box::new(Contrast), &film(12.0, [0.0; 3])).verdict,
            Verdict::Pass,
            "white with a black rim, on white"
        );
        assert_eq!(
            go(Box::new(Contrast), &film(1.0, [0.0; 3])).verdict,
            Verdict::Fail,
            "a rim of half a pixel carries nothing"
        );
        let r = go(Box::new(Contrast), &film(12.0, [230.0; 3]));
        assert_eq!(r.verdict, Verdict::Unsure);
        assert!(r.unsure[0].contains("outline around its letters"), "{:?}", r.unsure);
    }

    #[test]
    fn contrast_looks_at_later_layers_and_at_sparse_time() {
        let low = |t: f64| {
            say("t", "Next one at ten", [150.0, 200.0, 400.0, 60.0], if t < 0.5 { [200.0; 3] } else { [0.0; 3] })
        };
        // a solid card painted later over all but a sliver hides the bad contrast
        let f = frames(white_bg, |_, _| vec![low(0.0), fill("c", [150.0, 190.0, 395.0, 80.0], [9.0, 9.0, 9.0, 1.0])]);
        assert_eq!(go(Box::new(Contrast), &f).verdict, Verdict::Pass);
        // a see-through layer painted later over all of it changes letters and ground alike: still a low contrast
        let f = frames(white_bg, |_, _| vec![low(0.0), fill("c", [150.0, 190.0, 400.0, 80.0], [9.0, 9.0, 9.0, 0.3])]);
        assert_eq!(go(Box::new(Contrast), &f).verdict, Verdict::Fail);
        // over most of it only, where the letters are not both under it and not: not known
        let f = frames(white_bg, |_, _| vec![low(0.0), fill("c", [150.0, 190.0, 380.0, 80.0], [9.0, 9.0, 9.0, 0.3])]);
        assert_eq!(go(Box::new(Contrast), &f).verdict, Verdict::Unsure);
        // a sparse film knows a state at its sample: samples bad at 0, 0.2 and 0.4, and nothing or a good one at 1
        let few = |good: bool| {
            let mut m = Make::sparse(SIZE, 30.0, 2.0);
            for t in [0.0, 0.2, 0.4, 1.0, 2.0] {
                let ops = if t > 1.5 || t > 0.5 && !good { vec![] } else { vec![low(if t < 0.5 { 0.0 } else { 1.0 })] };
                m.sample(Sample { ops: Some(ops), ..at(t) });
            }
            white_bg(&mut m);
            go(Box::new(Contrast), &m.build())
        };
        let r = few(false);
        assert_eq!(r.verdict, Verdict::Fail);
        assert_eq!((r.findings.len(), r.findings[0].from, r.findings[0].to), (1, 0.0, 0.4));
        // it reads well a moment later, and the samples do not tell how that comes about
        let r = few(true);
        assert!(r.verdict == Verdict::Unsure && r.unsure[0].contains("so few samples"), "{r:?}");
    }

    // ---------- text.font
    fn fonts(m: &mut Make) {
        m.header.fonts = vec![
            film_core::model::Font { family: "Inter".into(), loaded: Some(true) },
            film_core::model::Font { family: "Poster".into(), loaded: Some(false) },
        ];
    }
    fn fam(id: &str, family: &str) -> Op {
        let mut o = words(id, "Leaves at nine", [90.0, 300.0, 700.0, 84.0]);
        o.text.as_mut().expect("a text").family = Some(family.into());
        o
    }
    #[test]
    fn good_text_font() {
        assert_eq!(go(Box::new(Font), &frames(fonts, |_, _| vec![fam("a", "Inter")])).verdict, Verdict::Pass);
        // an unlisted family is not known to have failed; a stack is read by its first name
        assert_eq!(
            go(Box::new(Font), &frames(fonts, |_, _| vec![fam("a", "Elsewhere"), fam("b", "'Inter', Poster")])).verdict,
            Verdict::Pass
        );
        // one weight of a family failed and another one loaded: the family is there
        let twice = |m: &mut Make| {
            fonts(m);
            let mut more = m.header.fonts.clone();
            more.iter_mut().for_each(|f| f.loaded = f.loaded.map(|l| !l));
            m.header.fonts.extend(more);
        };
        assert_eq!(go(Box::new(Font), &frames(twice, |_, _| vec![fam("a", "Poster")])).verdict, Verdict::Pass);
        // no fonts in the header: nothing to compare
        assert_eq!(go(Box::new(Font), &frames(|_| {}, |_, _| vec![fam("a", "Poster")])).verdict, Verdict::Skip);
    }
    #[test]
    fn a_font_that_nobody_can_vouch_for_and_a_font_of_other_systems() {
        let with = |family: &str, loaded: Option<bool>| {
            let (f, n) =
                (film_core::model::Font { family: family.into(), loaded }, format!("\"{family}\", sans-serif"));
            go(Box::new(Font), &frames(move |m| m.header.fonts = vec![f.clone()], |_, _| vec![fam("a", &n)]))
        };
        assert_eq!(with("Brandon Text", Some(false)).verdict, Verdict::Fail);
        let r = with("Brandon Text", None);
        assert_eq!(r.verdict, Verdict::Unsure);
        assert!(r.unsure[0].contains("could not tell"), "{:?}", r.unsure);
        assert_eq!(with("georgia", Some(false)).verdict, Verdict::Info);
        assert_eq!(with("Georgia", Some(true)).verdict, Verdict::Pass);
    }
    #[test]
    fn bad_text_font() {
        let r = go(
            Box::new(Font),
            &frames(fonts, |k, _| if k < 30 { vec![fam("a", "poster")] } else { vec![fam("a", "Inter")] }),
        );
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1));
        assert_eq!((r.findings[0].from, r.findings[0].to, r.findings[0].basis), (0.0, 1.0, Basis::Record));
        assert!(r.findings[0].message.contains("was not there"));
    }
    #[test]
    fn prop_text_font() {
        let mut r = Rng(43);
        let (mut good, mut bad) = (0, 0);
        for round in 0..300 {
            let loaded = [r.below(2) == 0, r.below(2) == 0];
            let want: Vec<(usize, usize, usize)> = (0..3).map(|_| (r.below(3), r.below(40), 1 + r.below(30))).collect();
            let present = |k: usize, which: usize| want.iter().any(|w| w.0 == which && k >= w.1 && k < w.1 + w.2);
            let f = frames(
                |m| {
                    m.header.fonts = vec![
                        film_core::model::Font { family: "A".into(), loaded: Some(loaded[0]) },
                        film_core::model::Font { family: "B".into(), loaded: Some(loaded[1]) },
                    ]
                },
                |k, _| {
                    ["A", "B", "C"]
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| present(k, *i))
                        .map(|(i, n)| fam(&format!("t{i}"), n))
                        .collect()
                },
            );
            // the slow way: a frame is bad when a text of a family that did not load is on it
            let bad_frame = |k: usize| (0..2).any(|i| !loaded[i] && present(k, i));
            let mut runs = Vec::new();
            let mut k = 0;
            while k < 60 {
                if bad_frame(k) {
                    let s = k;
                    while k < 60 && bad_frame(k) {
                        k += 1
                    }
                    runs.push((s as f64 / 30.0, k as f64 / 30.0));
                } else {
                    k += 1
                }
            }
            let got = go(Box::new(Font), &f);
            agree(round, &got, &runs);
            if runs.is_empty() {
                good += 1
            } else {
                bad += 1;
                assert_eq!(got.verdict, Verdict::Fail);
                properties(&|| Box::new(Font), &f, &got, &Config::default(), &Config::default());
            }
        }
        println!("text.font: {bad} films with the fault, {good} without");
        assert!(bad > 40 && good > 40);
    }

    // ---------- text.size
    fn sized(px: f64) -> Op {
        words("t", "Platform 4", [90.0, 300.0, 400.0, px])
    }
    #[test]
    fn good_text_size() {
        let stated = limits("text.size", &[("min_share", 0.02)]);
        for f in [frames(|_| {}, |_, _| vec![sized(32.0)]), sparse(|_| {}, |_| vec![sized(40.0)])] {
            assert_eq!(one(Box::new(Size), &f, &stated).verdict, Verdict::Pass);
        }
        // an unstated limit is only INFO, and a text of 40 px is above it
        assert_eq!(go(Box::new(Size), &frames(|_| {}, |_, _| vec![sized(40.0)])).verdict, Verdict::Pass);
    }
    #[test]
    fn bad_text_size() {
        let f = frames(|_| {}, |_, _| vec![sized(20.0)]);
        assert_eq!(go(Box::new(Size), &f).verdict, Verdict::Info);
        let r = one(Box::new(Size), &f, &limits("text.size", &[("min_share", 0.02)]));
        assert_eq!((r.verdict, r.findings[0].measured, r.findings[0].limit), (Verdict::Fail, 20.0, 32.0));
    }
    #[test]
    fn prop_text_size() {
        let (mut r, mut good, mut bad, mut left) = (Rng(44), 0, 0, 0);
        let cfg = limits("text.size", &[("min_share", 0.02)]);
        for round in 0..300 {
            let sparse = round % 2 == 0;
            let a = Anim::random(&mut r, sparse, 1, &mut |r, _| {
                vec![if r.below(10) < 6 { r.range(34.0, 80.0) } else { r.range(10.0, 60.0) }]
            });
            let f = a.film(SIZE, &|_| {}, &|w| {
                vec![Op {
                    text: Some(film_core::model::TextInfo {
                        string: "Platform 4".into(),
                        px: w[0][0],
                        family: None,
                        weight: None,
                        halo: false,
                    }),
                    ..words("t", "x", [90.0, 300.0, 400.0, 30.0])
                }]
            });
            let Some(runs) = brute(&a, 0.3, &|w: &[Vec<f64>]| w[0][0] < 32.0 - 0.5) else {
                left += 1;
                continue;
            };
            let got = one(Box::new(Size), &f, &cfg);
            agree(round, &got, &runs);
            if runs.is_empty() {
                good += 1
            } else {
                bad += 1;
                assert!(sparse || got.verdict == Verdict::Fail);
                properties(&|| Box::new(Size), &f, &got, &cfg, &big("text.size", &[("min_share", 0.02)]));
            }
        }
        println!("text.size: {bad} films with the fault, {good} without, {left} left out near the limit");
        assert!(bad > 40 && good > 40 && left < 40);
    }

    // ---------- text.time
    fn shown_for(frames_on: std::ops::Range<usize>, string: &str) -> Film {
        frames(
            |_| {},
            |k, _| if frames_on.contains(&k) { vec![words("t", string, [90.0, 300.0, 400.0, 40.0])] } else { vec![] },
        )
    }
    #[test]
    fn good_text_time() {
        let cfg = limits("text.time", &[("max_cps", 20.0)]);
        // 10 characters for a second
        assert_eq!(one(Box::new(Time), &shown_for(0..30, "Platform 4"), &cfg).verdict, Verdict::Pass);
        // 20 characters a second is the limit itself
        assert_eq!(one(Box::new(Time), &shown_for(10..40, "Leaves at nine now o"), &cfg).verdict, Verdict::Pass);
    }
    #[test]
    fn bad_text_time() {
        let cfg = limits("text.time", &[("max_cps", 20.0)]);
        let s = "Leaves at nine, platform four, seats at the front";
        let r = one(Box::new(Time), &shown_for(10..40, s), &cfg);
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1));
        assert_eq!((r.findings[0].from, r.findings[0].to), (10.0 / 30.0, 40.0 / 30.0));
        assert!((r.findings[0].measured - s.chars().count() as f64).abs() < 1e-9);
        // without a stated limit it is only INFO
        assert_eq!(go(Box::new(Time), &shown_for(10..40, s)).verdict, Verdict::Info);
    }
    #[test]
    fn a_counter_is_one_finding_and_typing_is_none() {
        let film =
            |s: &dyn Fn(usize) -> String| frames(|_| {}, |k, _| vec![words("t", &s(k), [90.0, 300.0, 400.0, 40.0])]);
        let r = go(Box::new(Time), &film(&|k| (k.min(40) * 7).to_string()));
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Info, 1), "{r:?}");
        assert!(
            r.findings[0].message.contains("40 texts follow each other") || r.findings[0].message.contains("39 texts"),
            "{r:?}"
        );
        let line = "npm create video";
        let r = one(
            Box::new(Time),
            &film(&|k| line[..(k / 2).min(line.len())].to_string()),
            &limits("text.time", &[("max_cps", 20.0)]),
        );
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Pass, 0), "{r:?}");
    }
    #[test]
    fn prop_text_time() {
        let (mut r, mut good, mut bad, mut left) = (Rng(45), 0, 0, 0);
        let cfg = limits("text.time", &[("max_cps", 20.0)]);
        for round in 0..300 {
            let spec: Vec<(usize, usize, usize)> = (0..2)
                .map(|_| {
                    let a = r.below(20);
                    (a, a + 10 + r.below(30), 3 + r.below(20))
                })
                .collect();
            let f = frames(
                |_| {},
                |k, _| {
                    spec.iter()
                        .enumerate()
                        .filter(|(_, s)| k >= s.0 && k < s.1)
                        .map(|(i, s)| {
                            words(&format!("t{i}"), &"x".repeat(s.2 - i), [90.0, 300.0 + 100.0 * i as f64, 400.0, 40.0])
                        })
                        .collect()
                },
            );
            // the slow way: characters over seconds for each text
            let mut runs = Vec::new();
            let mut near = false;
            for (i, s) in spec.iter().enumerate() {
                let (chars, secs) = ((s.2 - i) as f64, (s.1 - s.0) as f64 / 30.0);
                near |= (chars / secs - 20.0).abs() < 0.2;
                if chars / secs > 20.0 {
                    runs.push((s.0 as f64 / 30.0, s.1 as f64 / 30.0))
                }
            }
            if near {
                left += 1;
                continue;
            }
            let got = go_cfg(&f, &cfg);
            let mut want = film_core::solve::merge(runs.clone(), 1e-9);
            want.sort_by(|a, b| a.0.total_cmp(&b.0));
            let have = film_core::solve::merge(got.findings.iter().map(|f| (f.from, f.to)).collect(), 1e-9);
            assert_eq!(have.len(), want.len(), "round {round}: {have:?} {want:?}");
            for (x, y) in have.iter().zip(&want) {
                assert!((x.0 - y.0).abs() < 1e-9 && (x.1 - y.1).abs() < 1e-9)
            }
            if runs.is_empty() {
                good += 1
            } else {
                bad += 1;
                assert_eq!(got.verdict, Verdict::Fail);
                properties(&|| Box::new(Time), &f, &got, &cfg, &cfg);
            }
        }
        println!("text.time: {bad} films with the fault, {good} without, {left} left out near the limit");
        assert!(bad > 40 && good > 40 && left < 60);
    }
    fn go_cfg(f: &Film, c: &Config) -> film_core::report::CheckReport {
        one(Box::new(Time), f, c)
    }

    // ---------- text.hidden (INFO)
    #[test]
    fn text_hidden_reports_a_partial_cover() {
        let t = words("t", "Platform 4", [100.0, 100.0, 200.0, 40.0]);
        let card = |w: f64| fill("c", [100.0, 100.0, w, 40.0], [9.0, 9.0, 9.0, 1.0]);
        assert_eq!(go(Box::new(Hidden), &frames(|_| {}, |_, _| vec![t.clone()])).verdict, Verdict::Pass);
        let r = go(Box::new(Hidden), &frames(|_| {}, |_, _| vec![t.clone(), card(100.0)]));
        assert_eq!((r.verdict, r.findings[0].measured), (Verdict::Info, 0.5));
        // wholly covered is another matter; a sliver is an edge
        assert_eq!(go(Box::new(Hidden), &frames(|_| {}, |_, _| vec![t.clone(), card(200.0)])).verdict, Verdict::Pass);
        assert_eq!(go(Box::new(Hidden), &frames(|_| {}, |_, _| vec![t.clone(), card(4.0)])).verdict, Verdict::Pass);
        let _ = Line::End(film_core::model::End { samples: 0 });
    }
}
