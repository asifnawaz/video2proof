//! How much of a subject is seen past other things, as a proven range. view.hidden stands on it, and depth.fight uses
//! its faces.
//!
//! The frame around the subject is split into cells, and a cell that is not settled is split again. A cell is settled
//! by two facts. (1) The drawn surface of a mesh covers a part of the screen whose rim consists of border edges:
//! edges that have drawn triangles on one side only. So a cell that no border edge crosses is covered wholly or not at
//! all, and its middle decides. The faces that look one way, and those that look the other way, are such surfaces of their
//! own, so the front of a box is known apart from its back. (2) Depth after projection is linear on the screen for each triangle, so its range in a
//! cell follows from the middle and the slope. Every other cell counts for both ends of the range.
use crate::geom::{area, Eye};
use film_core::{
    math::cross,
    model::{ClipZ, V3},
};
use std::collections::HashMap;

/// Is an edge a border of the drawn surface, and of its faces that look the same way?
#[derive(Debug, Clone, Copy)]
struct Rim {
    all: bool,
    way: bool,
}

/// A convex piece of a triangle on the screen. Its corners and edges stand in the lists of its shape.
#[derive(Debug, Clone, Copy)]
struct Piece {
    from: u32,
    n: u32,
    /// nearness = a x + b y + c. It is the depth after projection, with the sign that makes nearer things larger.
    /// Not a number for a face that is seen almost from its side
    plane: [f64; 3],
    /// its turn on the screen
    way: bool,
    rect: [f64; 4], // x0 y0 x1 y1
    near: (f64, f64),
    /// has it an edge that is a border of something?
    rim: bool,
}
/// A line a x + b y + c, 0 or more on the inside, with a normal of length 1, and what the edge along it is a border of.
type Side = ([f64; 3], Rim);
#[derive(Debug, Clone, Copy)]
pub struct Face<'a> {
    piece: &'a Piece,
    /// pixels, y down, and nearness
    pub pts: &'a [[f64; 3]],
    sides: &'a [Side],
}
impl<'a> Face<'a> {
    pub fn plane(&self) -> &'a [f64; 3] {
        &self.piece.plane
    }
    pub fn rect(&self) -> &'a [f64; 4] {
        &self.piece.rect
    }
    pub fn at(&self, x: f64, y: f64) -> f64 {
        self.piece.plane[0] * x + self.piece.plane[1] * y + self.piece.plane[2]
    }
    /// smallest and largest nearness of its points
    pub fn range(&self) -> (f64, f64) {
        self.piece.near
    }
    /// its edges as a x + b y + c, 0 or more on the inside
    pub fn lines(&self) -> impl Iterator<Item = &'a [f64; 3]> {
        self.sides.iter().map(|e| &e.0)
    }
    /// What the edges in a cell are borders of.
    fn border_in(&self, c: &Cell) -> Rim {
        let mut rim = Rim { all: false, way: false };
        if !self.piece.rim {
            return rim;
        }
        for (k, (e, border)) in self.sides.iter().enumerate() {
            // a border of all is one of its own side too
            if !border.way || (rim.all || !border.all) && rim.way {
                continue;
            }
            let (p, q) = (self.pts[k], self.pts[if k + 1 < self.pts.len() { k + 1 } else { 0 }]);
            let here = c.most(e) >= -SLACK
                && c.most(&[-e[0], -e[1], -e[2]]) >= -SLACK
                && p[0].min(q[0]) <= c.x + c.w + SLACK
                && p[0].max(q[0]) >= c.x - SLACK
                && p[1].min(q[1]) <= c.y + c.h + SLACK
                && p[1].max(q[1]) >= c.y - SLACK;
            if here {
                rim = Rim { all: rim.all || border.all, way: true };
            }
        }
        rim
    }
    pub fn holds(&self, x: f64, y: f64) -> bool {
        self.sides.iter().all(|(e, _)| e[0] * x + e[1] * y + e[2] >= -SLACK)
    }
    /// range of nearness in a cell
    fn depths(&self, c: &Cell) -> (f64, f64) {
        let mid = self.at(c.x + c.w / 2.0, c.y + c.h / 2.0);
        let (plane, near) = (self.piece.plane, self.piece.near);
        let r = (plane[0].abs() * c.w + plane[1].abs() * c.h) / 2.0;
        let (lo, hi) = (mid - r, mid + r);
        // the comparisons are false for a slope that is not a number, which leaves the range of the points
        (if lo > near.0 { lo } else { near.0 }, if hi < near.1 { hi } else { near.1 })
    }
}
/// pixels: an edge this close to a cell counts as in it
const SLACK: f64 = 1e-7;
/// half widths of the frame that a face may reach
const WIDE: f64 = 8.0;
/// A triangle this thin as seen from the camera (volume over the product of three lengths) has no reliable slope.
const THIN: f64 = 1e-9;

