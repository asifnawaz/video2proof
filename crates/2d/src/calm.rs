//! Checks of how much of a decoded picture moves: pixel.still, pixel.dull, pixel.rest. They compare the tiles that a video
//! recorder writes for each frame with those of a quarter of a second earlier, and ask which share of them has changed. A
//! share is not hidden by one small thing that moves, or by the noise of a codec, as a mean over the picture is.
use crate::pixels::{needs_frames, no_box};
use film_core::{
    contract::*,
    film::Film,
    math::noise,
    model::{Rect, Tiles},
};

/// The checks of this file.
pub fn checks() -> Vec<Box<dyn Check>> {
    vec![Box::new(Still), Box::new(Dull), Box::new(Rest)]
}

const BACK: Param = Param {
    name: "back",
    default: 0.25,
    unit: "s",
    source: "long enough for a slow move to show, short enough to tell when it stops (choice)",
};
const SMALL: Param = Param {
    name: "change",
    default: 2.0,
    unit: "luma levels",
    source: "over the noise of a codec in the mean of a tile (choice, from 250 finished videos)",
};
const LARGE: Param = Param {
    name: "change",
    default: 8.0,
    unit: "luma levels",
    source: "over a sway or a drifting cloud (choice, from 250 finished videos)",
};
const CALM: Param = Param {
    name: "share",
    default: 0.004,
    unit: "of the picture",
    source: "4 tiles of 1200, the size of a small detail (choice, from 250 finished videos)",
};

/// Neighbouring samples with tiles of one size. A cut does not end a run: it is a change of the picture.
fn runs(film: &Film) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut last = None;
    for i in 0..film.samples.len() {
        let size = tiles(film, i).map(|t| (t.cols, t.rows));
        match out.last_mut() {
            Some(run) if size.is_some() && size == last => run.push(i),
            _ if size.is_some() => out.push(vec![i]),
            _ => {}
        }
        last = size;
    }
    out
}
fn tiles(film: &Film, s: usize) -> Option<&Tiles> {
    film.samples[s].pixels.as_ref()?.tiles.as_ref()
}

/// The places of the tiles that no rectangle to be left out reaches into.
fn kept(t: &Tiles, ignore: &[Rect]) -> Vec<usize> {
    let (cols, rows) = (t.cols as f64, t.rows as f64);
    let meets = |k: usize, r: &Rect| {
        let (x, y) = ((k % t.cols) as f64, (k / t.cols) as f64);
        let over = |from: f64, n: f64, a: f64, len: f64| (from + 1.0) / n > a + 1e-9 && from / n < a + len - 1e-9;
        over(x, cols, r[0], r[2]) && over(y, rows, r[1], r[3])
    };
    (0..t.luma.len()).filter(|k| !ignore.iter().any(|r| meets(*k, r))).collect()
}

/// Frames in a row in which the picture on show and the one that was on show `back` earlier stay the same two.
struct Piece {
    /// frames of the film
    from: usize,
    to: usize,
    /// the sample on show
    sample: usize,
    /// how many tiles are different
    moved: usize,
}
/// The pieces of a run, from its first frame on that has an earlier one to be compared with. Two pictures that stand for
/// long are compared once.
fn pieces(film: &Film, run: &[usize], keep: &[usize], back: f64, change: f64) -> Vec<Piece> {
    let base = (film.samples[run[0]].t * film.header.fps).round() as usize;
    let mut at = base;
    // the frame after the last one of each sample
    let ends: Vec<usize> = run
        .iter()
        .map(|s| {
            at += film.samples[*s].pixels.as_ref().map_or(1, |p| p.stands());
            at
        })
        .collect();
    let lag = ((back * film.header.fps).round() as usize).max(1);
    let moved = |a: usize, b: usize| {
        let (Some(x), Some(y)) = (tiles(film, run[a]), tiles(film, run[b])) else { return usize::MAX };
        let other = |k: &&usize| x.luma[**k].abs_diff(y.luma[**k]) as f64 > change * 10.0 + 1e-9;
        if a == b {
            0
        } else {
            keep.iter().filter(other).count()
        }
    };
    let (mut now, mut then, mut out) = (0, 0, Vec::new());
    let mut from = base.saturating_add(lag);
    while from < at {
        while ends[now] <= from {
            now += 1;
        }
        while ends[then] <= from - lag {
            then += 1;
        }
        let to = ends[now].min(ends[then].saturating_add(lag));
        out.push(Piece { from, to, sample: run[now], moved: moved(now, then) });
        from = to;
    }
    out
}

