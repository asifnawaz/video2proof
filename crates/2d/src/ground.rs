//! What a text is read against: the layers under it and over it, cell by cell. text.contrast and text.overlap stand on it.
use crate::{
    geom::*,
    legible::{is_text, one_text, string},
    shape::{in_line, Sheet},
    sweep::{strips, Sweep},
};
use film_core::{
    color::{contrast_range, paint_range, Range},
    film::Film,
    model::{Op, OpKind, Paint, Rect},
};

/// Crossed tiles along the outline of one shape under one text.
const TILES: usize = 64;

/// The colours and the alpha that a paint has inside r. Along a straight gradient only a part of it lies there.
pub fn paint_in(p: Option<&Paint>, r: Rect) -> (Range, (f64, f64)) {
    let Some(Paint::Linear { linear: [ax, ay, bx, by], stops }) = p else { return paint_range(p) };
    let (dx, dy) = (bx - ax, by - ay);
    let long = dx * dx + dy * dy;
    if long <= 0.0 || stops.is_empty() {
        // a gradient of no length paints nothing
        let (c, a) = paint_range(p);
        return (c, (0.0, a.1));
    }
    let at = |x: f64, y: f64| ((x - ax) * dx + (y - ay) * dy) / long;
    let ends = [at(r[0], r[1]), at(x1(r), r[1]), at(r[0], y1(r)), at(x1(r), y1(r))];
    let (lo, hi) = ends.iter().fold((f64::MAX, f64::MIN), |m, t| (m.0.min(*t), m.1.max(*t)));
    let one = |c: [f64; 4]| (Range::exact([c[0], c[1], c[2]]), (c[3], c[3]));
    let both = |a: (Range, (f64, f64)), b: (Range, (f64, f64))| {
        (a.0.join(b.0), (f64::min(a.1 .0, b.1 .0), f64::max(a.1 .1, b.1 .1)))
    };
    let (first, last) = (stops[0], stops[stops.len() - 1]);
    let mut all = Vec::new();
    if lo <= first.0 {
        all.push(one(first.1));
    }
    if hi >= last.0 {
        all.push(one(last.1));
    }
    for w in stops.windows(2) {
        let ((t0, c0), (t1, c1)) = (w[0], w[1]);
        let (a, b) = (lo.max(t0), hi.min(t1));
        if a > b {
            continue;
        }
        let mix = |t: f64| {
            let u = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
            [0, 1, 2, 3].map(|i| c0[i] + (c1[i] - c0[i]) * u)
        };
        let (p, q) = (mix(a), mix(b));
        if c0[3] == c1[3] {
            all.push(both(one(p), one(q)));
        } else {
            // where the alpha changes too, programs mix the colours in two ways; both stay between the stops
            let (c, _) = both(one(c0), one(c1));
            all.push((c, (p[3].min(q[3]), p[3].max(q[3]))));
        }
        if t0 == t1 {
            all.push(both(one(c0), one(c1)));
        }
    }
    all.into_iter().reduce(both).unwrap_or_else(|| paint_range(p))
}

/// What a layer painted before the text does to the colour of a cell that it lies on.
#[derive(Clone, Copy)]
enum Ground {
    /// it covers the cell with one known range of colours, and nothing under it matters
    New(Range),
    /// it may leave bits of what was there
    Join(Range),
    /// it lets what was there shine through, by an alpha in this range; true: it covers the cell wholly
    Mix(Range, (f64, f64), bool),
    /// nothing is known of the cell any more
    Any,
}
impl Ground {
    /// whole: the shape of the layer covers all of the cell
    fn of(o: &Op, ink: Rect, whole: bool) -> Ground {
        if !normal(o) || o.inexact {
            return Ground::Any;
        }
        let (c, a) = paint_in(o.paint.as_ref(), ink);
        let al = (o.alpha * a.0, o.alpha * a.1);
        match (al == (1.0, 1.0), whole) {
            (true, true) => Ground::New(c),
            (true, false) => Ground::Join(c),
            (false, _) => Ground::Mix(c, al, whole),
        }
    }
    fn lay(&self, g: Range) -> Range {
        match self {
            Ground::New(c) => *c,
            Ground::Join(c) => g.join(*c),
            Ground::Mix(c, al, true) => c.over(*al, g),
            Ground::Mix(c, al, false) => g.join(c.over(*al, g)),
            Ground::Any => Range::ANY,
        }
    }
    /// what lies under this layer does not matter
    fn resets(&self) -> bool {
        matches!(self, Ground::New(_) | Ground::Any)
    }
}

/// Where the letters of one text are, and what else is drawn there.
pub struct Place {
    /// the part of the frame that the letters take up, as rectangles. Turned text has its own four corners
    ink: Vec<Rect>,
    all: Rect,
    /// everything that is drawn and whose box meets that of the letters, in order; the text itself too
    near: Vec<usize>,
}
impl Place {
    /// None: the text is not in the frame.
    pub fn of(film: &Film, sheet: &Sheet, oi: usize) -> Option<Place> {
        let frame = [0.0, 0.0, film.header.size[0], film.header.size[1]];
        let r = region(&sheet.ops[oi]).and_then(|r| meet(r, frame))?;
        let t: Vec<Rect> = sheet.shape(oi).tiles(r, 32).into_iter().filter(|t| t.1).map(|t| t.0).collect();
        let ink = if t.is_empty() { vec![r] } else { t };
        let all = ink.iter().copied().reduce(join)?;
        // the place first: most things in a full frame are elsewhere
        let here = |o: &Op| region(o).is_some_and(|r| meet(r, all).is_some()) && drawn(o);
        let near = sheet.ops.iter().enumerate().filter(|(_, o)| here(o)).map(|(i, _)| i).collect();
        Some(Place { ink, all, near })
    }
    /// Equal for two samples in which the text and all that is near it are the same, in the same order.
    pub fn key(&self, sheet: &Sheet, oi: usize) -> Vec<u32> {
        let own = self.near.iter().position(|i| *i == oi).map_or(u32::MAX, |k| k as u32);
        [sheet.mark(oi), own].into_iter().chain(self.near.iter().map(|i| sheet.mark(*i))).collect()
    }
    fn under(&self, oi: usize) -> impl DoubleEndedIterator<Item = usize> + '_ {
        self.near.iter().copied().filter(move |i| *i < oi)
    }
    fn over(&self, oi: usize) -> impl DoubleEndedIterator<Item = usize> + '_ {
        self.near.iter().copied().filter(move |i| *i > oi)
    }
}