/// The drawn surface of one node.
#[derive(Debug, Clone, Default)]
pub struct Shape {
    pieces: Vec<Piece>,
    pts: Vec<[f64; 3]>,
    sides: Vec<Side>,
    /// false: something is there, but its exact surface or its paint is unknown, so it may hide and may not
    pub sure: bool,
}

impl Shape {
    fn face(&self, k: u32) -> Face<'_> {
        let piece = &self.pieces[k as usize];
        let of = piece.from as usize..(piece.from + piece.n) as usize;
        Face { piece, pts: &self.pts[of.clone()], sides: &self.sides[of] }
    }
    /// Does the face come into the cell? The box first: it settles most.
    #[inline]
    fn touches(&self, k: u32, c: &Cell) -> bool {
        let p = &self.pieces[k as usize];
        let (r, x, y) = (&p.rect, c.x + c.w, c.y + c.h);
        if (r[0] > x) | (r[2] < c.x) | (r[1] > y) | (r[3] < c.y) {
            return false;
        }
        // a face that lies in it as a whole
        (r[0] >= c.x) & (r[2] <= x) & (r[1] >= c.y) & (r[3] <= y)
            || self.sides[p.from as usize..(p.from + p.n) as usize].iter().all(|(e, _)| c.most(e) >= -SLACK)
    }
    pub fn faces(&self) -> impl Iterator<Item = Face<'_>> {
        (0..self.pieces.len() as u32).map(|k| self.face(k))
    }
}

/// Which sides of the triangles of a mesh are one edge. It holds for every pose of the mesh, so it is found once.
#[derive(Debug)]
pub struct Weld {
    /// for each side of each triangle: the number of its edge, and whether it runs from the lower point to the higher
    sides: Vec<[(u32, bool); 3]>,
    edges: usize,
}
impl Weld {
    pub fn new(points: &[V3], triangles: &[[u32; 3]]) -> Weld {
        // points at the same place are one point: seams of a texture are not borders
        let mut same: HashMap<[u64; 3], u32> = HashMap::new();
        let ids: Vec<u32> = points
            .iter()
            .enumerate()
            .map(|(i, p)| *same.entry(p.map(|x| (x + 0.0).to_bits())).or_insert(i as u32))
            .collect();
        let mut known: HashMap<(u32, u32), u32> = HashMap::new();
        let sides = triangles
            .iter()
            .map(|t| {
                [0, 1, 2].map(|k| {
                    let (i, j) = (ids[t[k] as usize], ids[t[(k + 1) % 3] as usize]);
                    let next = known.len() as u32;
                    (*known.entry((i.min(j), i.max(j))).or_insert(next), i < j)
                })
            })
            .collect();
        Weld { sides, edges: known.len() }
    }
}

