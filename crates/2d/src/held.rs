//! A picture that stands too long inside a move: pixel.held. It reads how much each decoded picture differs from the one
//! before it, finds the pictures that are shown again, and compares how long each picture stands with those around it.
use crate::pixels::{needs_frames, no_box, pixel_runs};
use film_core::{contract::*, film::Film};

/// The checks of this file.
pub fn checks() -> Vec<Box<dyn Check>> {
    vec![Box::new(Held)]
}

/// Pictures on each side of one that have to go by evenly.
const SIDE: usize = 3;
/// A mean luma difference of this many levels at most is no change: a codec writes a repeated picture with less.
const NONE: f64 = 0.02;

static HELD: Law = Law {
    id: "pixel.held",
    title: "No picture is held inside a move",
    law: "Where three pictures before one and three after it go by evenly and keep changing, that one does not stand over times as long as they usually do and extra seconds longer, unless it stands longer than pause seconds.",
    grade: Level::Info,
    needs: &[Need::Pixels],
    params: &[
        Param { name: "over", default: 1.5, unit: "times", source: "a picture that is shown twice stands twice as long (choice)" },
        Param { name: "extra", default: 0.025, unit: "s", source: "a repeat at 30 frames a second is 0.033 s, one at 60 is 0.017 s and hard to see (choice)" },
        Param { name: "pause", default: 0.3, unit: "s", source: "a longer stop looks meant (choice)" },
        Param { name: "same", default: 0.05, unit: "of the change around", source: "over what a codec makes of a repeated picture at its best. At 0.1 more repeats are found, and pictures that are only much alike as well (choice)" },
    ],
    proof: "A picture that differs from the one before by no more than 0.02 levels, or by less than same of the usual change \
        within a quarter of a second (four in five are no larger), is that one shown again. What is left are pictures with their times. Evenly means \
        that none of the six around stands over times as long as their median. The changes just before and just after must \
        be a half to four times the usual one, so a thing that slows down, stops and starts again is no fault, and neither \
        is a cut. Arithmetic on recorded numbers.",
    limits: "INFO only: it cannot tell a dropped picture from a stop that is meant. A picture that is black or of one colour (its parts within 5 levels of 255) is no held picture. When more than a third of the pictures it can judge, five or more, stand too long at uneven distances, the film has no rhythm of its own, and the check is SKIP: so can a screen recording be, and so is a film that stumbles all the time. Animation in which every picture is shown \
        twice or three times is even, and passes. A film of 24 pictures a second that was turned into 30 by repeats holds one \
        picture in every 4, and that is told. A video that was coded again after \
        the repeat, with a strong or a slow-moving picture, can differ by more than same there, and then the repeat is not \
        seen. It sees the whole picture only: when one thing stumbles while the rest \
        moves on, nothing is repeated. Under six even pictures around it nothing is said.",
    fix: "render the move again at the frame rate of the film, and look for frames that came late or twice",
};
struct Held;