/// Layers painted later over a part of the ink, or with gaps, that let a known share of light through. Where one lies, the
/// letter and what is around it are each as before or tinted.
fn tints(sheet: &Sheet, at: &Place, oi: usize) -> Vec<(usize, Range, (f64, f64))> {
    let tint = |i: usize| {
        let o = &sheet.ops[i];
        if !normal(o) || o.inexact || o.paint.is_none() {
            return None;
        }
        let al = alpha_in(o, at.all);
        let here = al.0 < 0.999 && veil(sheet, i, at.all).is_none() && comes_near(sheet, i, at.all);
        here.then(|| (i, paint_in(o.paint.as_ref(), at.all).0, al))
    };
    at.over(oi).filter_map(tint).collect()
}
/// Can any of the operation lie in r? Asked of its outline, not of its box: a frame around the letters is not near them.
fn comes_near(sheet: &Sheet, i: usize, r: Rect) -> bool {
    let o = &sheet.ops[i];
    region(o).and_then(|q| meet(q, r)).is_some_and(|q| o.inexact || !normal(o) || sheet.shape(i).meets(q))
}
fn tinted(x: Range, by: &[(usize, Range, (f64, f64))]) -> Range {
    by.iter().fold(x, |x, (_, c, a)| x.join(c.over(*a, x)))
}

/// What the layers painted after the text do to a cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Later {
    Clear,
    /// solid things hide parts of it, and what they leave is seen as before; or known colours tint parts of it
    Bits,
    /// something changes its colours in a way that is not known
    Murk,
    Hidden,
}

fn normal(o: &Op) -> bool {
    o.blend.as_deref().is_none_or(|b| b == "normal")
}
fn area_kind(o: &Op) -> bool {
    matches!(o.kind, OpKind::Fill | OpKind::Image)
}
fn alpha_in(o: &Op, r: Rect) -> (f64, f64) {
    let (_, a) = paint_in(o.paint.as_ref(), r);
    (o.alpha * a.0, o.alpha * a.1)
}
fn rgb(o: &Op) -> Option<[f64; 3]> {
    match o.paint {
        Some(Paint::Solid(c)) => Some([c[0], c[1], c[2]]),
        _ => None,
    }
}
/// A text under a text that says nothing about its ground: the same text drawn again (a shadow, an outline, the spoken word
/// of a line), a neighbour in a word, or text of the same colour, which can only collide with it, and that is text.overlap.
fn no_ground(under: &Op, o: &Op) -> bool {
    // a copy with an effect that is not known may be an outline, and the letters stand on that
    is_text(under) && !under.inexact && (one_text(under, o) || (rgb(under).is_some() && rgb(under) == rgb(o)))
}
/// A layer painted later that lies over all of the ink and lets a known share of light through: it changes the letters and
/// what is under them alike.
fn veil(sheet: &Sheet, i: usize, ink: Rect) -> Option<(Range, (f64, f64))> {
    let o = &sheet.ops[i];
    if !area_kind(o) || !normal(o) || o.inexact || o.paint.is_none() {
        return None;
    }
    if !region(o).is_some_and(|r| holds(r, ink)) {
        return None;
    }
    let al = alpha_in(o, ink);
    (al.1 < 0.999 && sheet.shape(i).covers(ink) == Some(true)).then(|| (paint_in(o.paint.as_ref(), ink).0, al))
}
/// The part of its light that a text keeps under the veils over it.
pub fn light_left(sheet: &Sheet, oi: usize, ink: Rect) -> f64 {
    let over = (oi + 1..sheet.ops.len()).filter(|i| area_kind(&sheet.ops[*i]) && drawn(&sheet.ops[*i]));
    over.filter_map(|i| veil(sheet, i, ink)).map(|v| 1.0 - v.1 .1).product()
}
fn later_of(o: &Op, r: Rect) -> Later {
    if !normal(o) || o.inexact || o.paint.is_none() {
        Later::Murk
    } else if alpha_in(o, r).0 >= 0.999 && area_kind(o) {
        Later::Hidden
    } else {
        Later::Bits
    }
}

/// A set of numbers from 0 up, as bits.
struct Bits(Vec<u64>);
impl Bits {
    fn new(n: usize) -> Bits {
        Bits(vec![0; n.div_ceil(64)])
    }
    fn flip(&mut self, i: usize) {
        self.0[i / 64] ^= 1 << (i % 64);
    }
    fn has(&self, i: usize) -> bool {
        self.0[i / 64] >> (i % 64) & 1 == 1
    }
    /// the largest number that is in both sets
    fn last_common(&self, o: &Bits) -> Option<usize> {
        let w = (0..self.0.len()).rev().find(|w| self.0[*w] & o.0[*w] != 0)?;
        Some(w * 64 + 63 - (self.0[w] & o.0[w]).leading_zeros() as usize)
    }
    /// calls f with every number of the set that is at least from, in rising order
    fn each_from(&self, from: usize, mut f: impl FnMut(usize)) {
        for w in from / 64..self.0.len() {
            let mut b = self.0[w];
            if w == from / 64 {
                b &= u64::MAX << (from % 64);
            }
            while b != 0 {
                f(w * 64 + b.trailing_zeros() as usize);
                b &= b - 1;
            }
        }
    }
}

/// The colour of the frame before anything is drawn.
fn base(film: &Film) -> Range {
    match film.header.background {
        Some(b) if b[3] >= 1.0 => Range::exact([b[0], b[1], b[2]]),
        Some(b) => Range::exact([b[0], b[1], b[2]]).over((b[3], b[3]), Range::ANY),
        None => Range::ANY,
    }
}
type Pieces<T> = Vec<(T, Rect)>;
/// The layers under the text and over it, each cut to a part of the ink and into tiles that its shape covers or crosses.
fn layers(sheet: &Sheet, at: &Place, oi: usize, ink: Rect) -> (Pieces<Ground>, Pieces<Later>) {
    let own = &sheet.ops[oi];
    let mut under = Vec::new();
    for i in at.under(oi) {
        let o = &sheet.ops[i];
        let Some(r) = region(o).and_then(|r| meet(r, ink)) else { continue };
        if no_ground(o, own) {
            continue;
        }
        if !normal(o) {
            // a blend that is not known may change the ground anywhere
            under.push((Ground::Any, ink));
        } else if o.inexact {
            under.push((Ground::Any, r));
        } else {
            // the letters of a text leave gaps, and a line covers only what lies within its width
            // asked only where it is as wide as the text is high: a thinner one can never hold it
            let line =
                o.rings.is_some() && o.kind == OpKind::Stroke && o.width.is_some_and(|w| w >= ink[2].min(ink[3]));
            let (full, part) = (Ground::of(o, ink, area_kind(o) || line), Ground::of(o, ink, false));
            let tiles = if line && in_line(o, r) { vec![(r, true)] } else { sheet.shape(i).tiles(r, TILES) };
            let whole = |t: Rect, w: bool| w || (line && in_line(o, t));
            under.extend(tiles.into_iter().map(|(t, w)| (if whole(t, w) { full } else { part }, t)));
        }
    }
    let mut over = Vec::new();
    for i in at.over(oi) {
        let o = &sheet.ops[i];
        let Some(r) = region(o).and_then(|r| meet(r, ink)) else { continue };
        if veil(sheet, i, ink).is_some() {
            continue;
        }
        let k = later_of(o, r);
        if !normal(o) {
            over.push((k, ink));
        } else if o.inexact {
            over.push((k, r));
        } else {
            let part = if k == Later::Hidden { Later::Bits } else { k };
            over.extend(sheet.shape(i).tiles(r, TILES).into_iter().map(|(t, whole)| (if whole { k } else { part }, t)));
        }
    }
    (under, over)
}