/// Projects triangles and clips them at the near and far plane. culled: Some(mirrored) leaves out faces that look away.
/// None when a number is not finite.
pub fn shape(
    eye: &Eye,
    points: &[V3],
    triangles: &[[u32; 3]],
    weld: &Weld,
    culled: Option<bool>,
    sure: bool,
) -> Option<Shape> {
    let clip: Vec<[f64; 4]> = points.iter().map(|p| eye.to_frame.clip(*p)).collect();
    if clip.iter().flatten().any(|x| !x.is_finite() || x.abs() > 1e100) {
        return None;
    }
    let flat = |c: &[f64; 4]| [c[0], c[1], c[3]];
    let [w, h] = eye.to_frame.size;
    let sign = if eye.to_frame.clip_z == ClipZ::Reversed { 1.0 } else { -1.0 };
    let place = |c: &[f64; 4]| [(c[0] / c[3] + 1.0) / 2.0 * w, (1.0 - c[1] / c[3]) / 2.0 * h, sign * c[2] / c[3]];
    // most points lie between the near and the far plane and near the frame: their place there, shared by their faces
    let fits = |c: &[f64; 4]| {
        let good = eye.past_near(c) >= 0.0 && eye.before_far(c) >= 0.0;
        (good && c[3] > 0.0 && c[0].abs().max(c[1].abs()) <= WIDE * c[3]).then(|| place(c))
    };
    let seen: Vec<Option<[f64; 3]>> = clip.iter().map(fits).collect();
    let long: Vec<f64> = clip.iter().map(|c| square(flat(c))).collect();
    // for each edge: is there a face to its left and to its right, for faces that turn one way and the other
    let mut sides = vec![[[false; 2]; 2]; weld.edges];
    let mut drawn = Vec::new();
    for (t, own) in triangles.iter().zip(&weld.sides) {
        let v = t.map(|k| clip[k as usize]);
        let (a, b, c) = (flat(&v[0]), flat(&v[1]), flat(&v[2]));
        let n = cross(b, c);
        let det = a[0] * n[0] + a[1] * n[1] + a[2] * n[2];
        if culled.is_some_and(|mirrored| (det > 0.0) == mirrored) {
            continue;
        }
        // the three lengths, multiplied and squared
        let size = long[t[0] as usize] * long[t[1] as usize] * long[t[2] as usize];
        // a face seen exactly from its side has no area on the screen
        if det * det <= 1e-28 * size || size == 0.0 {
            continue;
        }
        for (edge, up) in own {
            sides[*edge as usize][(det > 0.0) as usize][((det > 0.0) == *up) as usize] = true;
        }
        drawn.push((own, t, v, det, size));
    }
    let mut all = Shape { sure, ..Default::default() };
    all.pieces.reserve(drawn.len());
    all.pts.reserve(3 * drawn.len());
    all.sides.reserve(3 * drawn.len());
    for (own_sides, t, v, det, size) in drawn {
        let border = own_sides.map(|(edge, _)| {
            let [p, q] = sides[edge as usize];
            let own = if det > 0.0 { q } else { p };
            Rim { all: !((p[0] || q[0]) && (p[1] || q[1])), way: own != [true, true] }
        });
        // z = A x + B y + C w through the three points, so depth z / w = A X + B Y + C
        let (a, b, c) = (flat(&v[0]), flat(&v[1]), flat(&v[2]));
        let (p, q, r) = (cross(b, c), cross(c, a), cross(a, b));
        let whole = if det * det > THIN * THIN * size { det } else { f64::NAN };
        let k = [0, 1, 2].map(|i| (v[0][2] * p[i] + v[1][2] * q[i] + v[2][2] * r[i]) / whole * sign);
        let plane = [2.0 * k[0] / w, -2.0 * k[1] / h, k[2] - k[0] + k[1]];
        if let [Some(a), Some(b), Some(c)] = t.map(|k| seen[k as usize]) {
            add(&mut all, &[a, b, c], &border, plane, det > 0.0)?;
            continue;
        }
        let (mut poly, mut border): (Vec<[f64; 4]>, Vec<Rim>) = (v.to_vec(), border.to_vec());
        for f in [Eye::past_near, Eye::before_far] {
            (poly, border) = trim(&poly, &border, |c| f(eye, c));
        }
        // far outside the frame the numbers grow without limit: cut there, where nobody looks
        if poly.iter().any(|c| c[0].abs().max(c[1].abs()) > WIDE * c[3]) {
            for (i, s) in [(0, 1.0), (0, -1.0), (1, 1.0), (1, -1.0)] {
                (poly, border) = trim(&poly, &border, |c| WIDE * c[3] - s * c[i]);
            }
        }
        if !poly.iter().any(|c| c[3] <= 0.0) {
            add(&mut all, &poly.iter().map(place).collect::<Vec<_>>(), &border, plane, det > 0.0)?;
        }
    }
    Some(all)
}
fn square(p: V3) -> f64 {
    p[0] * p[0] + p[1] * p[1] + p[2] * p[2]
}