/// A time in which one tile at most, or less than a share of the picture, changes.
struct Calm {
    from: f64,
    to: f64,
    /// the first sample in it
    sample: usize,
}
impl Calm {
    fn long(&self) -> f64 {
        self.to - self.from
    }
}
struct Curve {
    /// all of them, in the order of time
    calm: Vec<Calm>,
    /// every frame of the film belongs to a run that could be compared
    whole: bool,
}
/// Goes through the film, or says why it cannot. One call of tested() for each run that is long enough to compare.
fn curve(cx: &Cx, out: &mut Out, law: &'static Law) -> Option<Curve> {
    let film = cx.film;
    if !needs_frames(film, out) {
        return None;
    }
    let runs = runs(film);
    let Some(first) = runs.first() else {
        out.skip("the film has no tiles (pixels.tiles): record the video again with this version");
        return None;
    };
    let ignore: Vec<Rect> = cx.cfg.ignore.values().copied().collect();
    let (back, change, share) = (cx.param(law, "back"), cx.param(law, "change"), cx.param(law, "share"));
    let (fps, mut calm, mut whole) = (film.header.fps, Vec::<Calm>::new(), true);
    let mut empty = true;
    for run in &runs {
        let one = tiles(film, run[0]).expect("a run has tiles");
        let (keep, all) = (kept(one, &ignore), one.luma.len() as f64);
        let pieces = pieces(film, run, &keep, back, change);
        empty &= keep.is_empty();
        if keep.is_empty() || pieces.is_empty() {
            whole = false;
            continue;
        }
        out.tested();
        let mut open = false;
        for (k, p) in pieces.iter().enumerate() {
            // a single tile never counts, however few there are
            let now = p.moved <= 1 || (p.moved as f64 / all) < share;
            let to = (p.to as f64 / fps).min(film.header.duration);
            if now && open {
                calm.last_mut().expect("an open one").to = to;
            } else if now {
                // before the first picture that can be compared the film is taken to be as it is there
                let from = if k == 0 { film.samples[run[0]].t } else { p.from as f64 / fps };
                calm.push(Calm { from, to, sample: if k == 0 { run[0] } else { p.sample } });
            }
            open = now;
        }
    }
    if empty {
        out.skip("[ignore] leaves out the whole picture");
        return None;
    }
    whole &= runs.len() == 1 && first.len() == film.samples.len();
    Some(Curve { calm, whole })
}
/// One finding over some time of the film.
fn finding(film: &Film, law: &'static Law, at: &Calm, measured: f64, limit: f64, message: String) -> Finding {
    Finding {
        check: law.id,
        level: Level::Info,
        from: at.from,
        to: at.to,
        line: film.lines[at.sample],
        seen: no_box(film.samples[at.sample].t),
        measured,
        limit,
        unit: "s",
        bound: noise(film.header.duration),
        basis: Basis::Sample,
        message,
        waived: None,
    }
}
fn percent(share: f64) -> String {
    format!("{} percent", (share * 1e4).round() / 1e2)
}

