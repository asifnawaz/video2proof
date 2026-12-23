//! Checks on the whole picture over time, from the operations: frame.still, frame.blank, move.jump. All three are INFO:
//! a still title card and a cut can be meant.
use crate::{geom::*, track::tracks};
use film_core::{contract::*, math::max_abs, model::Rect};

/// The checks of this file.
pub fn checks() -> Vec<Box<dyn Check>> {
    vec![Box::new(Still), Box::new(Blank), Box::new(Jump)]
}

fn no_box(t: f64) -> Vec<Seen> {
    vec![Seen { id: "frame".into(), t, bbox: None }]
}

// ---------------------------------------------------------------- frame.still
static STILL: Law = Law {
    id: "frame.still",
    title: "The picture changes",
    law: "The operations of the frame do not stay exactly the same for as long as still seconds.",
    grade: Level::Info,
    needs: &[Need::Ops],
    params: &[Param { name: "still", default: 3.0, unit: "s", source: "a picture that does not move for this long loses most viewers (choice)" }],
    proof: "Two samples are the same when every operation of one equals the same operation of the other, number for number. \
        A run of equal samples, each held to the next, is a time in which nothing was drawn differently: exact. The first \
        sample that differs ends the run and starts the next one.",
    limits: "INFO only: a title card or a held frame can be meant. Operations drawn identically are not told apart from \
        operations that move by less than a rounding. Sound is not read.",
    fix: "move something, or end the shot",
};
struct Still;
impl Check for Still {
    fn law(&self) -> &'static Law {
        &STILL
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let (film, still) = (cx.film, cx.param(&STILL, "still"));
        for run in runs_ignoring_cuts(film, |s| film.samples[s].ops.is_some()) {
            out.tested();
            // each stretch of equal samples is a span of its own: any change ends it, also one that lasts one frame
            let mut spans: Vec<(f64, f64)> = Vec::new();
            let mut a = 0;
            for k in 1..=run.len() {
                if k == run.len() || film.samples[run[k]].ops != film.samples[run[k - 1]].ops {
                    spans.extend(flag_spans(film, &run[a..k], &vec![true; k - a]).iter().map(|s| (s.0, s.1)));
                    a = k;
                }
            }
            let case = |k: usize| Case {
                measured: 0.0,
                seen: no_box(film.samples[run[k]].t),
                message: "nothing is drawn differently".to_string(),
            };
            let e = Emit {
                film,
                law: &STILL,
                run: &run,
                hold: still,
                scale: 1.0,
                limit: still,
                unit: "s",
                level: Level::Info,
            };
            let n0 = out.findings.len();
            e.spans(out, &spans, &|_| 0.0, &case, &|_| false);
            for f in &mut out.findings[n0..] {
                f.measured = f.to - f.from;
                f.message =
                    format!("nothing is drawn differently for {:.1} s ({:.1} s is the most)", f.to - f.from, still);
            }
        }
    }
}

/// like runs(), but a cut does not end a run
fn runs_ignoring_cuts(film: &film_core::film::Film, keep: impl Fn(usize) -> bool) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut open = false;
    for i in 0..film.samples.len() {
        if !keep(i) {
            open = false;
            continue;
        }
        if !open {
            out.push(vec![]);
            open = true;
        }
        out.last_mut().expect("a run").push(i);
    }
    out
}

// ---------------------------------------------------------------- frame.blank
static BLANK: Law = Law {
    id: "frame.blank",
    title: "Something is drawn",
    law: "The frame does not stay without a visible operation for as long as blank seconds.",
    grade: Level::Info,
    needs: &[Need::Ops],
    params: &[Param { name: "blank", default: 0.5, unit: "s", source: "an empty frame this long reads as a fault, not a beat (choice)" }],
    proof: "An operation is visible when its alpha can be above 0 and its box, cut by its clip, has an area. A sample with none \
        is blank, and a run of blank samples, each held to the next, is exact.",
    limits: "INFO only: a blank beat can be meant. The background is not an operation, so a film that shows only its \
        background counts as blank.",
    fix: "draw something, or shorten the gap",
};
struct Blank;
impl Check for Blank {
    fn law(&self) -> &'static Law {
        &BLANK
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let (film, blank) = (cx.film, cx.param(&BLANK, "blank"));
        for run in runs_ignoring_cuts(film, |s| film.samples[s].ops.is_some()) {
            out.tested();
            let empty: Vec<bool> = run
                .iter()
                .map(|s| {
                    !film.samples[*s].ops.as_deref().unwrap_or(&[]).iter().any(|o| drawn(o) && region(o).is_some())
                })
                .collect();
            let spans: Vec<(f64, f64)> = flag_spans(film, &run, &empty).iter().map(|s| (s.0, s.1)).collect();
            let case = |k: usize| Case { measured: 0.0, seen: no_box(film.samples[run[k]].t), message: String::new() };
            let e = Emit {
                film,
                law: &BLANK,
                run: &run,
                hold: blank,
                scale: 1.0,
                limit: blank,
                unit: "s",
                level: Level::Info,
            };
            let n0 = out.findings.len();
            e.spans(out, &spans, &|_| 0.0, &case, &|_| false);
            for f in &mut out.findings[n0..] {
                f.measured = f.to - f.from;
                f.message = format!("no operation is visible for {:.1} s ({:.1} s is the most)", f.to - f.from, blank);
            }
        }
    }
}