/// Puts one polygon on the screen. None when a number is not finite.
fn add(all: &mut Shape, poly: &[[f64; 3]], border: &[Rim], plane: [f64; 3], way: bool) -> Option<()> {
    if poly.len() < 3 {
        return Some(());
    }
    let from = all.pts.len();
    let (mut rect, mut near) = ([f64::MAX, f64::MAX, f64::MIN, f64::MIN], (f64::MAX, f64::MIN));
    for p in poly {
        if !(p[0].is_finite() && p[1].is_finite() && p[2].is_finite()) {
            return None;
        }
        rect = [rect[0].min(p[0]), rect[1].min(p[1]), rect[2].max(p[0]), rect[3].max(p[1])];
        near = (near.0.min(p[2]), near.1.max(p[2]));
        all.pts.push(*p);
    }
    // on the screen y points down, so a face that turns one way in clip space turns the other way there
    let turn = if way { -1.0 } else { 1.0 };
    for (k, border) in border.iter().enumerate() {
        let (p, q) = (all.pts[from + k], all.pts[from + if k + 1 < poly.len() { k + 1 } else { 0 }]);
        let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
        let l = (dx * dx + dy * dy).sqrt();
        // an edge of no length sets no limit
        let n = if l > 0.0 { [-dy / l * turn, dx / l * turn] } else { [0.0; 2] };
        all.sides.push(([n[0], n[1], -(n[0] * p[0] + n[1] * p[1])], *border));
    }
    let rim = border.iter().any(|b| b.way || b.all);
    all.pieces.push(Piece { from: from as u32, n: poly.len() as u32, plane, way, rect, near, rim });
    Some(())
}

/// The part of a polygon where f >= 0. Each edge carries a mark; the edge along the cut is a border.
fn trim(poly: &[[f64; 4]], mark: &[Rim], f: impl Fn(&[f64; 4]) -> f64) -> (Vec<[f64; 4]>, Vec<Rim>) {
    let (mut out, mut marks) = (Vec::with_capacity(poly.len() + 1), Vec::with_capacity(poly.len() + 1));
    for (k, a) in poly.iter().enumerate() {
        let b = &poly[(k + 1) % poly.len()];
        let (u, v) = (f(a), f(b));
        if u >= 0.0 {
            out.push(*a);
            marks.push(mark[k]);
        }
        if (u >= 0.0) != (v >= 0.0) {
            let s = u / (u - v);
            out.push([0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * s));
            marks.push(if u >= 0.0 { Rim { all: true, way: true } } else { mark[k] });
        }
    }
    (out, marks)
}

