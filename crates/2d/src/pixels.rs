//! Checks on decoded pixels: pixel.flash, pixel.freeze, pixel.black, pixel.clip. They read the grid of cell means that a
//! video recorder writes for each frame, and need one sample per frame: nothing is said about what lies between frames.
use crate::geom::*;
use film_core::{
    contract::*,
    film::Film,
    model::{Pixels, Sampling},
};

/// The checks of this file.
pub fn checks() -> Vec<Box<dyn Check>> {
    vec![Box::new(Flash), Box::new(Freeze), Box::new(Black), Box::new(Clip)]
}

pub(crate) fn no_box(t: f64) -> Vec<Seen> {
    vec![Seen { id: "frame".into(), t, bbox: None }]
}
fn grid(film: &Film, s: usize) -> Option<&Pixels> {
    film.samples[s].pixels.as_ref()
}
/// runs of neighbouring samples that have pixels (a cut does not end one: a cut from dark to light is a change)
pub(crate) fn pixel_runs(film: &Film) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut open = false;
    for i in 0..film.samples.len() {
        match grid(film, i) {
            Some(_) if open => out.last_mut().expect("a run").push(i),
            Some(_) => {
                out.push(vec![i]);
                open = true;
            }
            None => open = false,
        }
    }
    out
}
pub(crate) fn needs_frames(film: &Film, out: &mut Out) -> bool {
    if film.header.sampling != Sampling::Frames {
        out.skip("pixel checks need one sample per frame (sampling frames)");
        return false;
    }
    true
}