// ---------------------------------------------------------------- pixel.still
static STILL: Law = Law {
    id: "pixel.still",
    title: "The picture as a whole does not stand still",
    law: "There is no stretch of still seconds or more in which, at every frame, the tiles whose mean luma is more than change levels away from what it was back seconds earlier are a single one, or make up less than share of the picture.",
    grade: Level::Info,
    needs: &[Need::Pixels],
    params: &[
        Param { name: "still", default: 2.0, unit: "s", source: "as in pixel.freeze: a frozen picture this long reads as a fault (choice)" },
        Param { name: "share", default: 0.002, unit: "of the picture", source: "2 tiles of 1200, a speck (choice, from 250 finished videos)" },
        SMALL,
        BACK,
    ],
    proof: "A tile is a thirtieth of the width, and the recorder gives its mean 8-bit luma in tenths of a level. Each frame \
        is compared with the one that was on show back seconds earlier, in whole frames, and the tiles that differ are \
        counted. A single one is always let pass, so one spot that flickers does not hide a dead picture of any shape. Arithmetic on recorded numbers, which are rounded: a change is known to 0.1 levels.",
    limits: "INFO only: a held picture can be meant. The picture has stood up to back seconds longer than the stretch, since a \
        frame counts only when nothing has changed for that long. A small thing that moves in one or two tiles is not seen, \
        and that is the purpose: pixel.freeze asks whether anything changes at all. In a film written by hand with only a few tiles, one tile is a large part of the \
        picture, and it is let pass there too. A loop that comes round exactly once in back \
        seconds looks still, and so does a change of colour that keeps the luma, or a slow fade under change in back seconds.",
    fix: "let something in the scene go on, or cut the held picture",
};
struct Still;
impl Check for Still {
    fn law(&self) -> &'static Law {
        &STILL
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let (still, share) = (cx.param(&STILL, "still"), cx.param(&STILL, "share"));
        let Some(c) = curve(cx, out, &STILL) else { return };
        for s in c.calm.iter().filter(|s| s.long() >= still - 1e-9) {
            let (len, share) = (s.long(), percent(share));
            let say = format!("at most one tile, or less than {share} of the picture, changes for {len:.1} s ({still:.1} s is the most)");
            out.push(finding(cx.film, &STILL, s, len, still, say));
        }
    }
}

// ---------------------------------------------------------------- pixel.dull
static DULL: Law = Law {
    id: "pixel.dull",
    title: "Something happens in the picture",
    law: "There is no stretch of dull seconds or more in which, at every frame, the tiles whose mean luma is more than change levels away from what it was back seconds earlier are a single one, or make up less than share of the picture.",
    grade: Level::Info,
    needs: &[Need::Pixels],
    params: &[
        Param { name: "dull", default: 10.0, unit: "s", source: "twice the longest such stretch of a typical video (choice, from 250 finished videos)" },
        CALM,
        LARGE,
        BACK,
    ],
    proof: "The arithmetic of pixel.still, with a larger change: a sway, a drifting cloud or a slow light stays under it, a \
        thing that goes from one place to another does not.",
    limits: "INFO only: a long quiet view can be meant, and a sound or a voice may carry it. A picture that stands still \
        counts too. A thing of nearly the luma of what lies behind it, or one smaller than a few tiles, can cross the \
        picture without being seen. The limits come from one set of drawn videos; other kinds may need others.",
    fix: "let something happen in the scene, or shorten it",
};
struct Dull;
impl Check for Dull {
    fn law(&self) -> &'static Law {
        &DULL
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let (dull, share) = (cx.param(&DULL, "dull"), cx.param(&DULL, "share"));
        let Some(c) = curve(cx, out, &DULL) else { return };
        for s in c.calm.iter().filter(|s| s.long() >= dull - 1e-9) {
            let (len, share) = (s.long(), percent(share));
            let say = format!(
                "only small changes for {len:.1} s: at most one tile, or less than {share} of the picture, moves ({dull:.1} s is the most)"
            );
            out.push(finding(cx.film, &DULL, s, len, dull, say));
        }
    }
}

