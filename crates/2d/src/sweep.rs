//! A line that runs over a list of rectangles from left to right, and knows at each place which of them it crosses. With
//! many rectangles, few of them cross it at one time, and only those are looked at.
use crate::geom::{x1, y1};
use film_core::model::Rect;

/// The upper (step 1) or lower (step -1) edge of the rectangle number `of` in a list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    pub y: f64,
    pub step: i32,
    pub of: usize,
}

/// A whole number for each float, in the same order: such numbers are quick to sort.
fn rank(x: f64) -> i64 {
    let b = x.to_bits() as i64;
    b ^ (((b >> 63) as u64) >> 1) as i64
}
/// The numbers from 0 to n in the order of f, and in their own order where f is equal.
fn order(n: usize, f: impl Fn(u32) -> f64) -> Vec<u32> {
    let mut v: Vec<(i64, u32)> = (0..n as u32).map(|i| (rank(f(i)), i)).collect();
    v.sort_unstable();
    v.into_iter().map(|x| x.1).collect()
}

pub struct Sweep {
    /// of all rectangles, from top to bottom
    edges: Vec<Edge>,
    /// for each rectangle: left, right, and the places of its two edges
    sides: Vec<(f64, f64, [u32; 2])>,
    /// the rectangles in the order in which the line comes to them, and in which it leaves them
    coming: Vec<u32>,
    going: Vec<u32>,
    came: usize,
    went: usize,
    /// places of the edges that the line crosses, in order
    on: Vec<u32>,
}
impl Sweep {
    pub fn new(rects: impl Iterator<Item = Rect>) -> Sweep {
        let rects: Vec<Rect> = rects.collect();
        let mut sides: Vec<(f64, f64, [u32; 2])> = rects.iter().map(|r| (r[0], x1(*r), [0; 2])).collect();
        // two for each rectangle, its upper edge and its lower one
        let place = |k: u32| (rects[k as usize / 2], k.is_multiple_of(2));
        let height = |k: u32| if place(k).1 { place(k).0[1] } else { y1(place(k).0) };
        let mut edges = Vec::with_capacity(2 * rects.len());
        for k in order(2 * rects.len(), height) {
            let (of, upper) = (k as usize / 2, k % 2 == 0);
            sides[of].2[!upper as usize] = edges.len() as u32;
            edges.push(Edge { y: height(k), step: if upper { 1 } else { -1 }, of });
        }
        let coming = order(rects.len(), |i| sides[i as usize].0);
        let going = order(rects.len(), |i| sides[i as usize].1);
        Sweep { edges, sides, coming, going, came: 0, went: 0, on: Vec::new() }
    }
    /// Moves the line to x, which must not be less than before.
    pub fn go(&mut self, x: f64) {
        while let Some(i) = self.coming.get(self.came).filter(|i| self.sides[**i as usize].0 <= x) {
            for k in self.sides[*i as usize].2 {
                let at = self.on.partition_point(|o| *o < k);
                self.on.insert(at, k);
            }
            self.came += 1;
        }
        while let Some(i) = self.going.get(self.went).filter(|i| self.sides[**i as usize].1 < x) {
            for k in self.sides[*i as usize].2 {
                if let Ok(at) = self.on.binary_search(&k) {
                    self.on.remove(at);
                }
            }
            self.went += 1;
        }
    }
    /// The upper and lower edges of the rectangles that the line crosses, from top to bottom.
    pub fn edges(&self) -> impl Iterator<Item = Edge> + '_ {
        self.on.iter().map(|k| self.edges[*k as usize])
    }
}

/// The left and right sides of all these rectangles, in order, each once: between two of them nothing begins or ends.
pub fn strips(rects: impl Iterator<Item = Rect>) -> Vec<f64> {
    let xs: Vec<f64> = rects.flat_map(|r| [r[0], x1(r)]).collect();
    let mut sorted: Vec<f64> = order(xs.len(), |i| xs[i as usize]).into_iter().map(|i| xs[i as usize]).collect();
    sorted.dedup();
    sorted
}

#[cfg(test)]
mod tests {
    use super::*;
    use film_core::testkit::Rng;

    /// The slow second method: every rectangle is asked at every place.
    #[test]
    fn prop_the_line_crosses_what_it_should() {
        let mut r = Rng(5);
        let mut crossed = 0;
        for round in 0..300 {
            let snap = |x: f64| if round % 2 == 0 { (x / 20.0).round() * 20.0 } else { x };
            let rects: Vec<Rect> =
                (0..r.below(40)).map(|_| [0, 1, 2, 3].map(|i| snap(r.range([0.0, 0.0, 1.0, 1.0][i], 200.0)))).collect();
            let xs = strips(rects.iter().copied());
            let mut s = Sweep::new(rects.iter().copied());
            for x in xs.windows(2).map(|w| (w[0] + w[1]) / 2.0) {
                s.go(x);
                let mut want: Vec<(f64, usize, i32)> = Vec::new();
                for (i, q) in rects.iter().enumerate().filter(|(_, q)| q[0] <= x && x <= x1(**q)) {
                    want.extend([(q[1], i, 1), (y1(*q), i, -1)]);
                }
                let got: Vec<Edge> = s.edges().collect();
                assert!(got.windows(2).all(|w| w[0].y <= w[1].y), "round {round}");
                crossed += got.len();
                let mut got: Vec<_> = got.iter().map(|e| (e.y, e.of, e.step)).collect();
                let by = |a: &(f64, usize, i32), b: &(f64, usize, i32)| {
                    a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(b.2.cmp(&a.2))
                };
                got.sort_by(by);
                want.sort_by(by);
                assert_eq!(got, want, "round {round}");
            }
        }
        assert!(crossed > 10_000);
    }
}