#[derive(Debug, Clone, Copy)]
struct Cell {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}
/// A cell that is not settled, with the faces that may touch it: (shape, face).
struct Open {
    cell: Cell,
    own: Part,
    other: Part,
}
/// A look at many faces starts with cells that hold about this many.
const CROWD: usize = 16;
/// A part of a list that all cells of one level share.
type Part = std::ops::Range<usize>;
impl Cell {
    fn four(&self) -> [Cell; 4] {
        let (w, h) = (self.w / 2.0, self.h / 2.0);
        [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(i, j)| Cell {
            x: self.x + i * w,
            y: self.y + j * h,
            w,
            h,
        })
    }
    /// Puts the faces of a list that touch it at the end of another one.
    fn pick(&self, shapes: &[Shape], list: &[(u32, u32)], to: &mut Vec<(u32, u32)>) -> Part {
        let from = to.len();
        to.extend(list.iter().filter(|(s, k)| shapes[*s as usize].touches(*k, self)));
        from..to.len()
    }
    /// The k-th cell after so many splits, row by row.
    fn nth(&self, splits: usize, k: usize) -> Cell {
        let n = 1 << splits;
        let (w, h) = (self.w / n as f64, self.h / n as f64);
        Cell { x: self.x + (k % n) as f64 * w, y: self.y + (k / n) as f64 * h, w, h }
    }
    /// The faces that touch each of the cells after so many splits, in the order of the list.
    fn deal(&self, splits: usize, shapes: &[Shape], list: &[(u32, u32)]) -> (Vec<(u32, u32)>, Vec<Part>) {
        let n = 1usize << splits;
        let (mut pairs, mut count) = (Vec::with_capacity(list.len() * 2), vec![0usize; n * n + 1]);
        // the cells from one place to another, with a little more on both sides: touches decides
        let span = |lo: f64, hi: f64, from: f64, all: f64| {
            let at = |v: f64| (v - from) / all * n as f64;
            ((at(lo) - 1e-6).max(0.0) as usize, (at(hi) + 1e-6).max(0.0) as usize)
        };
        for id in list {
            let shape = &shapes[id.0 as usize];
            let r = shape.pieces[id.1 as usize].rect;
            if r[2] < self.x || r[3] < self.y {
                continue;
            }
            let (x, y) = (span(r[0], r[2], self.x, self.w), span(r[1], r[3], self.y, self.h));
            // in one row or one column it touches all of them
            let line = x.0 == x.1 || y.0 == y.1;
            for j in y.0..=y.1.min(n - 1) {
                for k in (x.0..=x.1.min(n - 1)).map(|i| j * n + i) {
                    if line || shape.touches(id.1, &self.nth(splits, k)) {
                        pairs.push((k, *id));
                        count[k + 1] += 1;
                    }
                }
            }
        }
        for k in 0..n * n {
            count[k + 1] += count[k];
        }
        let parts = count.windows(2).map(|w| w[0]..w[1]).collect();
        let mut all = vec![(0, 0); pairs.len()];
        for (k, id) in pairs {
            all[count[k]] = id;
            count[k] += 1;
        }
        (all, parts)
    }
    /// largest value of a line over the cell
    fn most(&self, e: &[f64; 3]) -> f64 {
        let (w, h) = (self.w / 2.0, self.h / 2.0);
        e[0] * (self.x + w) + e[1] * (self.y + h) + e[2] + e[0].abs() * w + e[1].abs() * h
    }
}

/// Cells across the subject after the last split.
const FINEST: usize = 11; // 2^11 = 2048
const MOST_CELLS: usize = 400_000;

/// Area in px^2, by what is known of it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Seen {
    /// least and most that is seen
    pub seen: (f64, f64),
    /// least and most that is hidden
    pub hidden: (f64, f64),
    /// behind something that may hide and may not: no split will ever tell
    pub either: f64,
    /// the shape that hides most of it for certain, and the one that leaves most of it open
    pub hider: Option<usize>,
    pub maybe: Option<usize>,
}
impl Seen {
    /// The visible share: v / (v + h) rises with v and falls with h, so the ends of both give the ends of the share.
    pub fn share(&self) -> (f64, f64) {
        let part = |v: f64, h: f64| if v + h > 0.0 { v / (v + h) } else { 1.0 };
        let hi = if self.seen.1 > 0.0 { part(self.seen.1, self.hidden.0) } else { 0.0 };
        (part(self.seen.0, self.hidden.1).min(hi), hi)
    }
    /// Will the share never be known to be under the limit, nor over it, however far the cells are split?
    pub fn stuck(&self, limit: f64) -> bool {
        let end = |v: f64, h: f64| Seen { seen: (v, v), hidden: (h, h), ..Default::default() }.share().0;
        let e = self.either;
        end(self.seen.1 - e, self.hidden.0 + e) < limit && end(self.seen.0 + e, self.hidden.1 - e) >= limit
    }
}

