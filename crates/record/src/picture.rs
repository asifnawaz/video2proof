//! The numbers of a decoded picture, straight from the planes that the decoder makes (8-bit 4:2:0): no conversion to rgb, one
//! table for each pair of colour codes, and a cell that did not change keeps its numbers.
use crate::video::{grid_of, lin_table, luma8};
use film_core::model::{Pixels, Tiles};

/// Which rgb a Y, U, V code stands for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Matrix {
    Bt601,
    Bt709,
}
/// The 8-bit rgb of one code. full: the codes run from 0 to 255 and not from 16 to 235.
pub fn rgb(m: Matrix, full: bool, [y, u, v]: [u8; 3]) -> [u8; 3] {
    let (kr, kb) = match m {
        Matrix::Bt601 => (0.299, 0.114),
        Matrix::Bt709 => (0.2126, 0.0722),
    };
    let (low, luma, chroma) = if full { (0.0, 255.0, 255.0) } else { (16.0, 219.0, 224.0) };
    let y = (y as f64 - low) * 255.0 / luma;
    let [b, r] = [u, v].map(|c| (c as f64 - 128.0) * 255.0 / chroma);
    let (r, b) = (y + 2.0 * (1.0 - kr) * r, y + 2.0 * (1.0 - kb) * b);
    let g = (y - kr * r - kb * b) / (1.0 - kr - kb);
    // to the nearest: as u8 cuts the rest off, and keeps to 0 and 255
    [r, g, b].map(|c| (c + 0.5) as u8)
}

/// Relative luminance in steps of 1 / SCALE, and the 8-bit luma in the low byte.
type Code = u32;
const SCALE: f64 = ((1u32 << 24) - 1) as f64;

/// For each pair of colour codes that was met: the luminance and the luma of the 256 Y codes.
pub struct Codes {
    matrix: Matrix,
    full: bool,
    lin: [f64; 256],
    /// place of the pair u, v in rows, from 1; 0: not met yet
    at: Vec<u32>,
    rows: Vec<[Code; 256]>,
}
impl Codes {
    pub fn new(matrix: Matrix, full: bool) -> Codes {
        Codes { matrix, full, lin: lin_table(), at: vec![0; 1 << 16], rows: Vec::new() }
    }
    #[inline]
    fn row(&mut self, u: u8, v: u8) -> u32 {
        let k = (u as usize) << 8 | v as usize;
        if self.at[k] == 0 {
            self.fill(k, u, v);
        }
        self.at[k] - 1
    }
    #[cold]
    fn fill(&mut self, k: usize, u: u8, v: u8) {
        self.rows.push(std::array::from_fn(|y| {
            let [r, g, b] = rgb(self.matrix, self.full, [y as u8, u, v]);
            let l = 0.2126 * self.lin[r as usize] + 0.7152 * self.lin[g as usize] + 0.0722 * self.lin[b as usize];
            ((l.clamp(0.0, 1.0) * SCALE + 0.5) as Code) << 8 | luma8(r, g, b) as Code
        }));
        self.at[k] = self.rows.len() as u32;
    }
}

/// The edges of n cells along len pixels: pixel x is in cell x * n / len.
fn edges(n: usize, len: usize) -> Vec<usize> {
    (0..=n).map(|c| (c * len).div_ceil(n)).collect()
}
/// Tiles over the width of a picture.
pub const TILE_COLS: usize = 30;
/// The mean luma of each tile, in tenths of a level, to the nearest: whole numbers all the way.
pub fn tiles(luma: &[u8], w: usize, h: usize) -> Tiles {
    let (cols, rows) = grid_of(TILE_COLS, w, h);
    let (xs, ys) = (edges(cols, w), edges(rows, h));
    let mut out = Vec::with_capacity(cols * rows);
    let mut sums = vec![0u64; cols];
    for y in ys.windows(2) {
        sums.fill(0);
        for line in luma[y[0] * w..y[1] * w].chunks_exact(w) {
            for (s, x) in sums.iter_mut().zip(xs.windows(2)) {
                *s += line[x[0]..x[1]].iter().map(|l| *l as u32).sum::<u32>() as u64;
            }
        }
        let area = |x: &[usize]| ((y[1] - y[0]) * (x[1] - x[0])) as u64;
        out.extend(sums.iter().zip(xs.windows(2)).map(|(s, x)| ((s * 10 + area(x) / 2) / area(x)) as u16));
    }
    Tiles { cols, rows, luma: out }
}

