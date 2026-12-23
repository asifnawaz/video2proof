//! What a shape covers, decided by its outline and not by its box.
//!
//! The outline cuts the picture into parts, and in one part a point is as good as any other: so a rectangle that no edge
//! of the outline comes near lies wholly in the shape or wholly outside it, and its middle decides. A rectangle that an
//! edge crosses is halved, again and again, until little of it is left open. A drawn line covers what lies within half its
//! width of its edges, and a rectangle that none of them comes so near is free of it.
use crate::geom::{area, y1};
use film_core::model::{Op, OpKind, Rect};
use std::{cell::OnceCell, rc::Rc};

/// Pixels on both sides of an outline that count as neither in nor out: an outline is flattened to 0.25 px, and the
/// pixels along it are mixed.
pub const EDGE: f64 = 0.5;

type P = [f64; 2];

/// A piece of an outline, ready to be asked whether it comes into a rectangle.
#[derive(Debug, Clone, Copy)]
struct Piece {
    ends: [P; 2],
    /// at right angles to it, as long as it is, and its offset: n . p + c is 0 along it
    n: P,
    c: f64,
}
impl Piece {
    fn new(ends: [P; 2]) -> Piece {
        let n = [ends[1][1] - ends[0][1], ends[0][0] - ends[1][0]];
        Piece { ends, n, c: -(n[0] * ends[0][0] + n[1] * ends[0][1]) }
    }
    /// Does it come into the rectangle, let out by so much? Two convex things are apart when a line lies between them that
    /// goes along a side of one of them.
    #[inline]
    fn touches(&self, r: Rect, by: f64) -> bool {
        let ([a, b], w, h) = (self.ends, r[2] / 2.0 + by, r[3] / 2.0 + by);
        let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        (a[0].min(b[0]) <= x + w)
            & (a[0].max(b[0]) >= x - w)
            & (a[1].min(b[1]) <= y + h)
            & (a[1].max(b[1]) >= y - h)
            & ((self.n[0] * x + self.n[1] * y + self.c).abs() <= self.n[0].abs() * w + self.n[1].abs() * h)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// no rings: the box is the shape
    Box,
    Area,
    Line,
    /// a line of a width that is not known: it may be anywhere in its box
    Unknown,
}

/// The outline of one operation, ready to be asked about many places.
#[derive(Debug)]
pub struct Outline {
    kind: Kind,
    evenodd: bool,
    edges: Vec<Piece>,
    /// an edge this close to a place counts as in it
    by: f64,
    rows: Rows,
}

/// The edges of an outline by height: row k lists the edges that reach into it.
#[derive(Debug, Default)]
struct Rows {
    top: f64,
    /// rows per pixel
    per: f64,
    /// of row k: list[start[k]..start[k + 1]]. No rows: the edges are few, and all are asked
    start: Vec<u32>,
    list: Vec<u32>,
}
/// With no more edges than this all of them are asked.
const FEW: usize = 24;
impl Rows {
    fn new(edges: &[Piece]) -> Rows {
        if edges.len() <= FEW {
            return Rows::default();
        }
        let ends = |e: &Piece| (e.ends[0][1].min(e.ends[1][1]), e.ends[0][1].max(e.ends[1][1]));
        let (top, end) = edges.iter().map(ends).fold((f64::MAX, f64::MIN), |m, e| (m.0.min(e.0), m.1.max(e.1)));
        let mut n = (edges.len() / 4).min(512);
        while n > 1 && end > top {
            let mut rows = Rows { top, per: n as f64 / (end - top), start: vec![0; n + 1], list: vec![] };
            let spans: Vec<(u32, u32)> =
                edges.iter().map(ends).map(|(a, b)| (rows.of(a) as u32, rows.of(b) as u32)).collect();
            let total: usize = spans.iter().map(|(a, b)| (b - a + 1) as usize).sum();
            if total > 8 * edges.len() {
                n /= 2;
                continue;
            }
            for (a, b) in &spans {
                rows.start[*a as usize..=*b as usize].iter_mut().for_each(|c| *c += 1);
            }
            // from the count of each row to its end, and backwards to its start
            let mut sum = 0;
            for c in &mut rows.start {
                sum += *c;
                *c = sum;
            }
            rows.list = vec![0; total];
            for (i, (a, b)) in spans.iter().enumerate().rev() {
                for k in *a as usize..=*b as usize {
                    rows.start[k] -= 1;
                    let at = rows.start[k] as usize;
                    rows.list[at] = i as u32;
                }
            }
            return rows;
        }
        Rows::default()
    }
    /// The row of a height. It never falls as y grows, so what meets in height meets in a row.
    fn of(&self, y: f64) -> usize {
        (((y - self.top) * self.per).max(0.0) as usize).min(self.start.len() - 2)
    }
    /// The edges in the row of a height; None: ask all of them.
    fn at(&self, y: f64) -> Option<&[u32]> {
        self.between(y, y).map(|(a, b)| &self.list[self.start[a] as usize..self.start[b + 1] as usize])
    }
    fn between(&self, from: f64, to: f64) -> Option<(usize, usize)> {
        (!self.list.is_empty()).then(|| (self.of(from), self.of(to)))
    }
}

/// The edges of a filled outline; every ring is closed.
fn outline(rings: &[Vec<P>]) -> Vec<Piece> {
    let mut all = Vec::with_capacity(rings.iter().map(|r| r.len()).sum());
    for r in rings {
        let ends = (0..r.len()).map(|i| [r[i], r[if i + 1 < r.len() { i + 1 } else { 0 }]]);
        all.extend(ends.filter(|e| e[0] != e[1]).map(Piece::new));
    }
    all
}
/// The pieces of drawn lines, and a piece out to the tip of every pointed corner.
fn pieces(rings: &[Vec<P>], width: f64) -> Vec<Piece> {
    let mut all: Vec<Piece> = Vec::with_capacity(rings.iter().map(|r| r.len()).sum());
    for r in rings {
        let from = all.len();
        all.extend(r.windows(2).filter(|w| w[0] != w[1]).map(|w| Piece::new([w[0], w[1]])));
        let to = all.len();
        if from == to {
            all.extend(r.first().map(|p| Piece::new([*p, *p]))); // a dot
            continue;
        }
        let closed = to - from > 2 && all[from].ends[0] == all[to - 1].ends[1];
        for k in from..to {
            let next = if k + 1 < to { k + 1 } else { from };
            if next == from && !closed {
                continue;
            }
            // the two at right angles to the pieces turn as the pieces do
            let (u, v, b) = (all[k].n, all[next].n, all[k].ends[1]);
            let (dot, long) = (u[0] * v[0] + u[1] * v[1], (u[0] * u[0] + u[1] * u[1]) * (v[0] * v[0] + v[1] * v[1]));
            // up to a turn of 29 degrees the tip stays within what is let out around the piece itself
            if dot > 0.0 && dot * dot > 0.77 * long {
                continue;
            }
            let way = |n: P| {
                let l = n[0].hypot(n[1]);
                [-n[1] / l, n[0] / l]
            };
            let (u, v) = (way(u), way(v));
            // u - v points out of the corner; the tip lies at half the width over the sine of half the angle there
            let out = [u[0] - v[0], u[1] - v[1]];
            let (long, sine) = (out[0].hypot(out[1]), (u[0] + v[0]).hypot(u[1] + v[1]) / 2.0);
            // a corner sharper than this is cut off by every program
            if sine > 0.01 {
                let far = width / 2.0 / sine / long;
                all.push(Piece::new([b, [b[0] + out[0] * far, b[1] + out[1] * far]]));
            }
        }
    }
    all
}

/// Does one straight piece of a drawn line, as wide as the line is, cover all of r? No says nothing: more pieces may do so.
pub fn in_line(o: &Op, r: Rect) -> bool {
    let (Some(rings), Some(w), OpKind::Stroke) = (&o.rings, o.width, o.kind) else { return false };
    let side = w / 2.0 - EDGE;
    if 2.0 * side < r[2].min(r[3]) {
        return false;
    }
    let corners = [[r[0], r[1]], [r[0] + r[2], r[1]], [r[0], y1(r)], [r[0] + r[2], y1(r)]];
    rings.iter().flat_map(|l| l.windows(2)).any(|p| {
        let d = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
        let long = d[0].hypot(d[1]);
        long > 0.0
            && corners.iter().all(|c| {
                let v = [c[0] - p[0][0], c[1] - p[0][1]];
                let (along, off) = ((v[0] * d[0] + v[1] * d[1]) / long, (v[0] * d[1] - v[1] * d[0]) / long);
                (0.0..=long).contains(&along) && off.abs() <= side
            })
    })
}
/// The area of the part of a convex polygon that lies in r.
fn cut_area(poly: &[P], r: Rect) -> f64 {
    let mut p = poly.to_vec();
    for (axis, at, side) in [(0, r[0], 1.0), (0, r[0] + r[2], -1.0), (1, r[1], 1.0), (1, y1(r), -1.0)] {
        let far = |q: P| (q[axis] - at) * side;
        let mut kept = Vec::with_capacity(p.len() + 1);
        for (i, a) in p.iter().enumerate() {
            let b = p[(i + 1) % p.len()];
            let (d, e) = (far(*a), far(b));
            if d >= 0.0 {
                kept.push(*a);
            }
            if (d >= 0.0) != (e >= 0.0) {
                let t = d / (d - e);
                kept.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
        }
        p = kept;
        if p.len() < 3 {
            return 0.0;
        }
    }
    area(&p)
}

impl Outline {
    pub fn new(o: &Op) -> Outline {
        let (kind, edges, by) = match (&o.rings, o.kind, o.width) {
            (None, ..) => (Kind::Box, vec![], EDGE),
            (Some(_), OpKind::Stroke, None) => (Kind::Unknown, vec![], EDGE),
            // the corner of a square end lies farthest from the line
            (Some(r), OpKind::Stroke, Some(w)) => (Kind::Line, pieces(r, w), w / 2.0 * std::f64::consts::SQRT_2 + EDGE),
            (Some(r), ..) => (Kind::Area, outline(r), EDGE),
        };
        let rows = Rows::new(&edges);
        // rounding must not turn near into far
        let by = by + 1e-6;
        Outline { kind, evenodd: o.evenodd, edges, by, rows }
    }
    /// The edges that may come near r, each once.
    fn around(&self, r: Rect) -> Vec<u32> {
        // a little more than what counts: this is only a first choice
        let by = self.by * 1.001;
        let Some((a, b)) = self.rows.between(r[1] - by, y1(r) + by) else {
            return (0..self.edges.len() as u32).collect();
        };
        let mut list = self.rows.list[self.rows.start[a] as usize..self.rows.start[b + 1] as usize].to_vec();
        if b > a {
            list.sort_unstable();
            list.dedup();
        }
        list
    }
    fn touches(&self, i: u32, r: Rect) -> bool {
        self.edges[i as usize].touches(r, self.by)
    }
    fn crosses(&self, r: Rect) -> bool {
        let by = self.by * 1.001;
        match self.rows.between(r[1] - by, y1(r) + by) {
            Some((a, b)) => {
                let list = &self.rows.list[self.rows.start[a] as usize..self.rows.start[b + 1] as usize];
                list.iter().any(|i| self.touches(*i, r))
            }
            None => self.edges.iter().any(|e| e.touches(r, self.by)),
        }
    }
    /// Is the point in the shape? The rule of a canvas: turns around it, or crossings when evenodd. A line has no inside.
    pub fn has(&self, p: P) -> bool {
        if self.kind == Kind::Line {
            return false;
        }
        let (mut turns, mut crossings) = (0i32, 0i32);
        let mut ask = |Piece { ends: [a, b], .. }: &Piece| {
            if (a[1] <= p[1]) != (b[1] <= p[1]) && a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) > p[0] {
                turns += if b[1] > a[1] { 1 } else { -1 };
                crossings += 1;
            }
        };
        match self.rows.at(p[1]) {
            Some(list) => list.iter().for_each(|i| ask(&self.edges[*i as usize])),
            None => self.edges.iter().for_each(ask),
        }
        if self.evenodd {
            crossings % 2 == 1
        } else {
            turns != 0
        }
    }

    /// Cuts r into rectangles that the operation covers (true) and rectangles that its outline crosses (false). What it does
    /// not touch is left out. At most about `most` crossed ones are left. An operation without rings covers all of r, which
    /// must lie in its box; of a line it is only said where it may be.
    pub fn tiles(&self, r: Rect, most: usize) -> Vec<(Rect, bool)> {
        match self.kind {
            Kind::Box => return vec![(r, true)],
            Kind::Unknown => return vec![(r, false)],
            Kind::Area | Kind::Line => {}
        }
        let near = self.around(r);
        if near.len() <= 64 {
            // most shapes have few edges: a set of them is one number
            return self.halve(r, most, if near.is_empty() { 0 } else { u64::MAX >> (64 - near.len()) }, |set, c| {
                let mut left = *set;
                while left != 0 {
                    let k = left.trailing_zeros();
                    left &= left - 1;
                    if !self.touches(near[k as usize], c) {
                        *set ^= 1 << k;
                    }
                }
                *set != 0
            });
        }
        self.halve(r, most, near, |near, c| {
            near.retain(|i| self.touches(*i, c));
            !near.is_empty()
        })
    }
    /// all: the edges that may cross r. keep: leaves those that cross the rectangle, and says whether any is left.
    fn halve<S: Clone>(&self, r: Rect, most: usize, all: S, keep: impl Fn(&mut S, Rect) -> bool) -> Vec<(Rect, bool)> {
        let (mut done, mut crossed) = (Vec::new(), Vec::new());
        let mut open: Vec<(Rect, S)> = vec![(r, all)];
        let enough = 0.005 * r[2] * r[3];
        loop {
            for (c, mut near) in open.drain(..) {
                if keep(&mut near, c) {
                    crossed.push((c, near));
                } else if self.has([c[0] + c[2] / 2.0, c[1] + c[3] / 2.0]) {
                    done.push((c, true));
                }
            }
            let left: f64 = crossed.iter().map(|c| c.0[2] * c.0[3]).sum();
            if left <= enough || crossed.len() >= most || crossed.iter().all(|c| c.0[2].max(c.0[3]) <= 2.0 * EDGE) {
                done.extend(crossed.into_iter().map(|c| (c.0, false)));
                return done;
            }
            for ([x, y, w, h], near) in crossed.drain(..) {
                let two = if w >= h {
                    let m = x + w / 2.0;
                    [[x, y, m - x, h], [m, y, x + w - m, h]]
                } else {
                    let m = y + h / 2.0;
                    [[x, y, w, m - y], [x, m, w, y + h - m]]
                };
                open.push((two[0], near.clone()));
                open.push((two[1], near));
            }
        }
    }

    /// Does the operation cover all of r? None: its outline comes too close to say.
    pub fn covers(&self, r: Rect) -> Option<bool> {
        match self.kind {
            Kind::Box => return Some(true),
            Kind::Unknown => return None,
            Kind::Area | Kind::Line => {}
        }
        let middle = || self.has([r[0] + r[2] / 2.0, r[1] + r[3] / 2.0]);
        if !self.crosses(r) {
            return Some(middle());
        }
        if self.kind == Kind::Line {
            return None;
        }
        // an edge that goes through the inside, and not only along the rim, leaves a part uncovered
        let by = 3.0 * EDGE;
        let small = [r[0] + by, r[1] + by, r[2] - 2.0 * by, r[3] - 2.0 * by];
        if small[2] > 0.0 && small[3] > 0.0 && self.crosses(small) {
            Some(false)
        } else if middle() {
            None
        } else {
            Some(false)
        }
    }

    /// An area of r that the operation surely does not exceed, from its outline and not from tiles. Each piece of a line is a
    /// rectangle as wide as what counts as near to it. A filled ring lies in the triangles from its first point to each of
    /// its edges, whichever way it turns, for a point that no triangle holds is not gone round; the pixels along its edges
    /// are added. Every part is cut to r. Parts that lie over each other count twice, which only makes the area larger.
    pub fn most_area(&self, r: Rect) -> f64 {
        let whole = r[2] * r[3];
        if matches!(self.kind, Kind::Box | Kind::Unknown) {
            return whole;
        }
        let mut sum = 0.0;
        let mut from: Option<P> = None;
        for e in &self.edges {
            let [a, b] = e.ends;
            let long = (b[0] - a[0]).hypot(b[1] - a[1]);
            let u = if long > 0.0 { [(b[0] - a[0]) / long, (b[1] - a[1]) / long] } else { [1.0, 0.0] };
            let (u, v) = ([u[0] * self.by, u[1] * self.by], [-u[1] * self.by, u[0] * self.by]);
            let corner = |p: P, i: f64, j: f64| [p[0] + i * u[0] + j * v[0], p[1] + i * u[1] + j * v[1]];
            sum +=
                cut_area(&[corner(a, -1.0, -1.0), corner(b, 1.0, -1.0), corner(b, 1.0, 1.0), corner(a, -1.0, 1.0)], r);
            if self.kind == Kind::Area {
                let first = *from.get_or_insert(a);
                sum += cut_area(&[first, a, b], r);
                if b == first {
                    from = None; // the ring is closed, and the next edge begins another one
                }
            }
            if sum >= whole {
                return whole;
            }
        }
        sum
    }

    /// Can any of the operation lie in r, a part of its box?
    pub fn meets(&self, r: Rect) -> bool {
        self.covers(r) != Some(false) || self.crosses(r)
    }
}

/// The operations of one sample with what is worked out about each of them once. Goes from sample to sample: an operation
/// that did not change keeps its mark and its outline.
pub struct Sheet<'a> {
    pub ops: &'a [Op],
    marks: Vec<u32>,
    shapes: Vec<OnceCell<Rc<Outline>>>,
    next: u32,
    /// goes up when anything at all changed
    pub version: u32,
}
impl<'a> Sheet<'a> {
    pub fn new(ops: &'a [Op]) -> Sheet<'a> {
        let n = ops.len();
        Sheet { ops, marks: (0..n as u32).collect(), shapes: vec![OnceCell::new(); n], next: n as u32, version: 0 }
    }
    /// The next sample.
    pub fn turn(&mut self, ops: &'a [Op]) {
        let (n, was) = (ops.len(), self.ops.len());
        let (mut marks, mut shapes) = (Vec::with_capacity(n), Vec::with_capacity(n));
        let mut same = n == was;
        for (i, o) in ops.iter().enumerate() {
            // in the same place in the order, counted from the start or, where one more or one less is drawn, from the end
            let places = [Some(i), (i + was).checked_sub(n).filter(|_| n != was)];
            match places.into_iter().flatten().find(|k| self.ops.get(*k) == Some(o)) {
                Some(k) => {
                    marks.push(self.marks[k]);
                    shapes.push(self.shapes[k].clone());
                }
                None => {
                    marks.push(self.next);
                    shapes.push(OnceCell::new());
                    self.next += 1;
                    same = false;
                }
            }
        }
        self.version += !same as u32;
        (self.ops, self.marks, self.shapes) = (ops, marks, shapes);
    }
    /// Two operations with one mark are equal in all they say.
    pub fn mark(&self, i: usize) -> u32 {
        self.marks[i]
    }
    pub fn shape(&self, i: usize) -> &Outline {
        self.shapes[i].get_or_init(|| Rc::new(Outline::new(&self.ops[i])))
    }
}

/// Does the operation cover all of r? None: its outline comes too close to say.
pub fn covers(o: &Op, r: Rect) -> Option<bool> {
    Outline::new(o).covers(r)
}

/// Is the shape a disc? One ring with all points at one distance from the middle of its box, to within a pixel.
pub fn is_round(o: &Op) -> bool {
    let Some([ring]) = o.rings.as_deref() else { return false };
    let b = o.bbox;
    let (m, r) = ([b[0] + b[2] / 2.0, b[1] + b[3] / 2.0], b[2] / 2.0);
    ring.len() >= 8 && ring.iter().all(|p| ((p[0] - m[0]).hypot(p[1] - m[1]) - r).abs() <= 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::x1;
    use film_core::testkit::{fill, Rng};

    fn shape(rings: Vec<Vec<P>>, evenodd: bool) -> Op {
        Op { rings: Some(rings), evenodd, ..fill("s", [0.0, 0.0, 400.0, 400.0], [0.0, 0.0, 0.0, 1.0]) }
    }
    fn round_card(b: Rect, r: f64) -> Op {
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
        Op { bbox: b, ..shape(vec![ring.collect()], false) }
    }

    #[test]
    fn good_a_text_in_a_round_card_is_covered_wholly() {
        let card = round_card([100.0, 100.0, 300.0, 200.0], 40.0);
        assert_eq!(
            Outline::new(&card).tiles([120.0, 160.0, 260.0, 60.0], 96),
            vec![([120.0, 160.0, 260.0, 60.0], true)]
        );
        assert_eq!(covers(&card, [120.0, 160.0, 260.0, 60.0]), Some(true));
        assert_eq!(covers(&card, card.bbox), Some(false), "the corners are open");
        assert_eq!(covers(&card, [500.0, 100.0, 10.0, 10.0]), Some(false));
        assert!(is_round(&round_card([0.0, 0.0, 80.0, 80.0], 40.0)) && !is_round(&card));
    }
    #[test]
    fn a_ring_has_a_hole() {
        let sq = |a: f64, b: f64| vec![[a, a], [b, a], [b, b], [a, b]];
        let back = |a: f64, b: f64| sq(a, b).into_iter().rev().collect::<Vec<_>>();
        for (rings, evenodd, hole) in [
            (vec![sq(0.0, 90.0), sq(30.0, 60.0)], true, true),
            (vec![sq(0.0, 90.0), sq(30.0, 60.0)], false, false),
            (vec![sq(0.0, 90.0), back(30.0, 60.0)], false, true),
        ] {
            let o = shape(rings, evenodd);
            assert_eq!(covers(&o, [35.0, 35.0, 20.0, 20.0]), Some(!hole));
            assert_eq!(covers(&o, [5.0, 5.0, 20.0, 80.0]), Some(true));
        }
    }
    #[test]
    fn a_line_is_only_where_it_is_drawn() {
        let line = |ring: Vec<P>, w: f64| Op { kind: OpKind::Stroke, width: Some(w), ..shape(vec![ring], false) };
        let frame = line(vec![[100.0, 300.0], [900.0, 300.0], [900.0, 700.0], [100.0, 700.0], [100.0, 300.0]], 4.0);
        let of = Outline::new(&frame);
        // far from the line on both sides of it, on it, and just beside it
        for (r, on) in [
            ([300.0, 460.0, 400.0, 60.0], false),
            ([10.0, 310.0, 80.0, 60.0], false),
            ([300.0, 260.0, 400.0, 60.0], true),
            ([300.0, 303.5, 400.0, 60.0], false),
            ([300.0, 302.0, 400.0, 60.0], true),
        ] {
            assert_eq!((of.meets(r), of.tiles(r, 64).is_empty()), (on, !on), "{r:?}");
            assert_eq!(of.covers(r), if on { None } else { Some(false) }, "{r:?}");
        }
        // of a line on a text only the tiles along it are left
        let t = of.tiles([300.0, 260.0, 400.0, 60.0], 64);
        assert!(t.iter().all(|t| !t.1) && t.iter().map(|t| t.0[2] * t.0[3]).sum::<f64>() < 0.3 * 400.0 * 60.0);
        // the tip of a pointed corner reaches far past the end of its line
        let tip = Outline::new(&line(vec![[0.0, 0.0], [100.0, 10.0], [0.0, 20.0]], 10.0));
        assert!(tip.meets([140.0, 9.0, 5.0, 2.0]) && !tip.meets([160.0, 9.0, 5.0, 2.0]));
        // without a width it may be anywhere
        let any = Outline::new(&Op { width: None, ..frame });
        assert_eq!((any.meets([300.0, 460.0, 9.0, 9.0]), any.covers([300.0, 460.0, 9.0, 9.0])), (true, None));
    }
    /// The slow second method: the distance of single points to every piece, and every edge for every place.
    #[test]
    fn prop_rows_and_lines_agree_with_every_edge() {
        let mut r = Rng(77);
        let (mut free, mut on) = (0, 0);
        for round in 0..300 {
            let n = 3 + r.below(300);
            let wild = r.below(3) == 0;
            let ring: Vec<P> = (0..n)
                .map(|i| {
                    let (a, d) = (i as f64 / n as f64 * std::f64::consts::TAU, r.range(150.0, 170.0));
                    if wild {
                        [r.range(0.0, 400.0), r.range(0.0, 400.0)]
                    } else {
                        [200.0 + d * a.cos(), 200.0 + d * a.sin()]
                    }
                })
                .collect();
            let (area, w) = (shape(vec![ring.clone()], r.below(2) == 0), r.range(0.5, 12.0));
            let line = Op { kind: OpKind::Stroke, width: Some(w), ..area.clone() };
            let (a, l) = (Outline::new(&area), Outline::new(&line));
            let bare = Outline { rows: Rows::default(), ..Outline::new(&area) };
            for _ in 0..20 {
                let q = [r.range(-20.0, 400.0), r.range(-20.0, 400.0), r.range(1.0, 60.0), r.range(1.0, 60.0)];
                assert_eq!((a.tiles(q, 64), a.covers(q)), (bare.tiles(q, 64), bare.covers(q)), "round {round}");
                assert_eq!(a.has([q[0], q[1]]), bare.has([q[0], q[1]]), "round {round}");
                let tiles = l.tiles(q, 64);
                for _ in 0..20 {
                    let p = [q[0] + q[2] * r.unit(), q[1] + q[3] * r.unit()];
                    let far = |s: &[P]| {
                        let d = [s[1][0] - s[0][0], s[1][1] - s[0][1]];
                        let u = ((p[0] - s[0][0]) * d[0] + (p[1] - s[0][1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]);
                        let u = u.clamp(0.0, 1.0);
                        (s[0][0] + d[0] * u - p[0]).hypot(s[0][1] + d[1] * u - p[1])
                    };
                    let drawn = ring.windows(2).any(|s| far(s) <= w / 2.0);
                    let said = tiles.iter().any(|t| {
                        let t = t.0;
                        t[0] <= p[0] && p[0] <= x1(t) && t[1] <= p[1] && p[1] <= y1(t)
                    });
                    assert!(said || !drawn, "round {round}: {p:?} lies on the line and in no tile");
                    free += !said as usize;
                    on += drawn as usize;
                }
            }
        }
        println!("lines: {free} points free of them, {on} on them");
        assert!(free > 20_000 && on > 5_000);
    }
    #[test]
    fn a_sheet_keeps_what_did_not_change() {
        let (a, b, c) = (fill("a", [0.0; 4], [0.0; 4]), fill("b", [0.0; 4], [0.0; 4]), fill("c", [0.0; 4], [0.0; 4]));
        let list =
            [vec![a.clone(), b.clone()], vec![a.clone(), b.clone()], vec![c.clone(), a.clone(), b.clone()], vec![c, b]];
        let mut s = Sheet::new(&list[0]);
        let mut seen = vec![(s.marks.clone(), s.version)];
        for l in &list[1..] {
            s.turn(l);
            seen.push((s.marks.clone(), s.version));
        }
        assert_eq!(seen, [(vec![0, 1], 0), (vec![0, 1], 0), (vec![2, 0, 1], 1), (vec![2, 1], 2)]);
    }
    #[test]
    fn a_thick_line_covers_what_lies_in_it() {
        let bar =
            |ends: [P; 2], w: f64| Op { kind: OpKind::Stroke, width: Some(w), ..shape(vec![ends.to_vec()], false) };
        let flat = bar([[0.0, 100.0], [300.0, 100.0]], 60.0);
        assert!(in_line(&flat, [20.0, 75.0, 200.0, 50.0]));
        assert!(!in_line(&flat, [20.0, 65.0, 200.0, 50.0]), "over its edge");
        assert!(!in_line(&flat, [250.0, 75.0, 80.0, 50.0]), "over its end");
        assert!(!in_line(&Op { width: None, ..flat.clone() }, [20.0, 75.0, 200.0, 50.0]));
        let mut r = Rng(12);
        let mut yes = 0;
        for round in 0..3000 {
            let mut p = || [r.range(0.0, 300.0), r.range(0.0, 300.0)];
            let (a, b, at) = (p(), p(), p());
            let (w, size) = (r.range(5.0, 150.0), [r.range(2.0, 60.0), r.range(2.0, 60.0)]);
            let q = [at[0], at[1], size[0], size[1]];
            if !in_line(&bar([a, b], w), q) {
                continue;
            }
            yes += 1;
            let d = [b[0] - a[0], b[1] - a[1]];
            for _ in 0..40 {
                let c = [q[0] + q[2] * r.unit(), q[1] + q[3] * r.unit()];
                let t = ((c[0] - a[0]) * d[0] + (c[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]);
                let far = (c[0] - a[0] - t * d[0]).hypot(c[1] - a[1] - t * d[1]);
                assert!((0.0..=1.0).contains(&t) && far <= w / 2.0, "round {round}: {c:?}");
            }
        }
        assert!(yes > 100, "{yes}");
    }

    /// The slow second method: a grid of points, each asked how far it is from every line and how often a ring goes round it.
    #[test]
    fn prop_the_most_area_is_never_too_small() {
        let mut r = Rng(31);
        let (mut close, mut lines) = (0, 0);
        for round in 0..300 {
            let line = r.below(2) == 0;
            let rings: Vec<Vec<P>> = (0..1 + r.below(3))
                .map(|_| {
                    let c = [r.range(0.0, 200.0), r.range(0.0, 200.0)];
                    let n = if line { 2 + r.below(3) } else { 3 + r.below(9) };
                    (0..n).map(|_| [c[0] + r.range(-60.0, 60.0), c[1] + r.range(-60.0, 60.0)]).collect()
                })
                .collect();
            let mut o = shape(rings.clone(), !line && r.below(2) == 0);
            let wide = r.range(0.5, 9.0);
            if line {
                (o.kind, o.width) = (OpKind::Stroke, Some(wide));
            }
            let at = [r.range(0.0, 100.0), r.range(0.0, 100.0), r.range(20.0, 100.0), r.range(20.0, 100.0)];
            let of = Outline::new(&o);
            let most = of.most_area(at);
            let n = 120;
            let mut hit = 0;
            for i in 0..n * n {
                let u = [(i % n) as f64 + 0.5, (i / n) as f64 + 0.5].map(|k| k / n as f64);
                let p = [at[0] + at[2] * u[0], at[1] + at[3] * u[1]];
                let near = |w: &[P]| {
                    let (a, d) = (w[0], [w[1][0] - w[0][0], w[1][1] - w[0][1]]);
                    let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]);
                    let t = t.clamp(0.0, 1.0);
                    (p[0] - a[0] - t * d[0]).hypot(p[1] - a[1] - t * d[1]) <= wide / 2.0
                };
                hit += if line { rings.iter().any(|r| r.windows(2).any(near)) } else { of.has(p) } as usize;
            }
            let (true_area, whole) = (hit as f64 / (n * n) as f64 * at[2] * at[3], at[2] * at[3]);
            assert!(most <= whole && most >= true_area - 0.004 * whole, "round {round}: {most} for {true_area}");
            lines += line as usize;
            close += (hit > 0 && most < 0.9 * whole) as usize;
        }
        println!("most area: {lines} lines, {close} of 300 say something");
        assert!(lines > 100 && close > 80, "{lines} {close}");
        // one triangle: its area and a strip along its edges
        let o = shape(vec![vec![[10.0, 10.0], [110.0, 10.0], [10.0, 110.0]]], false);
        let got = Outline::new(&o).most_area([0.0, 0.0, 200.0, 200.0]);
        assert!((5000.0..5000.0 + 350.0).contains(&got), "{got}");
        assert!(
            (cut_area(&[[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]], [1.0, 1.0, 10.0, 2.0]) - 6.0).abs() < 1e-12
        );
    }

    /// The slow second method: ask a fine grid of points one by one.
    #[test]
    fn prop_tiles_agree_with_single_points() {
        let mut r = Rng(20);
        let (mut full, mut crossed, mut left) = (0, 0, 0.0f64);
        for round in 0..400 {
            let n = 1 + r.below(3);
            let rings: Vec<Vec<P>> = (0..n)
                .map(|_| {
                    let (c, big, k) =
                        ([r.range(100.0, 300.0), r.range(100.0, 300.0)], r.range(20.0, 190.0), 3 + r.below(40));
                    let rough = r.below(2) == 0;
                    (0..k)
                        .map(|i| {
                            let a = i as f64 / k as f64 * std::f64::consts::TAU;
                            let d = if rough { big * r.range(0.3, 1.0) } else { big };
                            [c[0] + d * a.cos(), c[1] + d * a.sin()]
                        })
                        .collect()
                })
                .collect();
            let o = shape(rings.clone(), r.below(2) == 0);
            let at = [r.range(0.0, 250.0), r.range(0.0, 250.0), r.range(5.0, 150.0), r.range(5.0, 150.0)];
            let t = Outline::new(&o).tiles(at, 96);
            // the tiles do not overlap, and lie in the rectangle
            let sum: f64 = t.iter().map(|t| t.0[2] * t.0[3]).sum();
            assert!(sum <= at[2] * at[3] * (1.0 + 1e-9), "round {round}");
            for _ in 0..300 {
                let p = [at[0] + at[2] * r.unit(), at[1] + at[3] * r.unit()];
                // turns by angles: another way than counting crossings
                let turn = |ring: &Vec<P>| -> f64 {
                    (0..ring.len())
                        .map(|i| {
                            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                            let (u, v) = ([a[0] - p[0], a[1] - p[1]], [b[0] - p[0], b[1] - p[1]]);
                            (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1])
                        })
                        .sum()
                };
                let turns = (rings.iter().map(turn).sum::<f64>() / std::f64::consts::TAU).round() as i32;
                let is_in = if o.evenodd { turns.rem_euclid(2) == 1 } else { turns != 0 };
                let of = t.iter().find(|t| {
                    let q = t.0;
                    q[0] <= p[0] && p[0] <= x1(q) && q[1] <= p[1] && p[1] <= y1(q)
                });
                match of {
                    Some((_, true)) => assert!(is_in, "round {round}: {p:?} lies in a full tile"),
                    None => assert!(!is_in, "round {round}: {p:?} lies in no tile"),
                    _ => {}
                }
            }
            match covers(&o, at) {
                Some(true) => assert_eq!(t, vec![(at, true)], "round {round}"),
                Some(false) => assert!(!(t.len() == 1 && t[0].1 && t[0].0 == at), "round {round}"),
                None => {}
            }
            full += t.iter().filter(|t| t.1).count();
            crossed += t.iter().filter(|t| !t.1).count();
            left = left.max(t.iter().filter(|t| !t.1).map(|t| t.0[2] * t.0[3]).sum::<f64>() / (at[2] * at[3]));
        }
        println!("shape tiles: {full} covered, {crossed} crossed");
        assert!(full > 1000 && crossed > 1000);
    }
}