/// Calls cell(area, colours under it, what later layers do to it) for each cell of ink. The ink is cut into strips
/// along the left and right edges of all layers, and each strip along the upper and lower edges of the layers that cross
/// it. From one cell to the next only the layers with an edge between them change. The colours are worked out only where they
/// matter (None elsewhere): under a layer that hides the cell or changes it in an unknown way they do not.
fn ground(
    film: &Film,
    sheet: &Sheet,
    at: &Place,
    oi: usize,
    ink: Rect,
    mut cell: impl FnMut(f64, Option<Range>, Later),
) {
    let base = base(film);
    let (mut layers, later) = layers(sheet, at, oi, ink);
    // what lies under a layer that covers all of the ink does not matter
    if let Some(k) = layers.iter().rposition(|l| l.0.resets() && l.1 == ink) {
        layers.drain(..k);
    }
    let xs = strips([ink].into_iter().chain(layers.iter().map(|l| l.1)).chain(later.iter().map(|l| l.1)));
    let (mut under, mut over) = (Sweep::new(layers.iter().map(|l| l.1)), Sweep::new(later.iter().map(|l| l.1)));
    let mut resets = Bits::new(layers.len());
    for (i, _) in layers.iter().enumerate().filter(|(_, l)| l.0.resets()) {
        resets.flip(i);
    }
    // layers whose place in the order counts, other than those that reset
    let mut mixes = Bits::new(layers.len());
    for (i, _) in layers.iter().enumerate().filter(|(_, l)| matches!(l.0, Ground::Mix(..))) {
        mixes.flip(i);
    }
    let bottom = y1(ink);
    let mut clear: Vec<(f64, f64, Later)> = Vec::new();
    let mut on = Bits::new(layers.len());
    for xw in xs.windows(2) {
        let (cx, wide) = ((xw[0] + xw[1]) / 2.0, xw[1] - xw[0]);
        // the later layers first: they leave the parts of the strip where the ground matters
        clear.clear();
        let (mut count, mut y) = ([0i32; 4], ink[1]);
        over.go(cx);
        for (to, e) in over.edges().map(|e| (e.y.min(bottom), Some(e))).chain([(bottom, None)]) {
            if to > y {
                let top = [Later::Hidden, Later::Murk, Later::Bits].into_iter().find(|k| count[*k as usize] > 0);
                match top.unwrap_or(Later::Clear) {
                    k @ (Later::Clear | Later::Bits) => clear.push((y, to, k)),
                    k => cell(wide * (to - y), None, k),
                }
                y = to;
            }
            if let Some(e) = e {
                count[later[e.of].0 as usize] += e.step;
            }
        }
        if clear.is_empty() {
            continue;
        }
        on.0.fill(0);
        // the colours of the cell, and the lowest layer that they depend on; None: to be worked out
        let mut known: Option<(Range, usize)> = None;
        under.go(cx);
        let mut edges = under.edges().peekable();
        for &(from, end, k) in &clear {
            let mut y = from;
            while y < end {
                while let Some(e) = edges.next_if(|e| e.y <= y) {
                    on.flip(e.of);
                    let Some((g, low)) = known.filter(|k| e.of >= k.1) else { continue };
                    // a range that only joins widens the colours by itself, whatever the order; when it goes, they stay as
                    // they are if it lies inside of them
                    let alone = !on.last_common(&mixes).is_some_and(|m| m >= low);
                    known = match &layers[e.of].0 {
                        Ground::Join(c) if alone && on.has(e.of) => Some((g.join(*c), low)),
                        Ground::Join(c) if alone && (0..3).all(|k| c.lo[k] > g.lo[k] && c.hi[k] < g.hi[k]) => known,
                        _ => None,
                    };
                }
                let to = edges.peek().map_or(end, |e| e.y.min(end));
                let (g, _) = *known.get_or_insert_with(|| {
                    let low = on.last_common(&resets).unwrap_or(0);
                    let mut g = base;
                    on.each_from(low, |i| g = layers[i].0.lay(g));
                    (g, low)
                });
                cell(wide * (to - y), Some(g), k);
                y = to;
            }
        }
    }
}
/// What the cells under one text say, as shares of its ink box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reads {
    /// the best case of the cell is under the limit
    pub sure: f64,
    /// the worst case of the cell is under the limit
    pub possible: f64,
    /// the best case is under the info limit
    pub soft: f64,
    /// the best ratio among the cells that are sure, and among those that are soft
    pub best_sure: f64,
    pub best_soft: f64,
    /// where a letter differs from its ground by enough to be noticed: for certain, and at most
    pub seen: (f64, f64),
    /// all colours under it, where nothing hides it; None too when it was settled without looking at every cell
    pub under: Option<Range>,
}
impl Reads {
    pub const WELL: Reads =
        Reads { sure: 0.0, possible: 0.0, soft: 0.0, best_sure: 0.0, best_soft: 0.0, seen: (1.0, 1.0), under: None };
    const UNKNOWN: Reads = Reads { possible: 1.0, seen: (0.0, 1.0), ..Reads::WELL };
}