/// How much of the shapes in own is in the frame and not behind those in other. enough is asked after each split
/// and ends the work; a share of yes or more ends it at once. None when no part of own is in the frame.
pub fn look(
    own: &[Shape],
    other: &[Shape],
    size: [f64; 2],
    enough: &dyn Fn(&Seen) -> bool,
    yes: Option<f64>,
    // may areas be added up? Then all and nothing are only known but for rounding
    sum: bool,
) -> Option<Seen> {
    let faces = |s: &[Shape]| -> Vec<(u32, u32)> {
        s.iter().enumerate().flat_map(|(i, s)| (0..s.pieces.len()).map(move |k| (i as u32, k as u32))).collect()
    };
    let ids = faces(own);
    let mut r = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (s, k) in &ids {
        let q = *own[*s as usize].face(*k).rect();
        r = [r[0].min(q[0]), r[1].min(q[1]), r[2].max(q[2]), r[3].max(q[3])];
    }
    let (x0, y0, x1, y1) = (r[0].max(0.0), r[1].max(0.0), r[2].min(size[0]), r[3].min(size[1]));
    if !(x0 < x1 && y0 < y1) {
        return None;
    }
    let whole = Cell { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
    // many small faces: the first splits would only look at all of them again and again, so it starts further down
    let mut start = 0;
    while start < FINEST && ids.len() >> (2 * start) > CROWD {
        start += 1;
    }
    // the faces in the cells of a level: of own, and of the others
    let (mut mine, its) = whole.deal(start, own, &ids);
    let (mut theirs, by) = whole.deal(start, other, &faces(other));
    let mut cells: Vec<Open> = (its.into_iter().zip(by).enumerate())
        .map(|(k, (own, other))| Open { cell: whole.nth(start, k), own, other })
        .filter(|o| !o.own.is_empty())
        .collect();
    let (mut sure_seen, mut sure_hidden, mut either) = (0.0, 0.0, 0.0);
    let (mut hid, mut left) = (vec![0.0; other.len()], vec![0.0; other.len()]);
    let most_of = |v: &[f64]| {
        let k = (0..v.len()).fold(0, |m, i| if v[i] > v[m] { i } else { m });
        (v.get(k).copied().unwrap_or(0.0) > 0.0).then_some(k)
    };
    let mut answer = None;
    // what rounding may have done to the areas that were added up
    let (mut loose, mut tally) = ((0.0, 0.0), Tally::default());
    for level in start..=FINEST {
        let (mut open, mut kept) = (Vec::new(), Vec::new());
        // areas of cells that stay open: seen at most, hidden at most
        let (mut may_see, mut may_hide) = (0.0, 0.0);
        // cells still to come in which something may hide the subject
        let mut rest: f64 = cells.iter().filter(|o| !o.other.is_empty()).map(|o| o.cell.w * o.cell.h).sum();
        for (n, mut o) in cells.into_iter().enumerate() {
            if let (Some(yes), 63) = (yes, n % 64) {
                let hidden = (sure_hidden, sure_hidden + loose.1 + either + may_hide + rest * (1.0 + 1e-9));
                let now = Seen { seen: (sure_seen, f64::MAX), hidden, either, ..Default::default() };
                if now.share().0 >= yes {
                    return Some(now);
                }
            }
            let c = o.cell;
            rest -= if o.other.is_empty() { 0.0 } else { c.w * c.h };
            let a = c.w * c.h;
            if o.own.is_empty() {
                continue;
            }
            let (mut full, mut surely, mut least, mut most) = (false, f64::MIN, f64::MAX, f64::MIN);
            each(&mine[o.own.clone()], |s, list| {
                // how near it is only matters where something else is
                let k = known(&own[s as usize], list, &c, !o.other.is_empty());
                least = least.min(k.near.0);
                most = most.max(k.near.1);
                if let Some(d) = k.covers {
                    full = true;
                    surely = surely.max(d);
                }
            });
            // the nearest surface of the subject lies above this wherever there is one
            let floor = if full { surely } else { least };
            // by: what hides it. shut: only things that may hide it lie here, and one of them is before all of it
            let (mut by, mut open_way, mut shut) = (None, false, false);
            let from = kept.len();
            // the farthest that anything before it comes to; far below when it is not known to hide
            let mut front = f64::MAX;
            each(&theirs[o.other.clone()], |s, list| {
                let shape = &other[s as usize];
                let k = known(shape, list, &c, true);
                if k.near.1 < floor {
                    return; // behind the subject in all of the cell
                }
                let before = k.covers.is_some_and(|d| d > most);
                if shape.sure && before {
                    by.get_or_insert(s as usize);
                }
                open_way |= shape.sure;
                shut |= !shape.sure && before;
                front = front.min(if shape.sure { k.near.0 } else { f64::MIN });
                kept.extend_from_slice(list);
            });
            let hides = by.is_some();
            o.other = from..kept.len();
            let clear = o.other.is_empty();
            // a few faces side by side, and what is before them wholly before: their areas can be added up
            let added = if sum && !(full && (hides || clear)) && (clear || front > most) {
                let (f, g) = (&mine[o.own.clone()], &kept[o.other.clone()]);
                tally.add(&c, (own, f), (other, g), &mut hid)
            } else {
                None
            };
            if let Some((all, under, e)) = added {
                sure_seen += (all - under - e).max(0.0);
                loose.0 += 2.0 * e;
                if !clear {
                    sure_hidden += (under - e).max(0.0);
                    loose.1 += 2.0 * e;
                }
                continue;
            }
            match (full, hides, clear) {
                (true, true, _) => {
                    sure_hidden += a;
                    by.into_iter().for_each(|s| hid[s] += a);
                }
                (true, false, true) => sure_seen += a,
                (true, false, false) if shut && !open_way => {
                    either += a;
                    each(&kept[o.other.clone()], |s, _| left[s as usize] += a);
                }
                _ => {
                    may_see += if hides { 0.0 } else { a };
                    may_hide += if clear { 0.0 } else { a };
                    open.push(o);
                }
            }
        }
        let mut now = Seen {
            seen: (sure_seen, sure_seen + loose.0 + either + may_see),
            hidden: (sure_hidden, sure_hidden + loose.1 + either + may_hide),
            either,
            ..Default::default()
        };
        if now.seen.1 + now.hidden.1 <= 0.0 {
            return None;
        }
        let last = open.is_empty() || level == FINEST || open.len() * 4 > MOST_CELLS || enough(&now);
        if last {
            for o in &open {
                each(&kept[o.other.clone()], |s, _| left[s as usize] += o.cell.w * o.cell.h);
            }
            (now.hider, now.maybe) = (most_of(&hid), most_of(&left));
        }
        answer = Some(now);
        if last {
            break;
        }
        cells = Vec::with_capacity(open.len() * 4);
        let (mut next, mut after) = (Vec::with_capacity(mine.len()), Vec::with_capacity(kept.len()));
        for o in &open {
            for cell in o.cell.four() {
                let of = cell.pick(own, &mine[o.own.clone()], &mut next);
                // where nothing of the subject is, nothing has to be known
                if !of.is_empty() {
                    let by = cell.pick(other, &kept[o.other.clone()], &mut after);
                    cells.push(Open { cell, own: of, other: by });
                }
            }
        }
        (mine, theirs) = (next, after);
    }
    answer
}

/// Adds up areas, with room for polygons that is used again.
#[derive(Default)]
struct Tally {
    mine: Vec<[f64; 2]>,
    both: Vec<[f64; 2]>,
    spare: Vec<[f64; 2]>,
}
impl Tally {
    /// The area of the faces f of the subject in a cell, how much of that lies under the faces g of others, and how far
    /// rounding can move each. The latter is given to who hides it. None when two faces of a list may overlap: then
    /// their areas do not add up. All of g has to be before all of f.
    fn add(
        &mut self,
        c: &Cell,
        (own, f): (&[Shape], &[(u32, u32)]),
        (other, g): (&[Shape], &[(u32, u32)]),
        hid: &mut [f64],
    ) -> Option<(f64, f64, f64)> {
        if f.len() > 16 || g.len() > 8 || !side_by_side(own, f) || !side_by_side(other, g) {
            return None;
        }
        let e = 1e-8 * (c.w + c.h) * (f.len() + g.len()) as f64;
        let lines = [[1.0, 0.0, -c.x], [-1.0, 0.0, c.x + c.w], [0.0, 1.0, -c.y], [0.0, -1.0, c.y + c.h]];
        let (mut all, mut under) = (0.0, 0.0);
        for (s, k) in f {
            self.mine.clear();
            self.mine.extend(own[*s as usize].face(*k).pts.iter().map(|p| [p[0], p[1]]));
            keep(&mut self.mine, &mut self.spare, &lines);
            all += area(&self.mine);
            for (s, k) in g {
                self.both.clone_from(&self.mine);
                keep(&mut self.both, &mut self.spare, other[*s as usize].face(*k).lines());
                let a = area(&self.both);
                under += a;
                hid[*s as usize] += a;
            }
        }
        (all > 4.0 * e).then_some((all, under, e))
    }
}
/// The part of a convex polygon inside all the lines.
fn keep<'a>(p: &mut Vec<[f64; 2]>, spare: &mut Vec<[f64; 2]>, lines: impl IntoIterator<Item = &'a [f64; 3]>) {
    for e in lines {
        let f = |q: &[f64; 2]| e[0] * q[0] + e[1] * q[1] + e[2];
        if p.iter().all(|q| f(q) >= 0.0) {
            continue;
        }
        spare.clear();
        for (k, a) in p.iter().enumerate() {
            let b = &p[if k + 1 < p.len() { k + 1 } else { 0 }];
            let (u, v) = (f(a), f(b));
            if u >= 0.0 {
                spare.push(*a);
            }
            if (u >= 0.0) != (v >= 0.0) {
                let s = u / (u - v);
                spare.push([a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s]);
            }
        }
        std::mem::swap(p, spare);
    }
}
/// Is there an edge between every two faces of a list, so that they share no area?
fn side_by_side(shapes: &[Shape], list: &[(u32, u32)]) -> bool {
    let face = |(s, k): &(u32, u32)| shapes[*s as usize].face(*k);
    let beside = |f: &Face, g: &Face| {
        f.lines()
            .any(|e| (e[0] != 0.0 || e[1] != 0.0) && g.pts.iter().all(|p| e[0] * p[0] + e[1] * p[1] + e[2] <= 1e-9))
    };
    (list.iter().enumerate()).all(|(n, f)| {
        let f = face(f);
        list[n + 1..].iter().map(face).all(|g| beside(&f, &g) || beside(&g, &f))
    })
}