// ---------------------------------------------------------------- pixel.rest
static REST: Law = Law {
    id: "pixel.rest",
    title: "The picture comes to rest somewhere",
    law: "A film of at least film seconds has a stretch of rest seconds or more in which, at every frame, the tiles whose mean luma is more than change levels away from what it was back seconds earlier are a single one, or make up less than share of the picture.",
    grade: Level::Info,
    needs: &[Need::Pixels],
    params: &[
        Param { name: "rest", default: 1.0, unit: "s", source: "time to take in a picture (choice, from 250 finished videos)" },
        Param { name: "film", default: 5.0, unit: "s", source: "a shorter film may be one move (choice)" },
        CALM,
        LARGE,
        BACK,
    ],
    proof: "The arithmetic of pixel.dull. All such stretches are found, and the longest of them is shorter than rest.",
    limits: "INFO only: weather, water, a crowd or a camera that travels keeps a film in motion, and that can be meant. A film \
        with parts that have no tiles is UNSURE when the rest of it has no calm stretch.",
    fix: "hold the picture for a second after something has happened, or let the background move less",
};
struct Rest;
impl Check for Rest {
    fn law(&self) -> &'static Law {
        &REST
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let (rest, least) = (cx.param(&REST, "rest"), cx.param(&REST, "film"));
        let long = cx.film.header.duration;
        if long < least - 1e-9 {
            out.skip(format!("the film lasts {long:.1} s, and one under {least:.1} s need not rest"));
            return;
        }
        let Some(c) = curve(cx, out, &REST) else { return };
        let most = c.calm.iter().map(Calm::long).fold(0.0, f64::max);
        if most >= rest - 1e-9 {
            return;
        }
        if !c.whole {
            out.unsure("no calm stretch was found, but a part of the film has no tiles to compare");
            return;
        }
        let all = Calm { from: 0.0, to: long, sample: 0 };
        let say =
            format!("the picture never rests: its longest calm stretch lasts {most:.1} s ({rest:.1} s is the least)");
        out.push(finding(cx.film, &REST, &all, most, rest, say));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use film_core::{config::Config, model::*, report::CheckReport, testkit::*};

    const FPS: f64 = 20.0;
    const COLS: usize = 30;
    const ROWS: usize = 40;
    /// luma in levels, from the frame and the tile
    fn film(seconds: f64, luma: impl Fn(usize, usize) -> f64) -> Film {
        shaped(ROWS, seconds, luma)
    }
    fn shaped(rows: usize, seconds: f64, luma: impl Fn(usize, usize) -> f64) -> Film {
        Make::frames([1080.0, 36.0 * rows as f64], FPS, seconds, |k, t| {
            let luma = (0..COLS * rows).map(|c| (luma(k, c) * 10.0).round() as u16).collect();
            Sample { pixels: Some(px(Some(Tiles { cols: COLS, rows, luma }), 1)), ..at(t) }
        })
        .build()
    }
    fn px(tiles: Option<Tiles>, stands: u32) -> Pixels {
        let frames = (stands > 1).then_some(stands);
        Pixels { cols: 1, rows: 1, lum: vec![0.5], white: 0.0, black: 0.0, diff: None, frames, tiles }
    }
    fn go(c: impl Check + 'static, f: &Film) -> CheckReport {
        one(Box::new(c), f, &Config::default())
    }
    fn with(c: impl Check + 'static, f: &Film, toml: &str) -> CheckReport {
        one(Box::new(c), f, &Config::parse(toml).unwrap())
    }
    fn span(r: &CheckReport) -> Vec<(f64, f64)> {
        let ms = |t: f64| (t * 1e3).round() / 1e3;
        r.findings.iter().map(|f| (ms(f.from), ms(f.to))).collect()
    }
    /// a light bar of a few tiles that goes down the picture, one row a frame, while moves(frame)
    fn bar(k: usize, c: usize, moves: impl Fn(usize) -> bool) -> f64 {
        let row = (1..=k).filter(|k| moves(*k)).count() % ROWS;
        if c / COLS == row && c % COLS < 12 {
            200.0
        } else {
            60.0
        }
    }