/// Where the planes and the cells lie.
pub struct Plan {
    pub w: usize,
    pub h: usize,
    pub cols: usize,
    pub rows: usize,
    xs: Vec<usize>,
    ys: Vec<usize>,
}
impl Plan {
    pub fn new(w: usize, h: usize, cols: usize, rows: usize) -> Plan {
        Plan { w, h, cols, rows, xs: edges(cols, w), ys: edges(rows, h) }
    }
    /// width of a row of colour codes
    fn half(&self) -> usize {
        self.w.div_ceil(2)
    }
    /// bytes of one picture: the Y plane, then U, then V
    pub fn bytes(&self) -> usize {
        self.w * self.h + 2 * self.half() * self.h.div_ceil(2)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Sum {
    lum: u64,
    white: u32,
    black: u32,
}
impl std::ops::AddAssign for Sum {
    fn add_assign(&mut self, o: Sum) {
        (self.lum, self.white, self.black) = (self.lum + o.lum, self.white + o.white, self.black + o.black);
    }
}
/// The picture that was measured last. A new one is measured against it and takes its place, and what did not change is
/// neither worked out nor written again.
#[derive(Debug, Clone, Default)]
pub struct Screen {
    planes: Vec<u8>,
    luma: Vec<u8>,
    /// for each row of pixels, what each cell has of it
    lines: Vec<Sum>,
}
impl Screen {
    pub fn luma(&self) -> &[u8] {
        &self.luma
    }
    /// Shows new planes and measures them. Gives the old ones back, for their memory. The picture is cut into one band for
    /// each set of codes, and each band is measured by a thread of its own: all sums are whole numbers, so the number of
    /// bands changes nothing.
    pub fn show(&mut self, planes: Vec<u8>, plan: &Plan, codes: &mut [Codes]) -> (Pixels, Vec<u8>) {
        let (w, n) = (plan.w, plan.cols);
        let old = std::mem::replace(&mut self.planes, planes);
        let first = old.is_empty();
        self.luma.resize(w * plan.h, 0);
        self.lines.resize(n * plan.h, Sum::default());
        let bands = codes.len().min(plan.rows);
        let (mut cells, mut diff) = (Vec::with_capacity(n * plan.rows), 0);
        let (planes, mut luma, mut lines) = (&self.planes[..], &mut self.luma[..], &mut self.lines[..]);
        let was = (!first).then_some(&old[..]);
        std::thread::scope(|s| {
            let mut work = Vec::with_capacity(bands);
            for (k, codes) in codes.iter_mut().enumerate().take(bands) {
                let r = k * plan.rows / bands..(k + 1) * plan.rows / bands;
                let len = plan.ys[r.end] - plan.ys[r.start];
                let (own, rest) = luma.split_at_mut(len * w);
                let (sums, others) = lines.split_at_mut(len * n);
                (luma, lines) = (rest, others);
                let job = move || band(plan, r, planes, was, own, sums, codes);
                work.push(if k + 1 == bands { Err(job()) } else { Ok(s.spawn(job)) });
            }
            for w in work {
                let (c, d) = match w {
                    Ok(h) => h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)),
                    Err(done) => done,
                };
                cells.extend(c);
                diff += d;
            }
        });
        let all = (w * plan.h) as f64;
        let area = |k: usize| {
            let (r, c) = (k / n, k % n);
            (plan.ys[r + 1] - plan.ys[r]) * (plan.xs[c + 1] - plan.xs[c])
        };
        let lum = |(k, s): (usize, &Sum)| if area(k) == 0 { 0.0 } else { s.lum as f64 / SCALE / area(k) as f64 };
        let share = |f: fn(&Sum) -> u32| cells.iter().map(|s| f(s) as u64).sum::<u64>() as f64 / all;
        let px = Pixels {
            cols: n,
            rows: plan.rows,
            lum: cells.iter().enumerate().map(lum).collect(),
            white: share(|s| s.white),
            black: share(|s| s.black),
            diff: (!first).then_some(diff as f64 / all),
            frames: None,
            tiles: Some(tiles(&self.luma, w, plan.h)),
        };
        (px, old)
    }
}