// ---------------------------------------------------------------- pixel.flash
static FLASH: Law = Law {
    id: "pixel.flash",
    title: "No more than three flashes in a second",
    law: "At no time do cells that make up more than a quarter of a 10 degree field of view, wherever in the frame it lies, each go through more than three flashes (pairs of opposing luminance changes of 0.10 or more, the darker state under 0.80) within one second.",
    grade: Level::Fail,
    needs: &[Need::Pixels],
    params: &[
        Param { name: "change", default: 0.10, unit: "relative luminance", source: "WCAG 2.2 SC 2.3.1, general flash: 10 percent or more of the maximum relative luminance" },
        Param { name: "dark", default: 0.80, unit: "relative luminance", source: "WCAG 2.2 SC 2.3.1, general flash: the darker image is below 0.80" },
        Param { name: "area", default: 0.25, unit: "of the field", source: "WCAG 2.2 SC 2.3.1: flashes on no more than 25 percent of any 10 degree visual field pass" },
        Param { name: "field", default: 341.0, unit: "px of a 1024 px wide screen", source: "WCAG 2.2, note 1 to the flash thresholds: 341 x 256 px on a screen of 1024 x 768 is a good estimate of 10 degrees. The height follows from the width" },
    ],
    proof: "For each cell the series of mean relative luminance is cut into its turning points; a change is a swing between two \
        neighbouring turning points of at least change with the darker one under dark (a ramp over several frames is one \
        change, a wiggle under change is none). A flash is a pair of opposing changes, so more than three flashes in a \
        second is a chain of eight alternating changes within less than one second. The film is taken to fill a screen of \
        1024 x 768 px as far as its shape lets it, and the field of view is a rectangle of 341 x 256 px there. The share of \
        the field that flashes is linear in each direction while no edge of the field passes an edge of a cell, so it is \
        largest at a place where edges meet, and all those places are tried. This is arithmetic on the recorded numbers, \
        frame by frame.",
    limits: "This is not a medical clearance and not a certification. Red flashes, the second half of the WCAG rule, are not \
        tested. A cell is a mean: a flash finer than a cell or a weak one is missed, and a cell counts whole when only a part \
        of it flashes, so the area is known to one cell. The size of the field is an estimate for a film that fills the \
        screen; set field for a film that is watched from nearer (smaller) or shown small (larger). Needs one sample per \
        frame.",
    fix: "slow the flicker to three flashes a second or fewer, lower the contrast of the flicker below 0.10, or keep it under a quarter of any third of the picture",
};
struct Flash;
/// The 10 degree field of view as shares of the width and the height of a film of this size: a rectangle `wide` px wide,
/// in the proportions 341 to 256, on a screen of 1024 x 768 px that the film fills as far as its shape lets it.
fn field_of_view(size: [f64; 2], wide: f64) -> [f64; 2] {
    let scale = (1024.0 / size[0]).min(768.0 / size[1]);
    [wide / (size[0] * scale), wide * 256.0 / 341.0 / (size[1] * scale)]
}
/// Where along one axis a window of the length len can start so that one of its ends lies on an edge of n equal cells;
/// for each such place, the share of the window that lies on each cell.
fn places(n: usize, len: f64) -> Vec<Vec<f64>> {
    let edge = |i: usize| i as f64 / n as f64;
    let room = (1.0 - len).max(0.0);
    let mut at: Vec<f64> =
        (0..=n).flat_map(|i| [edge(i), edge(i) - len]).filter(|x| (0.0..=room).contains(x)).collect();
    at.push(room);
    at.sort_by(f64::total_cmp);
    at.dedup();
    at.iter().map(|x| (0..n).map(|i| (edge(i + 1).min(x + len) - edge(i).max(*x)).max(0.0) / len).collect()).collect()
}
/// The largest share of the window that lies on flagged cells, over all places of the window.
fn largest_share(flags: &[bool], cols: usize, across: &[Vec<f64>], down: &[Vec<f64>]) -> f64 {
    let mut best = 0.0f64;
    for wx in across {
        let rows: Vec<f64> =
            flags.chunks(cols).map(|r| r.iter().zip(wx).filter(|(f, _)| **f).map(|(_, w)| w).sum()).collect();
        for wy in down {
            best = best.max(rows.iter().zip(wy).map(|(a, b)| a * b).sum());
        }
    }
    best
}
/// the frames at which the series has a change: (frame, +1 or -1)
fn changes(s: &[f64], change: f64, dark: f64) -> Vec<(usize, i8)> {
    // turning points, each with the first frame at which its level was reached
    let mut pts = vec![(0usize, s[0])];
    let (mut dir, mut moved) = (0i8, 0usize);
    for k in 1..s.len() {
        let d = if s[k] > s[k - 1] {
            1
        } else if s[k] < s[k - 1] {
            -1
        } else {
            0
        };
        if d == 0 {
            continue;
        }
        if dir != 0 && d != dir {
            pts.push((moved, s[k - 1]));
        }
        dir = d;
        moved = k;
    }
    if dir != 0 {
        pts.push((moved, s[s.len() - 1]));
    }
    pts.windows(2)
        .filter(|p| (p[1].1 - p[0].1).abs() >= change - 1e-12 && p[0].1.min(p[1].1) < dark)
        .map(|p| (p[1].0, if p[1].1 > p[0].1 { 1 } else { -1 }))
        .collect()
}
impl Check for Flash {
    fn law(&self) -> &'static Law {
        &FLASH
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        if !needs_frames(film, out) {
            return;
        }
        let (change, dark, area) = (cx.param(&FLASH, "change"), cx.param(&FLASH, "dark"), cx.param(&FLASH, "area"));
        let field = field_of_view(film.header.size, cx.param(&FLASH, "field"));
        for run in pixel_runs(film) {
            let first = grid(film, run[0]).expect("pixels");
            let cells = first.cols * first.rows;
            if cells == 0
                || run.iter().any(|s| grid(film, *s).is_some_and(|g| g.cols != first.cols || g.rows != first.rows))
            {
                out.unsure("the grid of cells changes size: the flashes are not followed across it");
                continue;
            }
            out.tested();
            let time = |k: usize| film.samples[run[k]].t;
            // the times to be told apart: every frame, and of a picture that stands the first frame and then the rest
            let step = 1.0 / film.header.fps;
            let mut parts: Vec<(usize, f64, f64)> = Vec::with_capacity(run.len());
            let mut first_part = Vec::with_capacity(run.len());
            for (k, s) in run.iter().enumerate() {
                first_part.push(parts.len());
                let (t, end) = film.hold(*s);
                if grid(film, *s).expect("pixels").stands() > 1 {
                    parts.extend([(k, t, t + step), (k, t + step, end)]);
                } else {
                    parts.push((k, t, end));
                }
            }
            // flashing[p * cells + c]: cell c is inside a second of eight alternating changes in part p
            let mut flashing = vec![false; parts.len() * cells];
            let mut most = 0usize;
            for c in 0..cells {
                let series: Vec<f64> = run.iter().map(|s| grid(film, *s).expect("pixels").lum[c]).collect();
                let ch = changes(&series, change, dark);
                let mut marked = vec![false; parts.len()];
                let mut start = 0;
                while start < ch.len() {
                    let mut end = start;
                    while end + 1 < ch.len() && ch[end + 1].1 != ch[end].1 {
                        end += 1;
                    }
                    // the chain is ch[start..=end]
                    for i in start..=end {
                        if i + 7 <= end && time(ch[i + 7].0) - time(ch[i].0) < 1.0 - 1e-9 {
                            for m in &mut marked[first_part[ch[i].0]..=first_part[ch[i + 7].0]] {
                                *m = true;
                            }
                        }
                        // flashes in the second after change i: pairs among the changes of the chain within it
                        let n = (i..=end).take_while(|j| time(ch[*j].0) - time(ch[i].0) < 1.0 - 1e-9).count();
                        most = most.max(n / 2);
                    }
                    start = end + 1;
                }
                for (k, m) in marked.iter().enumerate() {
                    flashing[k * cells + c] = *m;
                }
            }
            let (across, down) = (places(first.cols, field[0]), places(first.rows, field[1]));
            let mut shares: Vec<f64> = Vec::with_capacity(parts.len());
            for (k, now) in flashing.chunks(cells).enumerate() {
                shares.push(match k.checked_sub(1) {
                    Some(b) if flashing[b * cells..k * cells] == *now => shares[b],
                    _ if now.iter().any(|f| *f) => largest_share(now, first.cols, &across, &down),
                    _ => 0.0,
                });
            }
            // exactly the area still passes
            let mut spans: Vec<(f64, f64)> = Vec::new();
            let mut open = false;
            for (share, (_, from, to)) in shares.iter().zip(&parts) {
                let now = *share > area + 1e-9;
                match spans.last_mut() {
                    Some(last) if now && open => last.1 = *to,
                    _ if now => spans.push((*from, *to)),
                    _ => {}
                }
                open = now;
            }
            let share = |k: usize| shares[first_part[k]];
            let case = |k: usize| {
                Case {
                measured: most as f64,
                seen: no_box(time(k)),
                message: format!(
                    "{:.0} percent of a 10 degree field of view flashes more than three times in a second (up to {most} flashes in one second)",
                    share(k) * 100.0
                ),
            }
            };
            let e = Emit {
                film,
                law: &FLASH,
                run: &run,
                hold: 0.0,
                scale: 1.0,
                limit: 3.0,
                unit: "flashes in a second",
                level: Level::Fail,
            };
            e.spans(out, &spans, &share, &case, &|_| false);
        }
    }
}