/// An outline this wide or wider, as a share of the font size, runs around every letter and is what the letter is read against.
const OUTLINE: f64 = 0.04;
/// The colours of an outline drawn around the letters of this text, under them or over their rims.
fn outline_of(sheet: &Sheet, at: &Place, oi: usize) -> Option<Range> {
    let (o, ink) = (&sheet.ops[oi], at.all);
    let px = o.text.as_ref()?.px;
    let around = |p: &&Op| {
        is_text(p)
            && string(p) == string(o)
            && p.width.is_some_and(|w| w / 2.0 >= OUTLINE * px)
            && normal(p)
            && !p.inexact
            && alpha_in(p, ink).0 >= 0.999
            && one_text(p, o)
            && region(p).is_some_and(|r| holds(r, ink))
    };
    let p = at.near.iter().filter(|i| **i != oi).map(|i| &sheet.ops[*i]).find(around)?;
    o.width.is_none().then(|| paint_in(p.paint.as_ref(), ink).0)
}

/// With more things than this over and under one text it is not worked out how it reads: the work grows with the square of it.
const CROWD: usize = 500;
fn crowded(at: &Place) -> bool {
    at.near.len() > CROWD + 1
}

/// Up to this contrast a letter has practically the luminance of its ground, and up to so many codes in each channel its
/// colour: two colours can have one luminance and still be told apart.
const SAME_RATIO: f64 = 1.05;
const SAME_CODES: f64 = 8.0;

/// The colours of a text, and what the layers over it do to them and to its ground alike.
struct Look {
    colour: Range,
    alpha: (f64, f64),
    veils: Vec<(Range, (f64, f64))>,
    /// with the number of each layer
    tints: Vec<(usize, Range, (f64, f64))>,
}
impl Look {
    fn of(sheet: &Sheet, at: &Place, oi: usize, full: bool) -> Look {
        let o = &sheet.ops[oi];
        let (colour, a) = paint_in(o.paint.as_ref(), at.all);
        let alpha = if full { (1.0, 1.0) } else { (o.alpha * a.0, o.alpha * a.1) };
        let veils = at.over(oi).filter_map(|i| veil(sheet, i, at.all)).collect();
        Look { colour, alpha, veils, tints: tints(sheet, at, oi) }
    }
    fn through(&self, x: Range) -> Range {
        self.veils.iter().fold(x, |x, (c, a)| c.over(*a, x))
    }
    /// Is a letter told from this ground at all, for certain and possibly? r: its contrast, from worst to best.
    fn noticed(&self, g: Range, r: (f64, f64)) -> (bool, bool) {
        let (t, g) = (self.through(self.colour.over(self.alpha, g)), self.through(g));
        let least = |i: usize| (t.lo[i] - g.hi[i]).max(g.lo[i] - t.hi[i]);
        let most = |i: usize| (t.hi[i] - g.lo[i]).max(g.hi[i] - t.lo[i]);
        let any = |by: &dyn Fn(usize) -> f64| (0..3).any(|i| by(i) > SAME_CODES);
        (r.0 > SAME_RATIO || any(&least), r.1 > SAME_RATIO || any(&most))
    }
    /// The contrast on a ground, from worst to best.
    fn ratio(&self, g: Range, tint: bool) -> (f64, f64) {
        let by = if tint { &self.tints[..] } else { &[] };
        let (t, g) = (self.through(self.colour.over(self.alpha, g)), self.through(g));
        contrast_range(tinted(t, by).luminance(), tinted(g, by).luminance())
    }
}

/// A quick yes for most texts: is it seen, and does it reach the limit on every ground that any part of it can have? All
/// colours under it are put into one range, which holds the colours of every single cell, and a wider range only lowers the
/// worst contrast. So yes is certain, and then no cell has to be looked at; no says nothing.
pub fn reads_well(film: &Film, sheet: &Sheet, at: &Place, oi: usize, limit: f64) -> bool {
    let (ops, o) = (sheet.ops, &sheet.ops[oi]);
    if o.inexact || !normal(o) || crowded(at) || outline_of(sheet, at, oi).is_some() {
        return false;
    }
    let area = |r: Rect| r[2] * r[3];
    let mut hidden = 0.0;
    for i in at.over(oi) {
        match later_of(&ops[i], at.all) {
            Later::Murk if comes_near(sheet, i, at.all) => return false,
            Later::Hidden => hidden += region(&ops[i]).and_then(|r| meet(r, at.all)).map_or(0.0, area),
            _ => {}
        }
    }
    if hidden >= 0.999 * at.ink.iter().map(|r| area(*r)).sum::<f64>() {
        return false;
    }
    let look = Look::of(sheet, at, oi, false);
    // first by the boxes of what lies under it, and then, when that is not enough, by the outlines
    [false, true].into_iter().any(|closely| {
        let mut g = base(film);
        for i in at.under(oi).filter(|i| !no_ground(&ops[*i], o)) {
            let p = &ops[i];
            if closely && !comes_near(sheet, i, at.all) {
                continue;
            }
            g = match Ground::of(
                p,
                at.all,
                area_kind(p) && p.rings.is_none() && region(p).is_some_and(|r| holds(r, at.all)),
            ) {
                Ground::Any => Range::ANY,
                Ground::Mix(c, al, true) => g.join(c.over(al, g)),
                x => x.lay(g),
            };
        }
        look.ratio(g, !look.tints.is_empty()).0 >= limit
    })
}