/// One picture: when it came, when the next one came, and how much it differs from the one before.
struct Shown {
    from: f64,
    to: f64,
    change: f64,
    sample: usize,
}
impl Shown {
    fn long(&self) -> f64 {
        self.to - self.from
    }
}
fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    if v.is_empty() {
        0.0
    } else {
        (v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.0
    }
}
/// How far the parts of a plain picture may lie apart, in levels of 255. Measured on 120 made films with black and one-colour
/// pictures, coded with five common encoders, half of them with light grain: the 99th percentile is 4.3, rounded up.
const PLAIN: f64 = 5.0;
/// true when a picture is black, or of one colour all over: no part of it is more than PLAIN levels from another.
fn is_plain(film: &Film, sample: usize) -> bool {
    let Some(p) = &film.samples[sample].pixels else { return false };
    let levels: Vec<f64> = match &p.tiles {
        Some(t) => t.luma.iter().map(|v| *v as f64 / 10.0).collect(),
        None => p.lum.iter().map(|v| 255.0 * v.max(0.0).powf(1.0 / 2.2)).collect(),
    };
    let (low, high) = levels.iter().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    levels.len() > 1 && high - low <= PLAIN
}
/// When pictures are held at even distances, how many apart: 24 pictures a second turned into 30 give 4.
fn every(places: &[usize]) -> Option<usize> {
    let mut gaps: Vec<usize> = places.windows(2).map(|w| w[1] - w[0]).collect();
    gaps.sort();
    let usual = *gaps.get(gaps.len() / 2)?;
    let same = gaps.iter().filter(|g| **g == usual).count();
    (gaps.len() >= 3 && same * 10 >= gaps.len() * 8).then_some(usual)
}
/// The pictures of a run, with repeats joined to the picture that they repeat.
fn shown(film: &Film, run: &[usize], same: f64) -> Vec<Shown> {
    let diff: Vec<f64> =
        run.iter().map(|s| film.samples[*s].pixels.as_ref().and_then(|p| p.diff).unwrap_or(0.0)).collect();
    let time = |k: usize| film.samples[run[k]].t;
    let mut out: Vec<Shown> = Vec::new();
    let (mut a, mut b) = (0, 0);
    for k in 0..run.len() {
        while time(a) < time(k) - 0.25 - 1e-9 {
            a += 1;
        }
        while b < run.len() && time(b) <= time(k) + 0.25 + 1e-9 {
            b += 1;
        }
        let mut near = diff[a..b].to_vec();
        near.sort_by(f64::total_cmp);
        let around = near[(near.len() - 1) * 4 / 5];
        let (from, to) = film.hold(run[k]);
        match out.last_mut() {
            Some(last) if diff[k] <= NONE.max(same * around) => last.to = to,
            _ => out.push(Shown { from, to, change: diff[k], sample: run[k] }),
        }
    }
    out
}