    #[test]
    fn good_pixel_still() {
        let r = go(Still, &film(6.0, |k, c| bar(k, c, |_| true)));
        assert_eq!((r.verdict, r.tested), (Verdict::Pass, 1));
        // a held picture of 2 s: a quarter of a second of it goes by before it counts
        let r = go(Still, &film(6.0, |k, c| bar(k, c, |k| !(40..79).contains(&k))));
        assert_eq!(r.verdict, Verdict::Pass);
        // a cut in the middle of a still time
        let r = go(Still, &film(3.0, |k, _| if k < 30 { 40.0 } else { 90.0 }));
        assert_eq!(r.verdict, Verdict::Pass);
    }
    #[test]
    fn bad_pixel_still() {
        // moves until frame 39, the last picture that is new; from frame 44 on, 5 frames back is the same one
        let held = |k: usize| !(40..100).contains(&k);
        let r = go(Still, &film(8.0, |k, c| bar(k, c, held)));
        assert_eq!((r.verdict, span(&r)), (Verdict::Info, vec![(2.2, 5.0)]));
        assert_eq!((r.findings[0].line, r.findings[0].limit), (46, 2.0));
        // one tile that flickers at full contrast, and noise of one level everywhere: it is still found. The mean change
        // from frame to frame is far over the limit of pixel.freeze
        let noisy = film(8.0, |k, c| match c {
            1000 => [20.0, 240.0][k / 3 % 2],
            _ => bar(k, c, held) + ((k * 7 + c * 13) % 3) as f64 / 2.0,
        });
        assert_eq!(span(&go(Still, &noisy)), [(2.2, 5.0)]);
        // still from the start, and to the end
        assert_eq!(span(&go(Still, &film(3.0, |_, _| 9.0))), [(0.0, 3.0)]);
    }
    #[test]
    fn good_pixel_dull() {
        assert_eq!(go(Dull, &film(12.0, |k, c| bar(k, c, |_| true))).verdict, Verdict::Pass);
        // a sway, with one move in the middle
        let r = go(Dull, &film(16.0, |k, c| bar(k, c, |k| k == 160) + 3.0 * (k as f64 / 5.0).sin()));
        assert_eq!(r.verdict, Verdict::Pass);
    }
    #[test]
    fn bad_pixel_dull() {
        // the light sways by 3 levels all over the picture for 11 s, then the bar moves
        let f = film(13.0, |k, c| bar(k, c, |k| k >= 220) + 3.0 * (k as f64 / 5.0).sin());
        assert_eq!(go(Still, &f).verdict, Verdict::Pass);
        let r = go(Dull, &f);
        assert_eq!((r.verdict, span(&r)), (Verdict::Info, vec![(0.0, 11.0)]));
        assert_eq!(with(Dull, &f, "[check.\"pixel.dull\"]\ndull = 11.5").verdict, Verdict::Pass);
    }
    #[test]
    fn good_pixel_rest() {
        // rests for 1.25 s, of which the first quarter of a second does not count
        let r = go(Rest, &film(6.0, |k, c| bar(k, c, |k| !(40..64).contains(&k))));
        assert_eq!(r.verdict, Verdict::Pass);
        // too short to be asked
        let r = go(Rest, &film(4.9, |k, c| bar(k, c, |_| true)));
        assert_eq!((r.verdict, r.skipped.is_some()), (Verdict::Skip, true));
    }
    #[test]
    fn bad_pixel_rest() {
        let r = go(Rest, &film(6.0, |k, c| bar(k, c, |k| !(40..63).contains(&k))));
        assert_eq!((r.verdict, span(&r)), (Verdict::Info, vec![(0.0, 6.0)]));
        assert!((r.findings[0].measured - 0.95).abs() < 1e-9, "{:?}", r.findings);
        let f = film(5.0, |k, c| bar(k, c, |_| true));
        assert_eq!(go(Rest, &f).verdict, Verdict::Info);
        assert_eq!(with(Rest, &f, "[check.\"pixel.rest\"]\nfilm = 6").verdict, Verdict::Skip);
    }