/// Some rows of cells. luma and lines are those of the band only, as the picture before left them. Gives the cells and the
/// sum of all changes of luma.
fn band(
    plan: &Plan,
    band: std::ops::Range<usize>,
    planes: &[u8],
    was: Option<&[u8]>,
    luma: &mut [u8],
    lines: &mut [Sum],
    codes: &mut Codes,
) -> (Vec<Sum>, u64) {
    let (w, h, half, n) = (plan.w, plan.h, plan.half(), plan.cols);
    let split = |p| {
        let (y, colour) = <[u8]>::split_at(p, w * h);
        let (u, v) = colour.split_at(half * h.div_ceil(2));
        (y, u, v)
    };
    let (y_plane, u_plane, v_plane) = split(planes);
    let old = was.map(split);
    let top = plan.ys[band.start];
    let (mut cells, mut diff) = (vec![Sum::default(); n * band.len()], 0u64);
    let (mut rows, mut line, mut now) = (vec![0u32; half], vec![0 as Code; w], vec![0u8; w]);
    // for each cell of a row: is its colour as before
    let mut still = vec![false; n];
    for r in band.clone() {
        for y in plan.ys[r]..plan.ys[r + 1] {
            let (at, at_half) = (y * w, y / 2 * half);
            for c in 0..n {
                let (x0, x1) = (plan.xs[c], plan.xs[c + 1]);
                let (c0, c1) = (x0 / 2, x1.div_ceil(2));
                let (us, vs) = (&u_plane[at_half..][c0..c1], &v_plane[at_half..][c0..c1]);
                let from = &y_plane[at..][x0..x1];
                // two rows of pixels share a row of colours
                if y == top || y % 2 == 0 {
                    still[c] = old.is_some_and(|(_, u, v)| us == &u[at_half..][c0..c1] && vs == &v[at_half..][c0..c1]);
                }
                let sum = &mut lines[(y - top) * n + c];
                if !(still[c] && old.is_some_and(|(ys, ..)| from == &ys[at..][x0..x1])) {
                    let rows = &mut rows[..c1 - c0];
                    for ((to, u), v) in rows.iter_mut().zip(us).zip(vs) {
                        *to = codes.row(*u, *v);
                    }
                    let (line, now) = (&mut line[..x1 - x0], &mut now[..x1 - x0]);
                    look_up(&codes.rows, rows, x0 % 2, from, line);
                    now.iter_mut().zip(&*line).for_each(|(l, e)| *l = *e as u8);
                    let shown = &mut luma[at - top * w..][x0..x1];
                    if old.is_some() {
                        diff += change(now, shown);
                    }
                    shown.copy_from_slice(now);
                    let lum = line.chunks(255).map(|e| e.iter().map(|e| *e >> 8).sum::<u32>() as u64).sum();
                    *sum = Sum { lum, white: count(now, 255), black: count(now, 0) };
                }
                cells[(r - band.start) * n + c] += *sum;
            }
        }
    }
    (cells, diff)
}
// Short runs whose sum fits a small number: that way the compiler takes 16 pixels at a time.
fn count(luma: &[u8], code: u8) -> u32 {
    luma.chunks(255).map(|l| l.iter().map(|l| (*l == code) as u8).sum::<u8>() as u32).sum()
}
fn change(a: &[u8], b: &[u8]) -> u64 {
    let few = |(a, b): (&[u8], &[u8])| a.iter().zip(b).map(|(a, b)| (*a.max(b) - *a.min(b)) as u16).sum::<u16>() as u64;
    a.chunks(256).zip(b.chunks(256)).map(few).sum()
}
/// The codes of a row of pixels. rows: the place of the table for each two of them; odd: 1 when the first pixel is the second
/// of its two.
#[inline]
fn look_up(tables: &[[Code; 256]], rows: &[u32], odd: usize, from: &[u8], to: &mut [Code]) {
    let head = odd.min(from.len());
    if head == 1 {
        to[0] = tables[rows[0] as usize][from[0] as usize];
    }
    let (from, to, rows) = (&from[head..], &mut to[head..], &rows[head..]);
    // one colour all along, as in most drawn pictures
    if rows.first().is_some_and(|r| rows.iter().all(|x| x == r)) {
        let table = &tables[rows[0] as usize];
        to.iter_mut().zip(from).for_each(|(e, y)| *e = table[*y as usize]);
        return;
    }
    let (pairs, places) = (from.chunks_exact(2), to.chunks_exact_mut(2));
    if let [last] = pairs.remainder() {
        to_last(tables, rows, *last, from.len() / 2, places.into_remainder());
        return look_up(tables, rows, 0, &from[..from.len() - 1], &mut to[..from.len() - 1]);
    }
    for ((y, e), r) in pairs.zip(places).zip(rows) {
        let table = &tables[*r as usize];
        e[0] = table[y[0] as usize];
        e[1] = table[y[1] as usize];
    }
}
fn to_last(tables: &[[Code; 256]], rows: &[u32], y: u8, k: usize, to: &mut [Code]) {
    if let Some(e) = to.first_mut() {
        *e = tables[rows[k] as usize][y as usize];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use film_core::testkit::Rng;

    #[test]
    fn the_colours_are_those_of_the_two_standards() {
        for m in [Matrix::Bt601, Matrix::Bt709] {
            assert_eq!(rgb(m, false, [16, 128, 128]), [0, 0, 0]);
            assert_eq!(rgb(m, false, [235, 128, 128]), [255, 255, 255]);
            assert_eq!(rgb(m, true, [0, 128, 128]), [0, 0, 0]);
            assert_eq!(rgb(m, true, [77, 128, 128]), [77, 77, 77]);
            assert_eq!(rgb(m, false, [255, 128, 128]), [255, 255, 255], "over white");
        }
        // red, green and blue at full as the standards give their codes, to one step of rounding
        let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2);
        assert!(near(rgb(Matrix::Bt601, false, [81, 90, 240]), [255, 0, 0]));
        assert!(near(rgb(Matrix::Bt601, false, [145, 54, 34]), [0, 255, 0]));
        assert!(near(rgb(Matrix::Bt601, false, [41, 240, 110]), [0, 0, 255]));
        assert!(near(rgb(Matrix::Bt709, false, [63, 102, 240]), [255, 0, 0]));
        assert!(near(rgb(Matrix::Bt709, false, [173, 42, 26]), [0, 255, 0]));
        assert!(near(rgb(Matrix::Bt709, false, [32, 240, 118]), [0, 0, 255]));
    }

    /// Films of random pictures, of which parts stay as they were, against every pixel worked out by itself.
    #[test]
    fn prop_the_planes_give_what_every_pixel_by_itself_gives() {
        let (mut r, lin, mut still) = (Rng(12), lin_table(), 0);
        for round in 0..150 {
            let (w, h) = (1 + r.below(90), 1 + r.below(70));
            let (cols, rows) = crate::video::grid_for(w, h);
            let plan = Plan::new(w, h, cols, rows);
            let (m, full) = ([Matrix::Bt601, Matrix::Bt709][r.below(2)], r.below(2) == 0);
            // one screen for each number of bands
            let mut screens: Vec<(Screen, Vec<Codes>)> = [1, 2, 3, 9]
                .map(|n| (Screen::default(), (0..n).map(|_| Codes::new(m, full)).collect::<Vec<_>>()))
                .into();
            let half = w.div_ceil(2);
            let mut planes: Vec<u8> = (0..plan.bytes()).map(|_| r.below(256) as u8).collect();
            let mut was: Option<Vec<u8>> = None;
            for frame in 0..5 {
                if frame > 0 {
                    // a part of one plane, a single code, or nothing
                    let n = [planes.len(), 40, 1, 0][r.below(4)].min(planes.len());
                    let from = r.below(planes.len() - n + 1);
                    let flat = r.below(3) == 0;
                    let one = [0, 255, 16, 235, 128][r.below(5)];
                    planes[from..from + n].iter_mut().for_each(|p| *p = if flat { one } else { r.below(256) as u8 });
                    still += (n == 0) as usize;
                }
                let (mut sums, mut count) = (vec![0.0; cols * rows], vec![0.0; cols * rows]);
                let (mut white, mut black, mut diff, mut luma) = (0, 0, 0, vec![]);
                for y in 0..h {
                    for x in 0..w {
                        let c = w * h + y / 2 * half + x / 2;
                        let code = [planes[y * w + x], planes[c], planes[c + half * h.div_ceil(2)]];
                        let [a, b, c] = rgb(m, full, code);
                        let l = luma8(a, b, c);
                        let cell = y * rows / h * cols + x * cols / w;
                        sums[cell] += 0.2126 * lin[a as usize] + 0.7152 * lin[b as usize] + 0.0722 * lin[c as usize];
                        count[cell] += 1.0;
                        (white, black) = (white + (l == 255) as usize, black + (l == 0) as usize);
                        diff += was.as_ref().map_or(0, |p| p[luma.len()].abs_diff(l) as usize);
                        luma.push(l);
                    }
                }
                let share = |n: usize| n as f64 / (w * h) as f64;
                let (tc, tr) = (w.min(30), ((w.min(30) * h) as f64 / w as f64).round().max(1.0) as usize);
                let mut own = vec![(0.0, 0.0); tc * tr];
                for (k, l) in luma.iter().enumerate() {
                    let t = &mut own[k / w * tr / h * tc + k % w * tc / w];
                    *t = (t.0 + *l as f64, t.1 + 1.0);
                }
                let own: Vec<u16> = own.iter().map(|(s, n)| (s * 10.0 / n + 1e-9).round() as u16).collect();
                let mut first: Option<Pixels> = None;
                for (screen, codes) in &mut screens {
                    let (px, _) = screen.show(planes.clone(), &plan, codes);
                    assert_eq!(screen.luma(), luma, "round {round}");
                    assert_eq!((px.white, px.black), (share(white), share(black)), "round {round}");
                    let t = px.tiles.as_ref().expect("tiles");
                    assert_eq!((t.cols, t.rows, &t.luma), (tc, tr, &own), "round {round}: {w} x {h}");
                    assert_eq!(px.diff, was.as_ref().map(|_| share(diff)), "round {round}");
                    for ((l, s), n) in px.lum.iter().zip(&sums).zip(&count) {
                        assert!((l - s / f64::max(*n, 1.0)).abs() < 1e-7, "round {round}: {l} {s} {n}");
                    }
                    assert!(first.is_none_or(|f| f == px), "round {round}: the number of bands");
                    first = Some(px);
                }
                was = Some(luma);
            }
        }
        assert!(still > 50);
    }
}