struct Known {
    /// Some when the shape covers all of the cell, with a surface that is nearer than this everywhere
    covers: Option<f64>,
    near: (f64, f64),
}
/// What the faces of one shape do in a cell that they all touch. deep: false leaves out how near they are.
fn known(s: &Shape, list: &[(u32, u32)], c: &Cell, deep: bool) -> Known {
    // all faces, those that turn one way, and those that turn the other
    let (mut near, mut border, mut middle) = ([(f64::MAX, f64::MIN); 3], [false; 3], [false; 3]);
    for (_, k) in list {
        let f = s.face(*k);
        let own = 1 + f.piece.way as usize;
        if deep {
            let d = f.depths(c);
            for k in [0, own] {
                near[k] = (near[k].0.min(d.0), near[k].1.max(d.1));
            }
        } else if border[0] && border[1] && border[2] {
            break;
        }
        // once a border is found the middle says nothing any more, nor does another border
        if border[0] && border[own] {
            continue;
        }
        let rim = f.border_in(c);
        (border[0], border[own]) = (border[0] | rim.all, border[own] | rim.way);
        if !(middle[0] && middle[own]) && f.holds(c.x + c.w / 2.0, c.y + c.h / 2.0) {
            (middle[0], middle[own]) = (true, true);
        }
    }
    let covers = (0..3).filter(|k| middle[*k] && !border[*k]).map(|k| near[k].0).reduce(f64::max);
    Known { covers, near: near[0] }
}

/// Calls f for each run of faces of the same shape.
fn each(list: &[(u32, u32)], mut f: impl FnMut(u32, &[(u32, u32)])) {
    let mut a = 0;
    while a < list.len() {
        let s = list[a].0;
        let n = list[a..].iter().take_while(|x| x.0 == s).count();
        f(s, &list[a..a + n]);
        a += n;
    }
}