    #[test]
    fn exactly_the_share_is_not_under_it() {
        // so many tiles of 1200 flicker
        for (n, want) in [(12, Verdict::Pass), (11, Verdict::Info)] {
            let f = film(4.0, |k, c| if c < n { [20.0, 90.0][k / 5 % 2] } else { 60.0 });
            assert_eq!(with(Still, &f, "[check.\"pixel.still\"]\nshare = 0.01").verdict, want, "{n}");
        }
    }
    #[test]
    fn one_tile_is_let_pass_in_a_wide_picture_too() {
        // 390 tiles, as in a cinema picture, and 240: one tile is 0.26 and 0.42 percent, over the share of still, and of all
        for rows in [13, 8] {
            for (n, [still, dull, rest]) in
                [(1, [Verdict::Info, Verdict::Info, Verdict::Pass]), (2, [Verdict::Pass, Verdict::Pass, Verdict::Info])]
            {
                let f =
                    shaped(rows, 11.0, |k, c| if (100..100 + n).contains(&c) { [20.0, 90.0][k / 5 % 2] } else { 60.0 });
                assert_eq!(go(Still, &f).verdict, still, "still: {n} of {rows} rows");
                assert_eq!(go(Dull, &f).verdict, dull, "dull: {n} of {rows} rows");
                assert_eq!(go(Rest, &f).verdict, rest, "rest: {n} of {rows} rows");
            }
        }
    }
    #[test]
    fn a_part_of_the_picture_can_be_left_out() {
        // a still picture with a caption that changes in the lowest tenth: 4 rows of tiles
        let f = film(6.0, |k, c| if c >= 36 * COLS { (k * 37 % 200) as f64 } else { 80.0 });
        for (toml, want) in [
            ("", Verdict::Pass),
            ("[ignore]\ncaptions = [0, 0.9, 1, 0.1]", Verdict::Info),
            // two parts, which reach into the tiles at their edges
            ("[ignore]\na = [0, 0.91, 0.5, 0.09]\nb = [0.49, 0.91, 0.51, 0.08]", Verdict::Info),
            // one row of the caption is left
            ("[ignore]\ncaptions = [0, 0.925, 1, 0.075]", Verdict::Pass),
            ("[ignore]\nall = [0, 0, 1, 1]", Verdict::Skip),
        ] {
            let cfg = Config::parse(toml).unwrap();
            let r = film_core::report::run(&f, &cfg, &[Box::new(Still)]);
            assert_eq!(r.checks[0].verdict, want, "{toml}");
            // a part that nobody looks at is named in the report
            assert_eq!(r.notes.iter().filter(|n| n.contains("[ignore]")).count(), cfg.ignore.len().min(1), "{toml}");
        }
    }
    #[test]
    fn what_cannot_be_compared_is_not_a_pass() {
        // no tiles, no frames, and a film shorter than a quarter of a second
        let none = Make::frames([100.0, 100.0], FPS, 6.0, |_, t| Sample { pixels: Some(px(None, 1)), ..at(t) }).build();
        let mut sparse = Make::sparse([100.0, 100.0], FPS, 6.0);
        let one = Tiles { cols: 1, rows: 1, luma: vec![7] };
        sparse.sample(Sample { pixels: Some(px(Some(one.clone()), 1)), ..at(0.0) });
        for f in [none, sparse.build(), film(0.25, |_, _| 5.0)] {
            for c in checks() {
                assert_eq!(super::tests::one(c, &f, &Config::default()).verdict, Verdict::Skip);
            }
        }
        // tiles in the first half only: whether the film rests is open
        let half = |luma: fn(usize) -> u16| {
            Make::frames([100.0, 100.0], FPS, 6.0, |k, t| {
                let t1 = Tiles { cols: 2, rows: 1, luma: vec![luma(k); 2] };
                Sample { pixels: Some(px((k < 60).then_some(t1), 1)), ..at(t) }
            })
            .build()
        };
        assert_eq!(go(Rest, &half(|k| (k * 700 % 2500) as u16)).verdict, Verdict::Unsure);
        assert_eq!(go(Rest, &half(|_| 9)).verdict, Verdict::Pass);
        assert_eq!(span(&go(Still, &half(|_| 9))), [(0.0, 3.0)]);
    }