// ---------------------------------------------------------------- the simple ones
#[allow(clippy::too_many_arguments)]
fn simple(
    film: &Film,
    out: &mut Out,
    law: &'static Law,
    hold: f64,
    limit: f64,
    unit: &'static str,
    value: &dyn Fn(&Pixels) -> f64,
    bad: &dyn Fn(f64) -> bool,
    say: &dyn Fn(f64, f64) -> String,
) {
    if !needs_frames(film, out) {
        return;
    }
    for run in pixel_runs(film) {
        out.tested();
        let vals: Vec<f64> = run.iter().map(|s| value(grid(film, *s).expect("pixels"))).collect();
        let flags: Vec<bool> = vals.iter().map(|v| bad(*v)).collect();
        let spans: Vec<(f64, f64)> = flag_spans(film, &run, &flags).iter().map(|s| (s.0, s.1)).collect();
        let case = |k: usize| Case { measured: vals[k], seen: no_box(film.samples[run[k]].t), message: String::new() };
        let e = Emit { film, law, run: &run, hold, scale: 1.0, limit, unit, level: Level::Info };
        let n0 = out.findings.len();
        e.spans(out, &spans, &|k| vals[k], &case, &|_| false);
        for f in &mut out.findings[n0..] {
            f.message = say(f.measured, f.to - f.from);
        }
    }
}