/// How the text number oi reads against what is around its letters. full: as if it had an alpha of 1. None: it is not seen.
pub fn reads(film: &Film, sheet: &Sheet, oi: usize, limit: f64, info: f64, full: bool) -> Option<Reads> {
    reads_at(film, sheet, &Place::of(film, sheet, oi)?, oi, limit, info, full)
}
/// A ground, and whether a tint lies over it; its contrast from worst to best; whether it reads well without the tint;
/// and whether a letter is noticed on it, for certain and possibly.
type Same = ((Range, bool), (f64, f64), bool, (bool, bool));
/// The same, when its place is known. It depends on what is in the key of the place and on nothing else.
pub fn reads_at(film: &Film, sheet: &Sheet, at: &Place, oi: usize, limit: f64, info: f64, full: bool) -> Option<Reads> {
    let o = &sheet.ops[oi];
    if o.inexact || !normal(o) {
        // an effect on the text itself that was not written down: it may be anything
        return Some(Reads::UNKNOWN);
    }
    if crowded(at) {
        return Some(Reads::UNKNOWN);
    }
    let look = Look::of(sheet, at, oi, full);
    let edge = outline_of(sheet, at, oi).map(|e| {
        let r = contrast_range(look.through(look.colour).luminance(), look.through(e).luminance());
        look.alpha == (1.0, 1.0) && r.0 >= limit
    });
    let mut s = Reads { seen: (0.0, 0.0), ..Reads::WELL };
    // the share is of the whole ink box: what a solid layer hides cannot be hard to read, and a sliver left over is a sliver
    let (mut total, mut shows) = (0.0, false);
    // neighbouring cells often have the same ground, and the powers in a luminance are the slow part
    let mut last: Option<Same> = None;
    for piece in &at.ink {
        // cells that would read well but for a tint over a part of them
        let mut spoilt = 0.0;
        ground(film, sheet, at, oi, *piece, |area, g, later| {
            total += area;
            shows |= later != Later::Hidden;
            let Some(g) = g else {
                // under a later layer that is not known the cell is only possible, never sure
                let open = if later == Later::Murk { area } else { 0.0 };
                (s.possible, s.seen.1) = (s.possible + open, s.seen.1 + open);
                return;
            };
            s.under = Some(s.under.map_or(g, |u| u.join(g)));
            let key = (g, later == Later::Bits && !look.tints.is_empty());
            let (r, plain, seen) = match last {
                Some((of, r, plain, seen)) if of == key => (r, plain, seen),
                _ => {
                    let plain = look.ratio(g, false);
                    // tints only make both ranges wider, so what is under the limit without them stays there
                    let r = if key.1 && plain.0 >= limit { look.ratio(g, true) } else { plain };
                    (r, plain.0 >= limit, look.noticed(g, r))
                }
            };
            last = Some((key, r, plain, seen));
            // of a cell with bits of later things over it, how much is left is not known
            s.seen.0 += if seen.0 && later != Later::Bits { area } else { 0.0 };
            s.seen.1 += if seen.1 { area } else { 0.0 };
            if r.0 < limit {
                *(if plain { &mut spoilt } else { &mut s.possible }) += area;
            }
            // solid things over parts of the cell leave the rest as it is, but how much they leave is not known
            if later == Later::Bits {
                return;
            }
            if r.1 < limit {
                s.sure += area;
                s.best_sure = s.best_sure.max(r.1);
            }
            if r.1 < info {
                s.soft += area;
                s.best_soft = s.best_soft.max(r.1);
            }
        });
        // the tiles along a thin slanted line hold several times its area; no more is spoilt than the tints themselves cover
        if spoilt > 0.0 {
            let of = |i: usize| {
                region(&sheet.ops[i]).and_then(|r| meet(r, *piece)).map_or(0.0, |r| sheet.shape(i).most_area(r))
            };
            s.possible += spoilt.min(look.tints.iter().map(|t| of(t.0)).sum());
        }
    }
    if !shows || total <= 0.0 {
        return None;
    }
    match edge {
        Some(true) => return Some(Reads { under: s.under, ..Reads::WELL }),
        Some(false) => return Some(Reads { under: s.under, ..Reads::UNKNOWN }),
        None => {}
    }
    s.sure /= total;
    s.possible /= total;
    s.soft /= total;
    s.seen = (s.seen.0 / total, s.seen.1 / total);
    Some(s)
}

/// A layer in the words of a report.
fn called(o: &Op) -> String {
    let what = match (&o.id, &o.text, o.kind) {
        (Some(id), _, _) => return format!("\"{id}\""),
        (None, Some(t), _) => return format!("\"{}\"", t.string),
        (_, _, OpKind::Image) => "a picture",
        (_, _, OpKind::Stroke) => "a line",
        _ => "a shape",
    };
    what.to_string()
}