    /// A film as the property tests make it: its pictures, and how many frames each stands.
    struct Strip {
        fps: f64,
        size: [usize; 2],
        shown: Vec<(Vec<u16>, u32)>,
    }
    impl Strip {
        /// Times of rest, of a sway, and of moves; now and then a picture stands, or a tile flickers.
        /// lively: mostly moves, and no long rest.
        fn random(r: &mut Rng, lively: bool) -> Strip {
            let fps = [4.0, 10.0, 12.0, 25.0, 30.0][r.below(5)];
            let size = [1 + r.below(30), 1 + r.below(20)];
            let n = size[0] * size[1];
            let mut now: Vec<u16> = (0..n).map(|_| r.below(2551) as u16).collect();
            let mut shown = Vec::new();
            for _ in 0..1 + r.below(7) {
                let kind = if lively && r.below(4) > 0 { 2 + r.below(2) } else { r.below(4) };
                let most = fps * if lively && kind < 2 { 1.6 } else { [0.5, 2.0, 6.0][r.below(3)] };
                let frames = 1 + r.below(most as usize + 1);
                let flicker = (r.below(3) == 0).then(|| r.below(n));
                for _ in 0..frames {
                    // the most that a tile changes in this frame, and how many do
                    let (by, many) = [(0, 0), (15, n), (60, 1 + n / 8), (2550, 1 + n / 20)][kind];
                    for _ in 0..many {
                        let (k, d) = (r.below(n), r.below(2 * by + 1) as i32 - by as i32);
                        now[k] = (now[k] as i32 + d).clamp(0, 2550) as u16;
                    }
                    if let Some(k) = flicker {
                        now[k] = r.below(2551) as u16;
                    }
                    let stands = if !lively && r.below(12) == 0 { 1 + r.below(fps as usize * 3) as u32 } else { 1 };
                    shown.push((now.clone(), stands));
                }
            }
            Strip { fps, size, shown }
        }
        fn frames(&self) -> Vec<&Vec<u16>> {
            self.shown.iter().flat_map(|(p, n)| std::iter::repeat_n(p, *n as usize)).collect()
        }
        fn film(&self) -> Film {
            let mut m = Make::sparse([300.0, 300.0], self.fps, self.frames().len() as f64 / self.fps);
            m.header.sampling = Sampling::Frames;
            let mut k = 0;
            for (luma, stands) in &self.shown {
                let t = Tiles { cols: self.size[0], rows: self.size[1], luma: luma.clone() };
                m.sample(Sample { pixels: Some(px(Some(t), *stands)), ..at(k as f64 / self.fps) });
                k += *stands as usize;
            }
            m.build()
        }
    }
    /// The slow way: every frame is written out, each start is tried with each end, and only stretches that cannot be made
    /// longer are kept. skip: rows and columns [from, to) that are left out. Gives frames.
    fn slow(strip: &Strip, change: i32, share: f64, skip: [usize; 4]) -> Vec<(usize, usize)> {
        let (all, [cols, rows]) = (strip.frames(), strip.size);
        let back = ((strip.fps / 4.0 + 0.5) as usize).max(1);
        if all.len() <= back {
            return vec![];
        }
        let calm: Vec<bool> = (back..all.len())
            .map(|f| {
                let mut moved = 0;
                for y in 0..rows {
                    for x in 0..cols {
                        let out = (skip[0]..skip[1]).contains(&x) && (skip[2]..skip[3]).contains(&y);
                        let (a, b) = (all[f][y * cols + x] as i32, all[f - back][y * cols + x] as i32);
                        moved += (!out && (a - b > change || b - a > change)) as usize;
                    }
                }
                moved < 2 || (moved as f64) < share * (cols * rows) as f64
            })
            .collect();
        // the frames before the first one that has an earlier one are as that one is
        let calm: Vec<bool> = std::iter::repeat_n(calm[0], back).chain(calm).collect();
        let mut out = vec![];
        for a in 0..calm.len() {
            for b in a + 1..=calm.len() {
                let ends = (a == 0 || !calm[a - 1]) && (b == calm.len() || !calm[b]);
                if ends && calm[a..b].iter().all(|c| *c) {
                    out.push((a, b));
                }
            }
        }
        out
    }
    /// Findings as frames, against the slow way.
    fn same(r: &CheckReport, strip: &Strip, want: &[(usize, usize)], round: usize) {
        let f = |t: f64| (t * strip.fps).round() as usize;
        let got: Vec<(usize, usize)> = r.findings.iter().map(|x| (f(x.from), f(x.to))).collect();
        assert_eq!(got, want, "round {round}: {} at {} frames a second", r.id, strip.fps);
        assert!(r.findings.iter().all(|x| (x.from * strip.fps - f(x.from) as f64).abs() < 1e-6), "round {round}");
    }
    /// A film by random, a part to leave out in some, and the config that says so.
    fn draw(r: &mut Rng, lively: bool) -> (Strip, [usize; 4], String) {
        let strip = Strip::random(r, lively);
        let [cols, rows] = strip.size;
        if r.below(3) > 0 || rows < 2 {
            return (strip, [0; 4], String::new());
        }
        let (x, y) = (r.below(cols), 1 + r.below(rows - 1));
        let [a, b] = [x as f64 / cols as f64, y as f64 / rows as f64];
        let toml = format!("[ignore]\ncaptions = [{a}, {b}, {}, {}]\n", 1.0 - a, 1.0 - b);
        (strip, [x, cols, y, rows], toml)
    }