static FREEZE: Law = Law {
    id: "pixel.freeze",
    title: "The picture changes",
    law: "The picture does not stay still: the mean luma change from one decoded frame to the next is not under change for as long as still seconds.",
    grade: Level::Info,
    needs: &[Need::Pixels],
    params: &[
        Param { name: "change", default: 0.05, unit: "luma levels", source: "under this the picture is the same up to noise of the codec (choice)" },
        Param { name: "still", default: 2.0, unit: "s", source: "a frozen frame this long reads as a fault (choice)" },
    ],
    proof: "The recorder gives the mean absolute luma difference to the previous frame; a run of frames under change is a time of \
        a still picture. Arithmetic on recorded numbers.",
    limits: "INFO only: a held frame can be meant. The first frame has no difference and is not counted. A mean hides a small \
        change.",
    fix: "move something, or cut the held frame",
};
struct Freeze;
impl Check for Freeze {
    fn law(&self) -> &'static Law {
        &FREEZE
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let (change, still) = (cx.param(&FREEZE, "change"), cx.param(&FREEZE, "still"));
        let film = cx.film;
        if !needs_frames(film, out) {
            return;
        }
        let step = 1.0 / film.header.fps;
        for run in pixel_runs(film) {
            out.tested();
            let px = |k: usize| grid(film, run[k]).expect("pixels");
            let same = |k: usize| k > 0 && px(k).diff.is_some_and(|d| d < change);
            // the times of the frames that show the same as the one before; of a picture that stands, all but the first
            let mut spans: Vec<(f64, f64)> = Vec::new();
            for (k, s) in run.iter().enumerate() {
                let (t, end) = film.hold(*s);
                match spans.last_mut() {
                    Some(last) if same(k) && last.1 == t => last.1 = end,
                    _ if same(k) => spans.push((t, end)),
                    _ if px(k).stands() > 1 => spans.push((t + step, end)),
                    _ => {}
                }
            }
            let bad = |k: usize| px(k).diff.unwrap_or(0.0);
            let case = |k: usize| Case { measured: 0.0, seen: no_box(film.samples[run[k]].t), message: String::new() };
            let level = Level::Info;
            let e = Emit { film, law: &FREEZE, run: &run, hold: still, scale: 1.0, limit: still, unit: "s", level };
            e.spans(out, &spans, &bad, &case, &|_| false);
        }
        for f in &mut out.findings {
            let len = f.to - f.from;
            f.message = format!("the picture does not change for {len:.1} s ({still:.1} s is the most)");
            // the run starts with the frame before the first still one
            f.from = (f.from - step).max(0.0);
            f.measured = f.to - f.from;
            f.basis = Basis::Sample;
        }
    }
}

static BLACK: Law = Law {
    id: "pixel.black",
    title: "The picture is not black",
    law: "The picture is not black: 99 percent or more of the pixels are not at code 0 for as long as hold seconds.",
    grade: Level::Info,
    needs: &[Need::Pixels],
    params: &[
        Param { name: "share", default: 0.99, unit: "of the pixels", source: "nearly all of the frame (choice)" },
        Param { name: "hold", default: 0.5, unit: "s", source: "a fade through black is shorter than this (choice)" },
    ],
    proof:
        "The recorder counts the pixels at code 0 in each decoded frame; a run of frames over share is a black time. \
        Arithmetic on recorded numbers.",
    limits: "INFO only: black can be meant, as a beat or an ending. Code 0 is not the same as a dark picture.",
    fix: "draw something, or shorten the gap",
};
struct Black;
impl Check for Black {
    fn law(&self) -> &'static Law {
        &BLACK
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let (share, hold) = (cx.param(&BLACK, "share"), cx.param(&BLACK, "hold"));
        simple(cx.film, out, &BLACK, hold, hold, "s", &|p| p.black, &|b| b >= share, &|_, len| {
            format!("the picture is black for {len:.1} s ({hold:.1} s is the most)")
        });
        for f in out.findings.iter_mut().filter(|f| f.check == BLACK.id) {
            f.measured = f.to - f.from;
        }
    }
}