// ---------------------------------------------------------------- move.jump
static JUMP: Law = Law {
    id: "move.jump",
    title: "Nothing jumps",
    law: "An operation with an id does not move by more than share of the frame diagonal from one frame to the next, with no cut between.",
    grade: Level::Info,
    needs: &[Need::Ops],
    params: &[Param { name: "share", default: 0.1, unit: "of the diagonal", source: "a tenth of the screen in one frame reads as a jump, not a move (choice)" }],
    proof: "The operation is followed by its id and its place among operations of that id; its corners are numbers, so the \
        move between two samples is a difference. In a sparse film it is divided by the frames between the samples.",
    limits: "INFO only: a fast whip is sometimes meant. An operation that appears or vanishes, or changes its id, is not \
        followed. Operations without an id are not tested.",
    fix: "add frames in between, ease the move, or mark the cut in the header",
};
struct Jump;
impl Check for Jump {
    fn law(&self) -> &'static Law {
        &JUMP
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let (film, share) = (cx.film, cx.param(&JUMP, "share"));
        let [w, h] = film.header.size;
        let limit = share * (w * w + h * h).sqrt();
        let corners = |r: Rect| [[r[0], r[1]], [x1(r), r[1]], [x1(r), y1(r)], [r[0], y1(r)]];
        for t in tracks(film, |o| o.id.is_some() && drawn(o)) {
            if t.steps.len() < 2 {
                continue;
            }
            out.tested();
            for pair in t.steps.windows(2) {
                let (a, b) = (pair[0].get(film), pair[1].get(film));
                let (ra, rb) = (region(a).unwrap_or(a.bbox), region(b).unwrap_or(b.bbox));
                let frames_between =
                    ((film.samples[pair[1].sample].t - film.samples[pair[0].sample].t) * film.header.fps).max(1.0);
                let far = corners(ra)
                    .iter()
                    .zip(corners(rb))
                    .map(|(p, q)| ((p[0] - q[0]).hypot(p[1] - q[1])) / frames_between)
                    .fold(0.0, f64::max);
                if far > limit {
                    let at = film.samples[pair[1].sample].t;
                    out.push(Finding {
                        check: JUMP.id,
                        level: Level::Info,
                        from: film.samples[pair[0].sample].t,
                        to: at,
                        line: film.lines[pair[1].sample],
                        seen: vec![Seen { id: crate::track::name(b), t: at, bbox: Some(rb) }],
                        measured: far,
                        limit,
                        unit: "px a frame",
                        bound: film_core::math::noise(max_abs(&[w, h])),
                        basis: film_core::contract::Basis::Sample,
                        message: format!(
                            "{} moves {:.0} px in one frame, and {:.0} px is {} of the diagonal",
                            crate::track::name(b),
                            far,
                            limit,
                            share
                        ),
                        waived: None,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use film_core::{config::Config, film::Film, model::Sample, testkit::*};

    const SIZE: [f64; 2] = [1000.0, 1600.0];
    fn frames(ops: impl Fn(usize, f64) -> Vec<film_core::model::Op>) -> Film {
        Make::frames(SIZE, 30.0, 6.0, |k, t| Sample { ops: Some(ops(k, t)), ..at(t) }).build()
    }
    fn go(c: Box<dyn Check>, f: &Film) -> film_core::report::CheckReport {
        one(c, f, &Config::default())
    }
    #[test]
    fn still_names_a_picture_that_does_not_change() {
        let card = fill("a", [0.0, 0.0, 100.0, 100.0], [9.0, 9.0, 9.0, 1.0]);
        let r = go(Box::new(Still), &frames(|_, _| vec![card.clone()]));
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Info, 1));
        assert_eq!((r.findings[0].from, r.findings[0].to), (0.0, 6.0));
        // it moves a pixel every frame: no fault
        assert_eq!(
            go(Box::new(Still), &frames(|k, _| vec![fill("a", [k as f64, 0.0, 100.0, 100.0], [9.0, 9.0, 9.0, 1.0])]))
                .verdict,
            Verdict::Pass
        );
        // still for 2 s only
        let r = go(
            Box::new(Still),
            &frames(|k, _| {
                vec![fill("a", [if k < 60 { 0.0 } else { k as f64 }, 0.0, 100.0, 100.0], [9.0, 9.0, 9.0, 1.0])]
            }),
        );
        assert_eq!(r.verdict, Verdict::Pass);
    }
    #[test]
    fn still_stops_at_a_change_that_lasts_one_frame() {
        let slide = |k: usize| vec![fill("bg", [0.0, 0.0, 1000.0, 1600.0], [40.0 * (k / 30) as f64, 9.0, 9.0, 1.0])];
        assert_eq!(go(Box::new(Still), &frames(|k, _| slide(k))).verdict, Verdict::Pass, "a new slide each second");
        // one odd frame at 3.2 s: 3.2 s before it, and too little after it
        let r = go(Box::new(Still), &frames(|k, _| slide(if k == 96 { 60 } else { 0 })));
        assert_eq!(r.findings.len(), 1, "{r:?}");
        assert!((r.findings[0].to - 3.2).abs() < 1e-9 && r.findings[0].from == 0.0, "{r:?}");
    }
    /// The slow way: for each frame, look back as far as the picture is the same.
    #[test]
    fn prop_frame_still() {
        let (mut r, mut good, mut bad) = (Rng(77), 0, 0);
        for round in 0..200 {
            let look: Vec<usize> = (0..180)
                .scan(0, |v, _| {
                    if r.below(50) == 0 {
                        *v = r.below(3)
                    }
                    Some(*v)
                })
                .collect();
            let f = frames(|k, _| vec![fill("a", [look[k] as f64, 0.0, 10.0, 10.0], [9.0, 9.0, 9.0, 1.0])]);
            let back = |k: usize| (0..=k).rev().take_while(|i| look[*i] == look[k]).count();
            let want: Vec<(usize, usize)> = (0..180)
                .filter(|k| (*k == 179 || look[k + 1] != look[*k]) && back(*k) >= 90)
                .map(|k| (k + 1 - back(k), k + 1))
                .collect();
            let got = go(Box::new(Still), &f);
            let have: Vec<(usize, usize)> = got
                .findings
                .iter()
                .map(|f| ((f.from * 30.0).round() as usize, (f.to * 30.0).round() as usize))
                .collect();
            assert_eq!(have, want, "round {round}");
            if want.is_empty() {
                good += 1
            } else {
                bad += 1
            }
        }
        assert!(good > 40 && bad > 40, "{good} {bad}");
    }
    #[test]
    fn blank_names_an_empty_frame() {
        let card = fill("a", [0.0, 0.0, 100.0, 100.0], [9.0, 9.0, 9.0, 1.0]);
        let r = go(Box::new(Blank), &frames(|k, _| if (30..60).contains(&k) { vec![] } else { vec![card.clone()] }));
        assert_eq!((r.verdict, r.findings.len(), r.findings[0].from, r.findings[0].to), (Verdict::Info, 1, 1.0, 2.0));
        // a gap of 10 frames is a third of a second: a beat
        assert_eq!(
            go(Box::new(Blank), &frames(|k, _| if (30..40).contains(&k) { vec![] } else { vec![card.clone()] }))
                .verdict,
            Verdict::Pass
        );
        // an operation that cannot be seen is not drawn
        let ghost = film_core::model::Op { alpha: 0.0, ..card.clone() };
        assert_eq!(go(Box::new(Blank), &frames(|_, _| vec![ghost.clone()])).verdict, Verdict::Info);
    }
    #[test]
    fn jump_names_a_move_in_one_frame() {
        // a tenth of the diagonal of 1000 x 1600 is 188.7 px
        let at_x = |x: f64| fill("a", [x, 0.0, 100.0, 100.0], [9.0, 9.0, 9.0, 1.0]);
        let r = go(Box::new(Jump), &frames(|k, _| vec![at_x(if k < 90 { 0.0 } else { 300.0 })]));
        assert_eq!((r.verdict, r.findings.len(), r.findings[0].measured), (Verdict::Info, 1, 300.0));
        assert_eq!(
            go(Box::new(Jump), &frames(|k, _| vec![at_x(if k < 90 { 0.0 } else { 180.0 })])).verdict,
            Verdict::Pass
        );
        // across a cut it is not a move
        let mut m = Make::frames(SIZE, 30.0, 6.0, |k, t| Sample {
            ops: Some(vec![at_x(if k < 90 { 0.0 } else { 300.0 })]),
            ..at(t)
        });
        m.header.cuts = vec![3.0];
        assert_eq!(go(Box::new(Jump), &m.build()).verdict, Verdict::Pass);
    }
}