    #[test]
    fn prop_pixel_still() {
        let (mut r, mut bad, mut good) = (Rng(941), 0, 0);
        for round in 0..400 {
            let (strip, skip, toml) = draw(&mut r, false);
            let f = strip.film();
            let got = with(Still, &f, &toml);
            let mut want = slow(&strip, 20, 0.002, skip);
            want.retain(|(a, b)| (b - a) as f64 / strip.fps > 2.0 - 1e-6);
            same(&got, &strip, &want, round);
            bad += want.len();
            good += want.is_empty() as usize;
            // later in time, and at another size
            let far = go(Still, &shifted(&f, 7));
            let near = go(Still, &f);
            assert_eq!(far.findings.len(), near.findings.len(), "round {round}");
            for (x, y) in far.findings.iter().zip(&near.findings) {
                assert!(
                    (x.from - y.from - 7.0 / strip.fps).abs() < 1e-9 && (x.to - y.to - 7.0 / strip.fps).abs() < 1e-9
                );
            }
            assert_eq!(span(&go(Still, &scaled(&f, 2.0))), span(&near));
        }
        println!("pixel.still: {bad} stretches found, {good} films without one");
        assert!(bad > 80 && good > 80, "{bad} {good}");
    }
    #[test]
    fn prop_pixel_dull() {
        let (mut r, mut bad, mut good) = (Rng(942), 0, 0);
        for round in 0..400 {
            let (strip, skip, toml) = draw(&mut r, false);
            let limit = [10.0, 3.0][r.below(2)];
            let got = with(Dull, &strip.film(), &format!("{toml}[check.\"pixel.dull\"]\ndull = {limit}"));
            let mut want = slow(&strip, 80, 0.004, skip);
            want.retain(|(a, b)| (b - a) as f64 / strip.fps > limit - 1e-6);
            same(&got, &strip, &want, round);
            bad += want.len();
            good += want.is_empty() as usize;
        }
        println!("pixel.dull: {bad} stretches found, {good} films without one");
        assert!(bad > 80 && good > 80, "{bad} {good}");
    }
    #[test]
    fn prop_pixel_rest() {
        let (mut r, mut bad, mut good, mut short) = (Rng(943), 0, 0, 0);
        for round in 0..600 {
            let (strip, skip, toml) = draw(&mut r, round % 2 == 0);
            let got = with(Rest, &strip.film(), &toml);
            let frames = strip.frames().len();
            if (frames as f64) < 5.0 * strip.fps - 1e-6 {
                assert_eq!(got.verdict, Verdict::Skip, "round {round}");
                short += 1;
                continue;
            }
            let most = slow(&strip, 80, 0.004, skip).iter().map(|(a, b)| b - a).max().unwrap_or(0);
            let rests = most as f64 / strip.fps > 1.0 - 1e-6;
            let want = if rests { vec![] } else { vec![(0, frames)] };
            same(&got, &strip, &want, round);
            if rests {
                good += 1;
            } else {
                assert!((got.findings[0].measured - most as f64 / strip.fps).abs() < 1e-9, "round {round}");
                bad += 1;
            }
        }
        println!("pixel.rest: {bad} films never rest, {good} do, {short} are too short to be asked");
        assert!(bad > 40 && good > 100 && short > 40, "{bad} {good} {short}");
    }
}