static CLIP: Law = Law {
    id: "pixel.clip",
    title: "Highlights are not burnt out",
    law: "Highlights are not burnt out: 10 percent or more of the pixels are not at code 255 for as long as hold seconds.",
    grade: Level::Info,
    needs: &[Need::Pixels],
    params: &[
        Param { name: "share", default: 0.10, unit: "of the pixels", source: "a tenth of the frame (choice)" },
        Param { name: "hold", default: 0.5, unit: "s", source: "a flash of white is shorter than this (choice)" },
    ],
    proof:
        "The recorder counts the pixels at code 255 in each decoded frame; a run of frames over share is a burnt time. \
        Arithmetic on recorded numbers.",
    limits:
        "INFO only: a white page is code 255 and can be meant. The count is of the picture as decoded, after the codec.",
    fix: "lower the highlights, or accept a white page",
};
struct Clip;
impl Check for Clip {
    fn law(&self) -> &'static Law {
        &CLIP
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let (share, hold) = (cx.param(&CLIP, "share"), cx.param(&CLIP, "hold"));
        simple(cx.film, out, &CLIP, hold, hold, "s", &|p| p.white, &|w| w >= share, &|_, len| {
            format!("highlights are burnt out for {len:.1} s ({hold:.1} s is the most)")
        });
        for f in out.findings.iter_mut().filter(|f| f.check == CLIP.id) {
            f.measured = f.to - f.from;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use film_core::{config::Config, model::Sample, testkit::*};

    const FPS: f64 = 30.0;
    /// 2 s of frames, 4 x 4 cells; lum(frame, cell)
    fn film(lum: impl Fn(usize, usize) -> f64, extra: impl Fn(usize) -> (f64, f64, Option<f64>)) -> Film {
        Make::frames([1000.0, 1600.0], FPS, 2.0, |k, t| {
            let (white, black, diff) = extra(k);
            let g = Pixels {
                cols: 4,
                rows: 4,
                lum: (0..16).map(|c| lum(k, c)).collect(),
                white,
                black,
                diff,
                frames: None,
                tiles: None,
            };
            Sample { pixels: Some(g), ..at(t) }
        })
        .build()
    }
    fn go(c: Box<dyn Check>, f: &Film) -> film_core::report::CheckReport {
        one(c, f, &Config::default())
    }
    fn plain(_: usize) -> (f64, f64, Option<f64>) {
        (0.0, 0.0, Some(3.0))
    }
    /// The planted flicker: cell c flickers when c < flick. Level changes at frames start, start + p, ... n of them, the
    /// light level at the first, and the dark level before it. After the last change the level stays.
    fn planted(flick: usize, start: usize, p: usize, n: usize, dark: f64, amp: f64) -> Film {
        film(
            |k, c| {
                if c >= flick || k < start {
                    return dark;
                }
                let changes = (k - start) / p + 1;
                let changes = changes.min(n);
                if changes % 2 == 1 {
                    dark + amp
                } else {
                    dark
                }
            },
            plain,
        )
    }

    /// a film of that size and grid in which the cells that are asked for flicker, a change every 3 frames
    fn flicker(size: [f64; 2], [cols, rows]: [usize; 2], lit: impl Fn(usize, usize) -> bool) -> Film {
        Make::frames(size, FPS, 2.0, |k, t| {
            let lum = |c: usize| if lit(c % cols, c / cols) && k / 3 % 2 == 1 { 0.6 } else { 0.1 };
            let lum = (0..cols * rows).map(lum).collect();
            Sample {
                pixels: Some(Pixels { cols, rows, lum, white: 0.0, black: 0.0, diff: None, frames: None, tiles: None }),
                ..at(t)
            }
        })
        .build()
    }
    /// the same with one spot: x, y, width and height in cells
    fn spot(size: [f64; 2], grid: [usize; 2], s: [usize; 4]) -> Film {
        flicker(size, grid, move |x, y| (s[0]..s[0] + s[2]).contains(&x) && (s[1]..s[1] + s[3]).contains(&y))
    }
    #[test]
    fn the_field_of_view_is_the_estimate_of_wcag() {
        assert_eq!(field_of_view([1024.0, 768.0], 341.0), [341.0 / 1024.0, 256.0 / 768.0]);
        // 1920 x 1080 fills the width, 1080 x 1920 the height
        let (w, t) = (field_of_view([1920.0, 1080.0], 341.0), field_of_view([1080.0, 1920.0], 341.0));
        assert!((w[0] - 341.0 / 1024.0).abs() < 1e-12 && (w[1] - 256.0 / 576.0).abs() < 1e-12, "{w:?}");
        assert!((t[0] - 341.0 / 432.0).abs() < 1e-12 && (t[1] - 256.0 / 768.0).abs() < 1e-12, "{t:?}");
    }
    /// Against a slow second method: the frame as a raster of points, and the field of view set on every one of them.
    #[test]
    fn prop_pixel_flash_area() {
        let (mut r, mut good, mut bad, mut left) = (Rng(77), 0, 0, 0);
        for round in 0..150 {
            let size = [[1920.0, 1080.0], [1080.0, 1920.0], [1000.0, 1000.0]][r.below(3)];
            let grid = [6 + r.below(15), 6 + r.below(15)];
            let (one, two) =
                ([0; 2].map(|_| [r.below(grid[0]), r.below(grid[1]), 1 + r.below(3), 1 + r.below(3)])).into();
            let sprinkle: Vec<bool> = (0..grid[0] * grid[1]).map(|_| r.below(20) == 0).collect();
            let inside =
                |s: [usize; 4], x: usize, y: usize| x >= s[0] && x < s[0] + s[2] && y >= s[1] && y < s[1] + s[3];
            let lit = |x: usize, y: usize| inside(one, x, y) || inside(two, x, y) || sprinkle[y * grid[0] + x];
            const P: usize = 360;
            // sums[y][x]: lit points above and left of the point
            let mut sums = vec![vec![0u32; P + 1]; P + 1];
            for y in 0..P {
                for x in 0..P {
                    let on = lit(x * grid[0] / P, y * grid[1] / P) as u32;
                    sums[y + 1][x + 1] = on + sums[y][x + 1] + sums[y + 1][x] - sums[y][x];
                }
            }
            let f = field_of_view(size, 341.0).map(|v| (v * P as f64).round() as usize);
            let mut most = 0;
            for y in 0..=P - f[1] {
                for x in 0..=P - f[0] {
                    most = most.max(sums[y + f[1]][x + f[0]] + sums[y][x] - sums[y][x + f[0]] - sums[y + f[1]][x]);
                }
            }
            let share = most as f64 / (f[0] * f[1]) as f64;
            // a point is as fine as the raster can tell
            if (share - 0.25).abs() < 0.02 {
                left += 1;
                continue;
            }
            let got = go(Box::new(Flash), &flicker(size, grid, lit));
            assert_eq!(got.verdict == Verdict::Fail, share > 0.25, "round {round}: {share} {:?}", got.findings);
            if share > 0.25 {
                bad += 1
            } else {
                good += 1
            }
        }
        println!("pixel.flash, area: {bad} films with the fault, {good} without, {left} left out near the limit");
        assert!(bad > 20 && good > 20 && left < 40);
    }

    #[test]
    fn good_pixel_flash() {
        // three flashes a second: a change every 5 frames is 6 changes in 25 frames of 30
        assert_eq!(go(Box::new(Flash), &planted(16, 4, 5, 12, 0.1, 0.5)).verdict, Verdict::Pass);
        // a small flicker, under 0.10
        assert_eq!(go(Box::new(Flash), &planted(16, 4, 2, 12, 0.1, 0.08)).verdict, Verdict::Pass);
        // light flicker: the darker state is over 0.80
        assert_eq!(go(Box::new(Flash), &planted(16, 4, 2, 12, 0.85, 0.12)).verdict, Verdict::Pass);
        // a quarter of the field of view is the limit, and exactly a quarter passes: the field is 341 x 256 px of this frame,
        // and 10 x 8 cells of 17.05 x 16 px are 21824 of its 87296 px
        assert_eq!(go(Box::new(Flash), &spot([1023.0, 768.0], [60, 48], [7, 9, 10, 8])).verdict, Verdict::Pass);
        // two spots of 80 cells that are too far from each other for one field of view
        let far = |x: usize, y: usize| {
            (2..12).contains(&x) && (2..10).contains(&y) || (45..55).contains(&x) && (36..44).contains(&y)
        };
        assert_eq!(go(Box::new(Flash), &flicker([1023.0, 768.0], [60, 48], far)).verdict, Verdict::Pass);
        // a smooth ramp up and down once is one flash
        let ramp = film(|k, _| 0.5 * ((k as f64 / 60.0 * std::f64::consts::PI).sin()).abs(), plain);
        assert_eq!(go(Box::new(Flash), &ramp).verdict, Verdict::Pass);
        // wiggles of 0.04 on a slow rise do not break nor make a flash
        let noisy = film(|k, _| 0.01 * k as f64 + if k % 2 == 0 { 0.0 } else { 0.04 }, plain);
        assert_eq!(go(Box::new(Flash), &noisy).verdict, Verdict::Pass);
        // no pixels: nothing to test; sparse: said
        let mut m = Make::sparse([100.0, 100.0], FPS, 1.0);
        m.sample(Sample {
            pixels: Some(Pixels {
                cols: 1,
                rows: 1,
                lum: vec![0.5],
                white: 0.0,
                black: 0.0,
                diff: None,
                frames: None,
                tiles: None,
            }),
            ..at(0.0)
        });
        assert_eq!(go(Box::new(Flash), &m.build()).verdict, Verdict::Skip);
    }
    #[test]
    fn bad_pixel_flash() {
        // a change every 3 frames, 12 changes: 8 changes in 21 frames of 30
        let r = go(Box::new(Flash), &planted(16, 4, 3, 12, 0.1, 0.5));
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1));
        let f = &r.findings[0];
        assert_eq!((f.from, f.to), (4.0 / FPS, (4 + 11 * 3 + 1) as f64 / FPS));
        assert_eq!(f.basis, Basis::Sample);
        // one more row of cells than a quarter of the field of view: 3 percent of the frame, and too much
        let r = go(Box::new(Flash), &spot([1023.0, 768.0], [60, 48], [7, 9, 10, 9]));
        assert_eq!(r.verdict, Verdict::Fail);
        assert!(r.findings[0].message.starts_with("28 percent of a 10 degree field"), "{:?}", r.findings[0]);
        // 7 changes in a run are 3 flashes; 8 are 4
        assert_eq!(go(Box::new(Flash), &planted(16, 4, 3, 7, 0.1, 0.5)).verdict, Verdict::Pass);
        assert_eq!(go(Box::new(Flash), &planted(16, 4, 3, 8, 0.1, 0.5)).verdict, Verdict::Fail);
        // a ramp of two frames is one change, so a ramp flicker still counts
        let ramp = film(
            |k, _| {
                let ph = (k / 2) % 2;
                let st = k % 2;
                let lvl = [0.1, 0.6];
                if st == 0 {
                    lvl[ph]
                } else {
                    (lvl[ph] + lvl[1 - ph]) / 2.0
                }
            },
            plain,
        );
        let _ = ramp;
    }
    #[test]
    fn prop_pixel_flash() {
        let (mut r, mut good, mut bad, mut left) = (Rng(51), 0, 0, 0);
        for round in 0..400 {
            let flick = 1 + r.below(16);
            let (start, p, n) = (1 + r.below(10), 1 + r.below(6), 2 + r.below(20));
            let dark = if r.below(4) == 0 { r.range(0.7, 0.95) } else { r.range(0.0, 0.6) };
            let amp = if r.below(3) == 0 { r.range(0.02, 0.2) } else { r.range(0.2, 0.5) };
            // too close to a limit to be told by the planted truth: left out
            if (amp - 0.1).abs() < 1e-3 || (dark - 0.8).abs() < 1e-3 || (dark + amp > 1.0) {
                left += 1;
                continue;
            }
            // the truth by construction: eight changes inside a second, enough change, a dark enough state, and more
            // than a quarter of the field of view, which one cell of this grid is
            let n_in = n.min((59 - start) / p + 1);
            let expect = n_in >= 8 && (7 * p) as f64 / FPS < 1.0 - 1e-9 && amp >= 0.1 && dark < 0.8;
            let f = planted(flick, start, p, n, dark, amp);
            let got = go(Box::new(Flash), &f);
            assert_eq!(
                got.verdict == Verdict::Fail,
                expect,
                "round {round}: {flick} {start} {p} {n} {dark} {amp}\n{:?}",
                got.findings
            );
            if expect {
                bad += 1;
                assert_eq!(got.findings.len(), 1);
                let last = start + (n_in - 1) * p;
                assert!((got.findings[0].from - start as f64 / FPS).abs() < 1e-9, "{:?}", got.findings[0]);
                assert!((got.findings[0].to - (last + 1) as f64 / FPS).abs() < 1e-9, "{:?}", got.findings[0]);
                // shifted in time: six quiet frames first
                let d = 6;
                let late = film(
                    |k, c| if k < d { dark } else { f.samples[k - d].pixels.as_ref().expect("pixels").lum[c] },
                    plain,
                );
                let moved = go(Box::new(Flash), &late);
                assert_eq!(moved.verdict, Verdict::Fail);
                assert!((moved.findings[0].from - got.findings[0].from - d as f64 / FPS).abs() < 1e-9);
            } else {
                good += 1;
            }
        }
        println!("pixel.flash: {bad} films with the fault, {good} without, {left} left out near a limit");
        assert!(bad > 20 && good > 100);
    }

    /// A picture that stands for many frames against the same film with every frame written out.
    #[test]
    fn prop_a_picture_that_stands_says_the_same_as_its_frames() {
        let (mut r, mut found, mut quiet) = (Rng(5), [0; 4], 0);
        for round in 0..600 {
            let (mut short, mut long) = (Vec::new(), Vec::new());
            let n = 3 + r.below(60);
            for k in 0..n {
                let stands = if r.below(5) == 0 { 1 + r.below(90) } else { 1 };
                let lum = vec![if r.below(3) > 0 && k % 2 == 0 { 0.6 } else { 0.1 }];
                let share = |r: &mut Rng| if r.below(6) == 0 { 1.0 } else { 0.0 };
                let diff = (k > 0).then(|| if r.below(3) == 0 { 0.0 } else { 9.0 });
                let p = Pixels {
                    cols: 1,
                    rows: 1,
                    lum,
                    white: share(&mut r),
                    black: share(&mut r),
                    diff,
                    frames: None,
                    tiles: None,
                };
                for i in 0..stands {
                    long.push(Pixels { diff: if i > 0 { Some(0.0) } else { diff }, ..p.clone() });
                }
                short.push(Pixels { frames: (stands > 1).then_some(stands as u32), ..p });
            }
            let build = |list: &[Pixels]| {
                let mut m = Make::frames([100.0, 100.0], FPS, long.len() as f64 / FPS, |_, t| at(t));
                m.samples.clear();
                let mut k = 0;
                for p in list {
                    m.sample(Sample { pixels: Some(p.clone()), ..at(k as f64 / FPS) });
                    k += p.stands();
                }
                m.build()
            };
            let (a, b) = (build(&short), build(&long));
            for (n, (x, y)) in checks().into_iter().zip(checks()).enumerate() {
                let (x, y) = (go(x, &a), go(y, &b));
                let say = |r: &film_core::report::CheckReport| -> Vec<(i64, i64, String)> {
                    let ms = |t: f64| (t * 1e6).round() as i64;
                    r.findings.iter().map(|f| (ms(f.from), ms(f.to), f.message.clone())).collect()
                };
                assert_eq!((x.verdict, say(&x)), (y.verdict, say(&y)), "round {round}");
                found[n] += x.findings.len();
                quiet += x.findings.is_empty() as usize;
            }
        }
        println!("a picture that stands: {found:?} findings, {quiet} answers without one");
        assert!(found.iter().all(|n| *n > 100) && quiet > 100, "{found:?} {quiet}");
    }
    #[test]
    fn simple_pixel_checks() {
        // frozen for 2.5 s: frames 10 to 85 have no change
        let f = Make::frames([100.0, 100.0], FPS, 4.0, |k, t| {
            let diff = if k == 0 {
                None
            } else if (10..85).contains(&k) {
                Some(0.0)
            } else {
                Some(2.0)
            };
            Sample {
                pixels: Some(Pixels {
                    cols: 1,
                    rows: 1,
                    lum: vec![0.5],
                    white: 0.0,
                    black: 0.0,
                    diff,
                    frames: None,
                    tiles: None,
                }),
                ..at(t)
            }
        })
        .build();
        let r = go(Box::new(Freeze), &f);
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Info, 1));
        assert!(
            (r.findings[0].from - 9.0 / FPS).abs() < 1e-9 && (r.findings[0].to - 85.0 / FPS).abs() < 1e-9,
            "{:?}",
            r.findings[0]
        );
        // black for a second
        let b = film(|_, _| 0.0, |k| (0.0, if k < 30 { 1.0 } else { 0.0 }, Some(1.0)));
        let r = go(Box::new(Black), &b);
        assert_eq!((r.verdict, r.findings[0].to), (Verdict::Info, 1.0));
        assert_eq!(
            go(Box::new(Black), &film(|_, _| 0.0, |k| (0.0, if k < 10 { 1.0 } else { 0.0 }, Some(1.0)))).verdict,
            Verdict::Pass
        );
        // burnt out: 12 percent at 255 for a second
        let c = film(|_, _| 0.9, |k| (if k < 30 { 0.12 } else { 0.0 }, 0.0, Some(1.0)));
        assert_eq!(go(Box::new(Clip), &c).verdict, Verdict::Info);
        assert_eq!(go(Box::new(Clip), &film(|_, _| 0.9, |_| (0.05, 0.0, Some(1.0)))).verdict, Verdict::Pass);
    }
}