impl Check for Held {
    fn law(&self) -> &'static Law {
        &HELD
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        if !needs_frames(film, out) {
            return;
        }
        let p = |name: &str| cx.param(&HELD, name);
        let (over, extra, pause, same) = (p("over"), p("extra"), p("pause"), p("same"));
        // the picture, and how long those around it stand
        let mut held: Vec<(Shown, f64, usize)> = Vec::new();
        let mut before = 0;
        for run in pixel_runs(film) {
            let all = shown(film, &run, same);
            let mut found = Vec::new();
            for i in SIDE + 1..all.len().saturating_sub(SIDE) {
                let beside = || (i - SIDE..=i + SIDE).filter(|k| *k != i);
                let usual = median(beside().map(|k| all[k].long()).collect());
                if beside().any(|k| all[k].long() >= over * usual - 1e-9) {
                    continue;
                }
                let change = median(beside().map(|k| all[k].change).collect());
                let goes_on = |c: f64| c >= 0.5 * change && c <= 4.0 * change;
                if !goes_on(all[i].change) || !goes_on(all[i + 1].change) {
                    continue;
                }
                out.tested();
                let long = all[i].long();
                let stands = long >= over * usual - 1e-9 && long - usual >= extra - 1e-9 && long <= pause + 1e-9;
                if stands && !is_plain(film, all[i].sample) {
                    found.push((i, usual));
                }
            }
            let mut all: Vec<Option<Shown>> = all.into_iter().map(Some).collect();
            held.extend(found.into_iter().map(|(i, u)| (all[i].take().expect("each once"), u, before + i)));
            before += all.len() + 2;
        }
        if out.tested == 0 {
            out.skip("nothing moves evenly for seven pictures in a row");
        }
        let even = every(&held.iter().map(|h| h.2).collect::<Vec<_>>());
        if even.is_none() && held.len() >= 5 && held.len() * 3 > out.tested {
            let tested = std::mem::take(&mut out.tested);
            out.skip(format!(
                "{} of {} pictures inside its moves stand too long, at uneven distances: it has no rhythm of its own",
                held.len(),
                tested
            ));
            return;
        }
        // those within a second of each other are one finding
        for group in held.chunk_by(|a, b| b.0.from - a.0.to <= 1.0) {
            let worst = group.iter().max_by(|a, b| (a.0.long() / a.1).total_cmp(&(b.0.long() / b.1))).expect("one");
            let (long, usual, first) = (worst.0.long(), worst.1, &group[0].0);
            let what = if group.len() == 1 {
                "one picture stands".to_string()
            } else {
                format!("{} pictures stand for up to", group.len())
            };
            let gap = if group.len() == 1 { " for" } else { "" };
            // the pattern is told when it holds for this stretch
            let each = every(&group.iter().map(|h| h.2).collect::<Vec<_>>());
            let each = each.map_or(String::new(), |n| format!("; it is one picture in every {n}"));
            out.push(Finding {
                check: HELD.id,
                level: Level::Info,
                from: first.from,
                to: group[group.len() - 1].0.to,
                line: film.lines[first.sample],
                seen: no_box(worst.0.from),
                measured: long,
                limit: over * usual,
                unit: "s",
                bound: 1e-9,
                basis: Basis::Sample,
                message: format!("{what}{gap} {long:.3} s inside a move in which {usual:.3} s is usual{each}"),
                waived: None,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use film_core::{config::Config, model::*, report::CheckReport, testkit::*};

    /// A film of one picture for each number: how much it differs from the one before.
    fn film(fps: f64, diffs: &[f64]) -> Film {
        Make::frames([320.0, 180.0], fps, diffs.len() as f64 / fps, |i, t| Sample {
            pixels: Some(Pixels {
                cols: 1,
                rows: 1,
                lum: vec![0.5],
                white: 0.0,
                black: 0.0,
                diff: (i > 0).then_some(diffs[i]),
                frames: None,
                tiles: None,
            }),
            ..at(t)
        })
        .build()
    }
    fn run(f: &Film) -> CheckReport {
        one(Box::new(Held), f, &Config::default())
    }
    /// n pictures that change by about 3 levels, with some of them put in twice or more: (after which one, how often).
    fn moving(n: usize, again: &[(usize, usize)]) -> Vec<f64> {
        let mut v = Vec::new();
        for i in 0..n {
            v.push(3.0 + 0.5 * (i as f64 * 0.7).sin());
            let more = again.iter().filter(|a| a.0 == i).map(|a| a.1).sum();
            v.extend(std::iter::repeat_n(0.01, more));
        }
        v
    }
    /// The same, with this picture shown from here to here: a grid of luminance.
    fn with(mut f: Film, from: usize, to: usize, lum: &[f64]) -> Film {
        for (i, s) in f.samples.iter_mut().enumerate() {
            let p = s.pixels.as_mut().unwrap();
            (p.cols, p.lum) = (2, if (from..=to).contains(&i) { lum.to_vec() } else { vec![0.1, 0.6] });
        }
        f
    }
    #[test]
    fn a_black_or_plain_picture_is_not_held() {
        // the picture goes dark for 0.27 s inside a move
        let f = || film(30.0, &moving(60, &[(30, 7)]));
        assert_eq!(run(&with(f(), 30, 37, &[0.1, 0.4])).findings.len(), 1);
        for plain in [[0.0, 0.0], [0.002, 0.003], [0.5, 0.51], [1.0, 1.0]] {
            assert_eq!(run(&with(f(), 30, 37, &plain)).verdict, Verdict::Pass, "{plain:?}");
        }
        // the finer grid counts when there is one: a dim light in a dark room is a picture
        let mut dim = with(f(), 30, 37, &[0.0, 0.0]);
        dim.samples[30].pixels.as_mut().unwrap().tiles = Some(Tiles { cols: 3, rows: 1, luma: vec![0, 90, 0] });
        assert_eq!(run(&dim).findings.len(), 1);
        // on both sides of the limit
        for (level, found) in [(50, 0), (51, 1)] {
            dim.samples[30].pixels.as_mut().unwrap().tiles = Some(Tiles { cols: 3, rows: 1, luma: vec![0, level, 0] });
            assert_eq!(run(&dim).findings.len(), found, "{level}");
        }
    }
    #[test]
    fn a_pattern_is_named_and_a_film_without_rhythm_is_let_be() {
        let r = run(&film(30.0, &moving(80, &(0..20).map(|k| (4 * k + 3, 1)).collect::<Vec<_>>())));
        assert!(r.findings.len() == 1 && r.findings[0].message.ends_with("one picture in every 4"), "{r:?}");
        // a recording of a screen: pictures come when they come
        let mut rng = Rng(5);
        let mut at = 4;
        let mut uneven = Vec::new();
        while at < 150 {
            uneven.push((at, 1 + rng.below(3)));
            at += 4 + rng.below(3);
        }
        let r = run(&film(30.0, &moving(160, &uneven)));
        assert!(r.verdict == Verdict::Skip && r.skipped.as_ref().unwrap().contains("no rhythm of its own"), "{r:?}");
        // the reason tells how many it saw, so that nobody takes it for a pass
        let told: Vec<usize> = r.skipped.unwrap().split(' ').filter_map(|w| w.parse().ok()).collect();
        assert_eq!((told.len(), told[0]), (2, uneven.len()));
        assert!(told[1] > told[0] && told[0] * 3 > told[1], "{told:?}");
        // three stumbles in a long even move are three stumbles
        let r = run(&film(30.0, &moving(400, &[(90, 1), (210, 1), (300, 1)])));
        assert_eq!(r.findings.len(), 3);
        // and so are six, at uneven distances, while most of the move is even
        let r = run(&film(30.0, &moving(400, &[(50, 1), (90, 1), (140, 1), (210, 1), (300, 1), (345, 1)])));
        assert_eq!(r.findings.len(), 6);
    }
    #[test]
    fn good_pixel_held() {
        let pass = |fps: f64, d: &[f64]| {
            let r = run(&film(fps, d));
            assert_eq!(r.verdict, Verdict::Pass, "{:?}", r.findings);
        };
        pass(30.0, &moving(60, &[]));
        // every picture twice, or three times, as drawn animation does
        for k in [1, 2] {
            pass(24.0, &moving(30, &(0..30).map(|i| (i, k)).collect::<Vec<_>>()));
        }
        // on twos, where the codec leaves a hair of a change in each repeat
        let hair: Vec<f64> = (0..60)
            .map(|i| {
                if i % 2 == 0 {
                    24.0
                } else if i == 31 {
                    0.45
                } else {
                    0.03
                }
            })
            .collect();
        pass(24.0, &hair);
        // a ball that hits the ground between two pictures: they are nearly the same, but not the same
        let ground: Vec<f64> = (0..60).map(|i| if i == 30 { 0.4 } else { 3.0 }).collect();
        pass(25.0, &ground);
        // one repeat at 60 frames a second, and a stop of half a second at 30
        pass(60.0, &moving(60, &[(30, 1)]));
        pass(30.0, &moving(60, &[(30, 15)]));
        // a ball at the top of its way: it slows down, stands for a moment and goes on
        let ball: Vec<f64> = (-30..30).map(|i| 0.2 * f64::abs(i as f64)).collect();
        pass(30.0, &ball);
        // a held picture, and then a cut
        let mut cut = moving(60, &[(30, 1)]);
        cut[32] = 60.0;
        pass(30.0, &cut);
        // a slideshow: a still for two seconds, then the next one, by a cut or by a fade of half a second
        for change in [vec![60.0], vec![3.0; 15]] {
            let slides: Vec<f64> = (0..6).flat_map(|_| [vec![0.0; 60], change.clone()].concat()).collect();
            let r = run(&film(30.0, &slides));
            assert!(r.findings.is_empty() && matches!(r.verdict, Verdict::Pass | Verdict::Skip), "{r:?}");
        }
        // a still film, and one that is too short
        for d in [vec![0.0; 40], vec![3.0; 6]] {
            let r = run(&film(30.0, &d));
            assert!(r.verdict == Verdict::Skip && r.skipped.unwrap().contains("evenly"));
        }
    }
    #[test]
    fn bad_pixel_held() {
        let r = run(&film(30.0, &moving(60, &[(30, 1)])));
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Info, 1));
        let f = &r.findings[0];
        assert!((f.from - 1.0).abs() < 1e-9 && (f.to - 32.0 / 30.0).abs() < 1e-9, "{} {}", f.from, f.to);
        assert_eq!(f.message, "one picture stands for 0.067 s inside a move in which 0.033 s is usual");
        // the codec made the repeat a little sharper
        let sharp: Vec<f64> = moving(60, &[(30, 1)]).iter().map(|d| if *d < 0.1 { 0.12 } else { *d }).collect();
        assert_eq!(run(&film(30.0, &sharp)).findings.len(), 1);
        // the picture that comes after a lost one is twice as far away
        let mut lost = moving(60, &[(30, 1)]);
        lost[32] *= 2.0;
        assert_eq!(run(&film(30.0, &lost)).findings.len(), 1);
        // 24 pictures a second shown at 30: one finding that counts them
        let r = run(&film(30.0, &moving(48, &(0..12).map(|i| (4 * i + 3, 1)).collect::<Vec<_>>())));
        assert_eq!(r.findings.len(), 1);
        assert!(r.findings[0].message.contains("pictures stand for up to 0.067 s"), "{}", r.findings[0].message);
        // on twos, one picture four times
        let twos: Vec<(usize, usize)> = (0..30).map(|i| (i, if i == 15 { 3 } else { 1 })).collect();
        let r = run(&film(24.0, &moving(30, &twos)));
        assert!(r.findings.len() == 1 && (r.findings[0].from - 1.25).abs() < 1e-9, "{:?}", r.findings);
    }
    #[test]
    fn prop_pixel_held() {
        let (mut r, mut bad, mut good, mut skipped) = (Rng(41), 0, 0, 0);
        for _ in 0..800 {
            let fps = [12.0, 24.0, 25.0, 30.0, 50.0, 60.0][r.below(6)];
            let base = 1 + r.below(3);
            // each picture: for how many frames it stands, and how much it differs from the one before
            let all: Vec<(usize, f64)> = (0..12 + r.below(30))
                .map(|_| {
                    let more = if r.below(9) == 0 { 1 + r.below(8) } else { 0 };
                    (base + more, if r.below(12) == 0 { r.range(0.5, 40.0) } else { r.range(2.0, 4.0) })
                })
                .collect();
            let diffs: Vec<f64> =
                all.iter().flat_map(|(n, d)| (0..*n).map(|k| if k == 0 { *d } else { 0.004 })).collect();
            // the law, word for word, on the pictures that were put in
            let (mut asked, mut fault) = (false, false);
            for i in 4..all.len().saturating_sub(3) {
                let six = [i - 3, i - 2, i - 1, i + 1, i + 2, i + 3];
                let mid = |mut v: Vec<f64>| {
                    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    (v[2] + v[3]) / 2.0
                };
                let usual = mid(six.iter().map(|k| all[*k].0 as f64).collect());
                let change = mid(six.iter().map(|k| all[*k].1).collect());
                let even = six.iter().all(|k| (all[*k].0 as f64) < 1.5 * usual - 1e-7);
                let on = [all[i].1, all[i + 1].1].iter().all(|c| *c >= change / 2.0 && *c <= change * 4.0);
                if even && on {
                    asked = true;
                    let n = all[i].0 as f64;
                    fault |= n >= 1.5 * usual - 1e-7 && (n - usual) / fps >= 0.025 - 1e-9 && n / fps <= 0.3 + 1e-9;
                }
            }
            let got = run(&film(fps, &diffs)).verdict;
            let want = if fault {
                Verdict::Info
            } else if asked {
                Verdict::Pass
            } else {
                Verdict::Skip
            };
            assert_eq!(got, want, "{fps} {all:?}");
            match want {
                Verdict::Info => bad += 1,
                Verdict::Pass => good += 1,
                _ => skipped += 1,
            }
        }
        println!("pixel.held: {bad} films with the fault, {good} without, {skipped} not tested");
        assert!(bad > 150 && good > 150, "{bad} {good}");
    }
    /// Another frame rate that shows each picture as long as before, and a later time.
    #[test]
    fn held_does_not_hang_on_rate_or_time() {
        let f = film(25.0, &moving(50, &[(20, 1), (45, 2)]));
        let see = |f: &Film| run(f).findings.iter().map(|f| (f.from, f.to)).collect::<Vec<_>>();
        let want = see(&f);
        assert_eq!(want.len(), 1);
        let near = |a: &[(f64, f64)], by: f64| {
            a.len() == 1 && (a[0].0 - by - want[0].0).abs() < 1e-6 && (a[0].1 - by - want[0].1).abs() < 1e-6
        };
        for k in [2, 4] {
            assert!(near(&see(&rated(&f, k)), 0.0), "{:?} {want:?}", see(&rated(&f, k)));
        }
        assert!(near(&see(&shifted(&f, 10)), 0.4), "{:?}", see(&shifted(&f, 10)));
        assert!(near(&see(&scaled(&f, 3.0)), 0.0));
    }
}