/// Why it cannot be said whether the text number oi reads well: the topmost thing that alone could make it hard to read.
pub fn why(film: &Film, sheet: &Sheet, oi: usize, limit: f64) -> String {
    let (ops, o) = (sheet.ops, &sheet.ops[oi]);
    if let Some(b) = o.blend.as_deref().filter(|b| *b != "normal") {
        return format!("its blend mode {b} is not calculated");
    }
    if o.inexact {
        return "it has a clip, a filter or another effect that is not in the film".into();
    }
    if o.text.as_ref().is_some_and(|t| t.halo) {
        return "its outline or its shadow may carry the letters".into();
    }
    let Some(at) = Place::of(film, sheet, oi) else { return "it is not seen".into() };
    let all = at.all;
    if crowded(&at) {
        return format!("more than {CROWD} things are drawn in its place, and that is more than this check works out");
    }
    if outline_of(sheet, &at, oi).is_some() {
        return "the outline around its letters is too close to their colour".into();
    }
    // only what comes to the letters themselves is a reason
    let near = |i: &usize| comes_near(sheet, *i, all);
    for i in at.over(oi).rev().filter(near) {
        let p = &ops[i];
        if veil(sheet, i, all).is_none() && later_of(p, all) == Later::Murk {
            let n = called(p);
            return if p.inexact || !normal(p) {
                format!("{n} is drawn over it with an effect that is not in the film")
            } else {
                format!("{n} is drawn over it, and what it shows is not in the film")
            };
        }
    }
    let (c, a) = paint_in(o.paint.as_ref(), all);
    let al = (o.alpha * a.0, o.alpha * a.1);
    let bad = |g: Range| contrast_range(c.over(al, g).luminance(), g.luminance()).0 < limit;
    // the solid thing under it that hides all that is further down
    let mut floor = None;
    // a thing nearer to it that lies under a part of it, or may
    let mut part = None;
    for i in at.under(oi).rev().filter(near).filter(|i| !no_ground(&ops[*i], o)) {
        let p = &ops[i];
        let n = called(p);
        if let Some(b) = p.blend.as_deref().filter(|b| *b != "normal") {
            return format!("the blend mode {b} of {n} under it is not calculated");
        }
        if p.inexact {
            return format!("{n} under it has a clip, a filter or another effect that is not in the film");
        }
        if p.paint.is_none() {
            return format!("{n} lies under it, and what it shows is not in the film");
        }
        let of = paint_in(p.paint.as_ref(), all).0;
        let solid = alpha_in(p, all).0 >= 0.999;
        let whole =
            area_kind(p) && region(p).is_some_and(|r| holds(r, all)) && sheet.shape(i).covers(all) == Some(true);
        if bad(of) {
            return if is_text(p) {
                format!("it runs over the letters of {n}")
            } else if of.lo != of.hi {
                format!("the colours of {n} under it change from place to place")
            } else {
                format!("it runs over the edge of {}", part.filter(|_| whole).unwrap_or(n))
            };
        }
        if solid && whole {
            floor = Some(n);
            break;
        }
        if !whole {
            part = part.or(Some(n));
        }
    }
    let tint = |i: &usize| {
        let p = &ops[*i];
        near(i) && veil(sheet, *i, all).is_none() && later_of(p, all) == Later::Bits && alpha_in(p, all).0 < 0.999
    };
    if let Some(i) = at.over(oi).rev().find(tint) {
        return format!("{} is drawn over a part of it and lets light through", called(&ops[i]));
    }
    if let Some(n) = floor {
        return format!("the colours over {n} are not known closely enough");
    }
    if film.header.background.is_none() {
        return "the film does not say what lies under it: draw a ground, or set background in the header".into();
    }
    "what lies under it changes from place to place".into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use film_core::{
        color::{contrast, luminance, over},
        model::Sample,
        testkit::*,
    };

    const SIZE: [f64; 2] = [600.0, 400.0];
    fn film(background: Option<[f64; 4]>, ops: &[Op]) -> Film {
        let mut m = Make::frames(SIZE, 10.0, 0.1, |_, t| Sample { ops: Some(ops.to_vec()), ..at(t) });
        m.header.background = background;
        m.build()
    }
    fn say(id: &str, s: &str, b: Rect, c: [f64; 3]) -> Op {
        Op { paint: Some(Paint::Solid([c[0], c[1], c[2], 1.0])), ..words(id, s, b) }
    }
    fn ring(b: Rect, n: usize) -> Vec<[f64; 2]> {
        let at = |i: usize| {
            let a = i as f64 / n as f64 * std::f64::consts::TAU;
            [b[0] + b[2] / 2.0 * (1.0 + a.cos()), b[1] + b[3] / 2.0 * (1.0 + a.sin())]
        };
        (0..n).map(at).collect()
    }

    /// The cells one by one: every piece of every layer is asked about every cell of one grid.
    fn slow(film: &Film, sheet: &Sheet, at: &Place, oi: usize) -> Vec<(f64, Option<Range>, Later)> {
        let ink = at.all;
        let (under, over) = layers(sheet, at, oi, ink);
        let (mut xs, mut ys) = (vec![ink[0], x1(ink)], vec![ink[1], y1(ink)]);
        for r in under.iter().map(|l| l.1).chain(over.iter().map(|l| l.1)) {
            xs.extend([r[0], x1(r)]);
            ys.extend([r[1], y1(r)]);
        }
        for v in [&mut xs, &mut ys] {
            v.sort_by(f64::total_cmp);
            v.dedup();
        }
        let inside = |r: Rect, x: f64, y: f64| r[0] <= x && x <= x1(r) && r[1] <= y && y <= y1(r);
        let mut cells = Vec::new();
        for xw in xs.windows(2) {
            for yw in ys.windows(2) {
                let (cx, cy) = ((xw[0] + xw[1]) / 2.0, (yw[0] + yw[1]) / 2.0);
                let g = under.iter().filter(|l| inside(l.1, cx, cy)).fold(base(film), |g, l| l.0.lay(g));
                let k = over.iter().filter(|l| inside(l.1, cx, cy)).map(|l| l.0).max().unwrap_or(Later::Clear);
                cells.push(((xw[1] - xw[0]) * (yw[1] - yw[0]), (k <= Later::Bits).then_some(g), k));
            }
        }
        cells
    }
    /// The area, and the area times each colour, for each kind of later layer: equal for equal cells, however they are cut.
    fn sums(cells: &[(f64, Option<Range>, Later)]) -> Vec<f64> {
        let mut s = vec![0.0; 4 * 7];
        for (a, g, k) in cells {
            let at = 7 * *k as usize;
            s[at] += a;
            for (i, c) in g.iter().flat_map(|g| g.lo.into_iter().chain(g.hi)).enumerate() {
                s[at + 1 + i] += a * c * c;
            }
        }
        s
    }
    #[test]
    fn prop_the_sweep_says_the_same_as_every_cell() {
        let mut r = Rng(4711);
        let (mut seen, mut quick, mut slow_ones) = ([0; 4], 0, 0);
        for round in 0..400 {
            let n = 2 + r.below(20);
            let snap = r.below(3) == 0;
            let ops: Vec<Op> = (0..n)
                .map(|i| {
                    // on a coarse raster many edges fall on each other
                    let mut at =
                        |a: f64, b: f64| if snap { (r.range(a, b) / 40.0).round() * 40.0 } else { r.range(a, b) };
                    let b = [at(0.0, 300.0), at(0.0, 200.0), at(40.0, 300.0), at(40.0, 200.0)];
                    // every second film has light letters on dark things, so that many read well
                    let is_text = r.below(5) < 2;
                    let ends = [(0.0, 255.0), if is_text { (200.0, 255.0) } else { (0.0, 60.0) }][round / 2 % 2];
                    let c = [0; 3].map(|_| r.range(ends.0, ends.1));
                    let a = if r.below(3) > 0 { 1.0 } else { r.range(0.2, 1.0) };
                    let mut o = if is_text {
                        say(&format!("t{i}"), &format!("line {i}"), b, c)
                    } else {
                        fill(&format!("f{i}"), b, [c[0], c[1], c[2], a])
                    };
                    match r.below(12) {
                        0 => o.blend = Some("multiply".into()),
                        1 => o.inexact = true,
                        2 => o.paint = None,
                        3 => {
                            let q = |k: f64| [c[0] * k, c[1] * k, c[2] * k, 1.0];
                            o.paint = Some(Paint::Range { range: [q(0.4), q(1.0)] })
                        }
                        4 => o.alpha = 0.6,
                        5 => o.clip = Some([100.0, 50.0, 200.0, 120.0]),
                        6 | 7 if o.kind == OpKind::Fill => o.rings = Some(vec![ring(b, 3 + r.below(30))]),
                        _ => {}
                    }
                    o
                })
                .collect();
            let f = film([Some([9.0, 9.0, 40.0, 1.0]), None][round % 2], &ops);
            for i in (0..n).filter(|i| is_text(&ops[*i])) {
                let sheet = Sheet::new(&ops);
                let Some(at) = Place::of(&f, &sheet, i) else { continue };
                // what is said at once holds for the full reading
                let full = reads(&f, &sheet, i, 3.0, 4.5, false);
                if reads_well(&f, &sheet, &at, i, 4.5) {
                    let full = full.expect("it is seen");
                    assert_eq!((full.sure, full.possible, full.soft), (0.0, 0.0, 0.0), "round {round}, text {i}");
                    quick += 1;
                } else {
                    slow_ones += full.is_some_and(|r| (r.possible, r.soft) == (0.0, 0.0)) as usize;
                }
                let mut fast = Vec::new();
                ground(&f, &sheet, &at, i, at.all, |a, g, k| fast.push((a, g, k)));
                fast.iter().for_each(|c| seen[c.2 as usize] += 1);
                let (a, b) = (sums(&fast), sums(&slow(&f, &sheet, &at, i)));
                assert!(
                    a.iter().zip(&b).all(|(x, y)| (x - y).abs() <= 1e-5 * (1.0 + x.abs())),
                    "round {round}, text {i}: {a:?} {b:?}"
                );
            }
        }
        println!("ground, sweep: cells clear, in bits, unknown, hidden: {seen:?}; {quick} texts settled at once, {slow_ones} not");
        assert!(seen.iter().all(|n| *n > 300) && quick > 40);
    }

    /// The whole reading against a picture: points in the ink box, each composited layer by layer from the true shapes.
    #[test]
    fn prop_reads_agrees_with_the_colours_of_single_points() {
        let mut r = Rng(99);
        let (mut bad, mut good, mut settled, mut quick) = (0, 0, 0, 0);
        for round in 0..400 {
            let col = |r: &mut Rng| [0; 3].map(|_| r.range(0.0, 255.0));
            let bg = col(&mut r);
            let ink = [200.0, 150.0, 200.0, 40.0];
            let color = if r.below(2) == 0 { [255.0; 3] } else { col(&mut r) };
            let shape = |r: &mut Rng, i: usize| {
                let b = [r.range(50.0, 350.0), r.range(50.0, 170.0), r.range(60.0, 300.0), r.range(40.0, 200.0)];
                let (c, a) = (col(r), if r.below(2) == 0 { 1.0 } else { r.range(0.2, 0.9) });
                let mut o = fill(&format!("s{i}"), b, [c[0], c[1], c[2], a]);
                match r.below(4) {
                    0 => {}
                    1 => {
                        let e = col(r);
                        let stops = vec![(0.0, [c[0], c[1], c[2], a]), (1.0, [e[0], e[1], e[2], a])];
                        o.paint = Some(Paint::Linear { linear: [b[0], b[1], x1(b), y1(b)], stops });
                    }
                    _ => o.rings = Some(vec![ring(b, 5 + r.below(60))]),
                }
                o
            };
            let mut ops: Vec<Op> = (0..1 + r.below(4)).map(|i| shape(&mut r, i)).collect();
            let oi = ops.len();
            ops.push(say("t", "Next one", ink, color));
            if r.below(3) == 0 {
                ops.push(shape(&mut r, 9));
            }
            let f = film(Some([bg[0], bg[1], bg[2], 1.0]), &ops);
            let sheet = Sheet::new(&ops);
            let got = reads(&f, &sheet, oi, 3.0, 4.5, false);
            if Place::of(&f, &sheet, oi).is_some_and(|at| reads_well(&f, &sheet, &at, oi, 3.0)) {
                assert_eq!(got.map(|g| (g.sure, g.possible)), Some((0.0, 0.0)), "round {round}");
                quick += 1;
            }
            let (nx, ny) = (100, 40);
            let (mut low, mut hidden) = (0, 0);
            for i in 0..nx {
                for j in 0..ny {
                    let p = [
                        ink[0] + ink[2] * (i as f64 + 0.5) / nx as f64,
                        ink[1] + ink[3] * (j as f64 + 0.5) / ny as f64,
                    ];
                    let paint = |o: &Op, under: [f64; 3]| {
                        let b = o.bbox;
                        let in_box = b[0] <= p[0] && p[0] <= x1(b) && b[1] <= p[1] && p[1] <= y1(b);
                        let shaped = o.rings.is_none() || crate::shape::Outline::new(o).has(p);
                        if !in_box || !shaped {
                            return (under, 0.0);
                        }
                        let c = match o.paint.as_ref().unwrap() {
                            Paint::Solid(c) => *c,
                            Paint::Linear { linear: l, stops } => {
                                let d = [l[2] - l[0], l[3] - l[1]];
                                let t = ((p[0] - l[0]) * d[0] + (p[1] - l[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]);
                                let u = t.clamp(0.0, 1.0);
                                [0, 1, 2, 3].map(|i| stops[0].1[i] * (1.0 - u) + stops[1].1[i] * u)
                            }
                            _ => unreachable!(),
                        };
                        (over([c[0], c[1], c[2]], c[3], under), c[3])
                    };
                    let mut g = bg;
                    for o in &ops[..oi] {
                        g = paint(o, g).0;
                    }
                    let mut t = color;
                    for o in &ops[oi + 1..] {
                        let (a, solid) = paint(o, t);
                        (t, g) = (a, paint(o, g).0);
                        hidden += (solid >= 1.0) as usize;
                    }
                    // under a solid shape letter and ground are one colour, and the letter is not read there
                    let gone = t == g;
                    low += (!gone && contrast(luminance(t), luminance(g)) < 3.0) as usize;
                }
            }
            let all = (nx * ny) as f64;
            let share = low as f64 / all;
            let Some(got) = got else {
                assert!(hidden as f64 > 0.97 * all, "round {round}: called hidden");
                continue;
            };
            let slack = 0.04;
            assert!(got.sure <= share + slack, "round {round}: at least {} low, and {share} by points", got.sure);
            assert!(
                got.possible + slack >= share,
                "round {round}: at most {} low, and {share} by points",
                got.possible
            );
            settled += (got.possible - got.sure < 0.1) as usize;
            if got.sure >= 0.1 {
                bad += 1
            } else if got.possible < 0.1 {
                good += 1
            }
        }
        println!("reads: {bad} low, {good} good, {settled} of 400 known to a tenth, {quick} at once");
        assert!(quick > 40 && bad > 80 && good > 60 && settled > 280, "{bad} {good} {settled}");
    }

    /// Rain over a title: each drop is a thin slanted line that lets light through. How much of the title it can spoil is
    /// compared with a grid of points, each asked how far it is from every drop.
    #[test]
    fn prop_rain_over_a_text_is_settled_by_what_it_covers() {
        let mut r = Rng(7);
        let (ink, white) = ([100.0, 150.0, 400.0, 60.0], [255.0; 3]);
        let (mut settled, mut open) = (0, 0);
        for round in 0..150 {
            let (drops, wide, slant) = (r.below(90), r.range(1.0, 3.0), r.range(-0.6, 0.6));
            let ground = [10.0, 20.0, 40.0];
            // so pale and so thick that a letter cannot be told from its ground under a drop
            let c = [200.0, 220.0, 255.0, r.range(0.7, 0.95)];
            let mut ops = vec![say("t", "Storm by evening", ink, white)];
            let mut lines = vec![];
            for _ in 0..drops {
                let a = [r.range(80.0, 520.0), r.range(100.0, 230.0)];
                let b = [a[0] + 46.0 * slant, a[1] + 46.0];
                let (x, y) = (a[0].min(b[0]) - wide, a[1] - wide);
                let bbox = [x, y, (a[0] - b[0]).abs() + 2.0 * wide, 46.0 + 2.0 * wide];
                ops.push(Op {
                    kind: OpKind::Stroke,
                    width: Some(wide),
                    rings: Some(vec![vec![a, b]]),
                    ..fill("rain", bbox, c)
                });
                lines.push((a, b));
            }
            let f = film(Some([ground[0], ground[1], ground[2], 1.0]), &ops);
            let got = reads(&f, &Sheet::new(&ops), 0, 3.0, 4.5, false).unwrap();
            let (nx, ny) = (400, 60);
            let wet = |p: [f64; 2]| {
                lines.iter().any(|(a, b)| {
                    let d = [b[0] - a[0], b[1] - a[1]];
                    let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]);
                    let t = t.clamp(0.0, 1.0);
                    (p[0] - a[0] - t * d[0]).hypot(p[1] - a[1] - t * d[1]) <= wide / 2.0
                })
            };
            let at = |i: usize| {
                let (i, j) = ((i % nx) as f64 + 0.5, (i / nx) as f64 + 0.5);
                [ink[0] + ink[2] * i / nx as f64, ink[1] + ink[3] * j / ny as f64]
            };
            let share = (0..nx * ny).filter(|i| wet(at(*i))).count() as f64 / (nx * ny) as f64;
            let under = |c0: [f64; 3]| luminance(over([c[0], c[1], c[2]], c[3], c0));
            let spoils = contrast(under(white), under(ground)) < 3.0;
            assert_eq!(got.sure, 0.0, "round {round}: a drop never proves a fault");
            if spoils {
                assert!(got.possible >= share - 0.003, "round {round}: at most {} and {share} by points", got.possible);
            }
            if share < 0.03 {
                assert!(got.possible < 0.1, "round {round}: {drops} drops over {share}, and {}", got.possible);
                settled += (spoils && share > 0.005) as usize;
            } else if spoils && share > 0.1 {
                assert!(got.possible >= 0.1 - 0.003, "round {round}");
                open += 1;
            }
        }
        println!("rain: {settled} settled, {open} left open");
        assert!(settled > 15 && open > 15, "{settled} {open}");
    }

    #[test]
    fn a_gradient_counts_only_where_the_text_is() {
        let stops = vec![(0.0, [0.0, 0.0, 0.0, 1.0]), (0.5, [100.0, 0.0, 0.0, 1.0]), (1.0, [255.0, 255.0, 255.0, 0.0])];
        let p = Paint::Linear { linear: [0.0, 0.0, 0.0, 100.0], stops };
        let (c, a) = paint_in(Some(&p), [10.0, 10.0, 50.0, 15.0]);
        assert_eq!((c.lo, c.hi, a), ([20.0, 0.0, 0.0], [50.0, 0.0, 0.0], (1.0, 1.0)));
        // past the ends the first and the last colour go on
        assert_eq!(paint_in(Some(&p), [0.0, -50.0, 9.0, 10.0]).0, Range::exact([0.0; 3]));
        assert_eq!(paint_in(Some(&p), [0.0, 150.0, 9.0, 10.0]).1, (0.0, 0.0));
        let (_, a) = paint_in(Some(&p), [0.0, 60.0, 9.0, 10.0]);
        assert!((a.0 - 0.6).abs() < 1e-12 && (a.1 - 0.8).abs() < 1e-12);
    }
    #[test]
    fn a_crowd_in_one_place_is_not_worked_out_and_is_said() {
        let pile = |n: usize| -> Vec<Op> {
            let of = |i: usize| say(&format!("t{i}"), &format!("word {i}"), [10.0, 10.0, 60.0, 8.0], [0.0; 3]);
            (0..n).map(of).collect()
        };
        let white = Some([255.0, 255.0, 255.0, 1.0]);
        let (few, many) = (pile(CROWD + 1), pile(CROWD + 2));
        assert_eq!(reads(&film(white, &few), &Sheet::new(&few), 0, 3.0, 4.5, false).unwrap().possible, 0.0);
        assert_eq!(reads(&film(white, &many), &Sheet::new(&many), 0, 3.0, 4.5, false), Some(Reads::UNKNOWN));
        assert!(why(&film(white, &many), &Sheet::new(&many), 0, 3.0).contains("more than 500 things"));
    }
    #[test]
    fn the_reason_is_the_true_one() {
        let ink = [200.0, 150.0, 200.0, 40.0];
        let t = say("t", "Next one", ink, [255.0; 3]);
        let dark = |id: &str, b: Rect| fill(id, b, [10.0, 10.0, 10.0, 1.0]);
        let light = |id: &str, b: Rect| fill(id, b, [250.0, 250.0, 250.0, 1.0]);
        let whole = [0.0, 0.0, 600.0, 400.0];
        let photo = Op { kind: OpKind::Image, paint: None, ..dark("photo", whole) };
        let ask = |ops: &[Op], i: usize| why(&film(None, ops), &Sheet::new(ops), i, 3.0);
        assert!(ask(std::slice::from_ref(&t), 0).contains("header"));
        assert!(ask(&[photo.clone(), t.clone()], 1).starts_with("\"photo\" lies under it"));
        assert!(ask(&[t.clone(), photo.clone()], 0).starts_with("\"photo\" is drawn over it"));
        let disc = Op {
            rings: Some(vec![ring([180.0, 100.0, 120.0, 120.0], 40)]),
            ..light("disc", [180.0, 100.0, 120.0, 120.0])
        };
        assert_eq!(ask(&[dark("bg", whole), disc, t.clone()], 2), "it runs over the edge of \"disc\"");
        // the edge that matters is that of the bar, not that of the page behind it
        let bar = Op {
            rings: Some(vec![ring([180.0, 100.0, 210.0, 140.0], 40)]),
            ..dark("bar", [180.0, 100.0, 210.0, 140.0])
        };
        assert_eq!(ask(&[light("bg", whole), bar, t.clone()], 2), "it runs over the edge of \"bar\"");
        let multiply = Op { blend: Some("multiply".into()), ..light("wash", whole) };
        assert_eq!(
            ask(&[dark("bg", whole), multiply, t.clone()], 2),
            "the blend mode multiply of \"wash\" under it is not calculated"
        );
        // the picture is hidden by a solid card, so it is not the reason
        let half = Op { alpha: 0.8, ..light("half", [180.0, 150.0, 60.0, 40.0]) };
        let s = ask(&[photo, dark("card", whole), t, half], 2);
        assert!(s.starts_with("\"half\" is drawn over a part of it"), "{s}");
    }
}
