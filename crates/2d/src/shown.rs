//! What becomes of the times in which a text is hard to read: is it not shown yet, on its way in, on its way out, or a fault?
//!
//! Judged by what a viewer gets. A letter with practically the colour of its ground is not shown, and nobody misses it. A
//! letter that can be seen and not read is a fault when that lasts, and a way in or out when it does not. In both cases the
//! text must be readable for as long as it takes to read it, at one time.
use crate::{
    geom::{holds, region},
    ground::Reads,
    legible::{pale, plain, string, tone},
    shape::Sheet,
    track::Track,
};
use film_core::{
    film::Film,
    model::{Op, Rect, Sampling},
};

/// The longest time, in seconds and in one stretch, in which a text may be seen and not be readable on its way in or out.
pub const ON_ITS_WAY: f64 = 1.0;
/// A text of which no larger share than this is told from its ground is not shown.
const SPECK: f64 = 0.01;
/// A change from one frame to the next that is more than so many times as large as the one next to it is a jump, and no part
/// of a move. An exponential ease-out over four frames, the steepest in common use, has 5.7.
/// That a text is hidden in one frame and can be read in the next is not enough for a jump: a fast wipe crosses a short word
/// between two frames, and that is a correct film. So the change is measured against the one beside it.
const JUMP: f64 = 8.0;
/// So far apart, in seconds, two changes still belong to one move: it may be drawn on every second or third frame.
const NEAR: f64 = 0.2;
/// Characters that are read in a second, as in text.time.
pub const PACE: f64 = 20.0;

/// What a step at which a text is hard to read comes to.
#[derive(Debug, Clone, PartialEq)]
pub enum Fate {
    Fault,
    Meant(String),
    Unsure(String),
}
#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Well,
    /// told from its ground, and not readable
    Faint,
    /// it has the colour of its ground
    Unseen,
    /// hard to read, and whether it is seen is not known
    Dim,
    /// whether it is hard to read is not known
    Open,
    /// fading, or not in the frame
    Away,
}

/// One text through its time on screen.
pub struct Life<'a> {
    pub film: &'a Film,
    pub track: &'a Track,
    pub rows: &'a [Option<Reads>],
    /// it is hard to read at this step
    pub low: &'a dyn Fn(usize) -> bool,
    pub limit: f64,
    pub share: f64,
    pub hold: f64,
}
impl Life<'_> {
    fn op(&self, k: usize) -> &Op {
        self.track.steps[k].get(self.film)
    }
    fn from(&self, k: usize) -> f64 {
        self.film.samples[self.track.steps[k].sample].t
    }
    fn to(&self, k: usize) -> f64 {
        self.film.hold(self.track.steps[k].sample).1
    }
    fn state(&self, k: usize) -> State {
        let Some(r) = self.rows[k] else { return State::Away };
        match (self.low)(k) {
            true if r.seen.1 < SPECK => State::Unseen,
            true if r.seen.0 >= SPECK => State::Faint,
            true => State::Dim,
            false if r.possible < self.share => State::Well,
            false => State::Open,
        }
    }
    /// The verdict on every step at which it is hard to read.
    pub fn judge(&self) -> Vec<Option<Fate>> {
        let n = self.rows.len();
        let mut out = vec![None; n];
        let mut a = 0;
        while a < n {
            // the same words, or words that are being typed
            let mut b = a + 1;
            while b < n && plain(self.op(b)).starts_with(&plain(self.op(b - 1))) {
                b += 1;
            }
            self.words(a, b, &mut out);
            a = b;
        }
        out
    }
    /// The steps a..b, in which the text has the same words.
    fn words(&self, a: usize, b: usize, out: &mut [Option<Fate>]) {
        let states: Vec<State> = (a..b).map(|k| self.state(k)).collect();
        let at = |k: usize| states[k - a];
        let hard = |k: &usize| matches!(at(*k), State::Faint | State::Unseen | State::Dim);
        if !(a..b).any(|k| hard(&k)) {
            return;
        }
        let long = |from: usize, to: usize| if to > from { self.to(to - 1) - self.from(from) } else { 0.0 };
        let time = |k: usize| self.to(k) - self.from(k);
        // the first time that is long enough to read it
        let need = self.hold.max(string(self.op(b - 1)).chars().count() as f64 / PACE) - 1e-9;
        let reading = |ok: &dyn Fn(State) -> bool| {
            let mut from = a;
            while from < b {
                let to = (from..b).find(|k| !ok(at(*k))).unwrap_or(b);
                if to > from && long(from, to) >= need {
                    return Some((from, to));
                }
                from = to + 1;
            }
            None
        };
        let sure = reading(&|s| s == State::Well);
        let Some((start, end)) = sure.or_else(|| reading(&|s| matches!(s, State::Well | State::Open))) else {
            (a..b).filter(hard).for_each(|k| out[k] = Some(Fate::Fault));
            return;
        };
        // it may have been read at another time than that one: then a sudden change here need not be the one that counts
        let other = sure.is_none()
            || reading(&|s| matches!(s, State::Well | State::Open)).is_some_and(|(f, _)| (f..start).any(|k| hard(&k)));
        let enough = |v: Fate| match v {
            Fate::Meant(_) if sure.is_none() => {
                Fate::Unsure("whether it can be read for long enough at another time is not known".into())
            }
            v => v,
        };
        let frames = self.film.header.sampling == Sampling::Frames;
        let slow = |b: usize, back: bool| gradual(self.film, self.track, b, back, self.limit, self.share);

        // before it is read: what counts is how it comes to be readable
        let before: Vec<usize> = (a..start).filter(hard).collect();
        if let Some(&last) = before.last() {
            let when = self.from(start);
            let comes = frames && slow(last, false);
            let why = match self.hidden(a, start) {
                Some(gone) => format!("it is {gone}, and reads well from {when:.1} s on"),
                None => format!("it is still being shown, and reads well from {when:.1} s on"),
            };
            // what is too short to matter is not worth a doubt
            let matters = before.iter().map(|k| time(*k)).sum::<f64>() >= self.hold - 1e-9;
            let few = format!(
                "it reads well from {when:.1} s on, and with so few samples it is not known how that comes about"
            );
            let jump = format!(
                "it has the colour of what lies under it and can be read from one frame to the next, at {when:.1} s: that is a \
                 cut to another scene, or its ground comes too late"
            );
            let sudden = if frames { jump } else { few };
            for (from, to) in stretches(a, start, &|k| at(k) == State::Unseen) {
                let v = if comes { enough(Fate::Meant(why.clone())) } else { Fate::Unsure(sudden.clone()) };
                out[from..to].fill(Some(v).filter(|v| matters || !matches!(v, Fate::Unsure(_))));
            }
            for (from, to) in stretches(a, start, &|k| matches!(at(k), State::Faint | State::Dim)) {
                let how = if comes {
                    How::Slow
                } else if frames && !other {
                    How::Sudden
                } else {
                    How::Open(sudden.clone())
                };
                self.faint(from, to, &at, how, &enough(Fate::Meant(why.clone())), out);
                for o in out[from..to].iter_mut().filter(|o| !matters && matches!(o, Some(Fate::Unsure(_)))) {
                    *o = None;
                }
            }
        }

        // after it was read: what counts is how it stops to be readable, and then only what can still be seen of it
        for (from, to) in stretches(end, b, &|k| hard(&k)) {
            let why = match self.hidden(from, to) {
                Some(gone) => format!("it has been read, and is then {gone}"),
                None => "it has been read, and is on its way out".into(),
            };
            let meant = enough(Fate::Meant(why));
            for (f, t) in stretches(from, to, &|k| at(k) == State::Unseen) {
                out[f..t].fill(Some(meant.clone()));
            }
            for (f, t) in stretches(from, to, &|k| matches!(at(k), State::Faint | State::Dim)) {
                let how = if f > from || at(f - 1) != State::Well {
                    // it was not readable just before, so nothing was taken away here
                    How::Slow
                } else if !frames {
                    How::Open("with so few samples it is not known how it stops to be readable".into())
                } else if slow(f, true) {
                    How::Slow
                } else if other {
                    How::Open("whether it can be read for long enough at another time is not known".into())
                } else {
                    How::Sudden
                };
                self.faint(f, t, &at, how, &meant, out);
            }
        }
    }
    /// One stretch from..to in which it is seen, or may be seen, and cannot be read.
    fn faint(
        &self,
        from: usize,
        to: usize,
        at: &dyn Fn(usize) -> State,
        how: How,
        meant: &Fate,
        out: &mut [Option<Fate>],
    ) {
        let long = |v: (usize, usize)| self.to(v.1 - 1) - self.from(v.0);
        let sure = stretches(from, to, &|k| at(k) == State::Faint).into_iter().map(long).fold(0.0, f64::max);
        let doubt = || Fate::Unsure("whether it can be seen there at all is not known".into());
        let v = if sure > ON_ITS_WAY + 1e-9 {
            Fate::Fault
        } else if long((from, to)) > ON_ITS_WAY + 1e-9 {
            doubt()
        } else {
            match how {
                How::Slow => meant.clone(),
                How::Sudden => Fate::Fault,
                How::Open(why) => Fate::Unsure(why),
            }
        };
        for (k, o) in out.iter_mut().enumerate().take(to).skip(from) {
            *o = Some(if v == Fate::Fault && at(k) == State::Dim { doubt() } else { v.clone() });
        }
    }
    /// When it has the colour of its ground in from..to, in words: until when, how long that is in all, and when it is seen
    /// and cannot be read for hold seconds or longer.
    pub fn hidden(&self, from: usize, to: usize) -> Option<String> {
        let unseen: Vec<usize> = (from..to).filter(|k| self.state(*k) == State::Unseen).collect();
        let (first, last) = (*unseen.first()?, *unseen.last()?);
        let long: f64 = unseen.iter().map(|k| self.to(*k) - self.from(*k)).sum();
        let apart = last + 1 - first > unseen.len();
        // it was seen before that, or in between
        let since = if first > 0 || apart {
            let back = unseen.iter().rev().zip((0..=last).rev()).take_while(|(k, j)| *k == j).count();
            format!("from {:.1} s ", self.from(last + 1 - back))
        } else {
            String::new()
        };
        let all = if apart { " in all" } else { "" };
        let faint: Vec<String> = stretches(from, to, &|k| self.state(k) == State::Faint)
            .into_iter()
            .map(|(a, b)| (self.from(a), self.to(b - 1)))
            .filter(|(a, b)| b - a >= self.hold - 1e-9)
            .map(|(a, b)| format!("from {a:.1} to {b:.1} s"))
            .collect();
        let faint = if faint.is_empty() { String::new() } else { format!(", faint {}", faint.join(" and ")) };
        Some(format!("not visible {since}until {:.1} s (for {long:.1} s{all}){faint}", self.to(last)))
    }
    /// It has the colour of its ground at every step from..to.
    pub fn never_seen(&self, from: usize, to: usize) -> bool {
        (from..to).all(|k| self.state(k) == State::Unseen)
    }
}

/// How a text comes to be readable, or stops to be.
enum How {
    /// it moves or fades, or the thing it is read against does
    Slow,
    /// from one frame to the next
    Sudden,
    /// not known, and why
    Open(String),
}

/// The runs of steps in from..to for which it holds.
fn stretches(from: usize, to: usize, is: &dyn Fn(usize) -> bool) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let mut k = from;
    while k < to {
        let end = (k..to).find(|j| !is(*j)).unwrap_or(to);
        if end > k {
            out.push((k, end));
        }
        k = end.max(k + 1);
    }
    out
}

/// The box round a ring.
fn round(v: &[[f64; 2]]) -> Rect {
    let end = |i: usize, f: fn(f64, f64) -> f64, from: f64| v.iter().map(|p| p[i]).fold(from, f);
    let (x, y) = (end(0, f64::min, f64::MAX), end(1, f64::min, f64::MAX));
    if v.is_empty() {
        [0.0; 4]
    } else {
        [x, y, end(0, f64::max, f64::MIN) - x, end(1, f64::max, f64::MIN) - y]
    }
}
/// How far the place of one thing is from another, in pixels: the most that an edge of it, or of a ring of it, has moved.
fn moved(p: &Op, q: &Op) -> f64 {
    if (p.bbox, p.clip, &p.rings, p.width) == (q.bbox, q.clip, &q.rings, q.width) {
        return 0.0;
    }
    let edges = |a: Rect, b: Rect| {
        let far = |r: Rect| [r[0], r[1], r[0] + r[2], r[1] + r[3]];
        (0..4).map(|i| (far(a)[i] - far(b)[i]).abs()).fold(0.0, f64::max)
    };
    let mut d = edges(p.bbox, q.bbox).max((p.width.unwrap_or(0.0) - q.width.unwrap_or(0.0)).abs());
    d = d.max(edges(p.clip.unwrap_or(p.bbox), q.clip.unwrap_or(q.bbox)));
    if let (Some(a), Some(b)) = (&p.rings, &q.rings) {
        d = (a.iter().zip(b)).fold(d, |d, (a, b)| d.max(edges(round(a), round(b))));
    }
    // it differs in a way that has no size here
    if d > 0.0 {
        d
    } else {
        1.0
    }
}
/// How far the colour of one thing is from that of another, in codes.
fn faded(p: &Op, q: &Op) -> f64 {
    let ((a, x), (b, y)) = (tone(p), tone(q));
    let of = match (a, b) {
        (Some(a), Some(b)) if a.len() == b.len() => (a.iter().zip(&b))
            .flat_map(|(a, b)| (0..4).map(move |i| (a[i] - b[i]).abs() * if i == 3 { 255.0 } else { 1.0 }))
            .fold(0.0, f64::max),
        (None, None) => 0.0,
        _ => 255.0,
    };
    of.max((x - y).abs() * 255.0)
}

/// Is it a thing that moves or fades, and no sudden change, that ends the time up to step b in which the text is hard to read?
/// With back, the same is asked for the time that begins at b, with the steps taken from the last to the first.
/// Whatever goes on changing from b to the next step is put back to where it was at b: when the text is hard to read again,
/// that was it. A cut to another scene changes things once, and putting back what else moves does not undo it. A thing goes on
/// changing when it also changes the same way in the change before or after that one, not longer than NEAR away, and
/// that one is no more than JUMP times as large: a panel that is there at once and then drifts did not move in.
fn gradual(film: &Film, t: &Track, b: usize, back: bool, limit: f64, share: f64) -> bool {
    let steps = t.steps.len();
    // so many steps on from b, or before it
    let on = |by: usize| if back { b.checked_sub(by) } else { Some(b + by).filter(|k| *k < steps) };
    let ahead = |by: usize| if back { Some(b + by).filter(|k| *k < steps) } else { b.checked_sub(by) };
    let Some(next) = on(1) else { return false };
    let ops = |k: usize| film.samples[t.steps[k].sample].ops.as_deref().unwrap_or(&[]);
    let own = |k: usize| t.steps[k].op;
    let like = |p: &Op, q: &Op| (&p.id, p.kind) == (&q.id, q.kind);
    let (now, me) = (ops(next), own(next));
    // the same thing at another step: the text itself, or the one as far on among those of its name and kind under the text
    let twin = |i: usize, k: usize| {
        if i == me {
            return ops(k).get(own(k));
        }
        let nth = now[..i].iter().filter(|p| like(p, &now[i])).count();
        ops(k)[..own(k)].iter().filter(|p| like(p, &now[i])).nth(nth)
    };
    let at = |k: usize| film.samples[t.steps[k].sample].t;
    // the steps before b, and those after the next one: the nearest always, and more within a short time
    let near = |by: &dyn Fn(usize) -> Option<usize>, from: usize, of: usize| {
        let close = |n: &usize| (at(*n) - at(of)).abs() <= NEAR + 1e-9;
        (from..).map_while(by).enumerate().take_while(|(i, k)| *i == 0 || close(k)).map(|(_, k)| k).collect::<Vec<_>>()
    };
    let (early, late) = (near(&ahead, 1, b), near(&on, 2, next));
    let mut old = now.to_vec();
    let mut any = false;
    for i in 0..=me {
        let q = &now[i];
        let after = |d: &dyn Fn(&Op, &Op) -> f64| late.iter().map_while(|k| twin(i, *k)).find(|n| d(q, n) > 0.0);
        let Some(p) = twin(i, b) else {
            // it was not there: it comes in when it goes on to grow or to get clearer
            let size = |r: Rect| r[2].min(r[3]);
            let grows = after(&moved).is_some_and(|n| match (region(q), region(n)) {
                (Some(r), Some(s)) => holds(s, r) && s[2] * s[3] > r[2] * r[3] && size(r) <= JUMP * moved(q, n),
                _ => false,
            });
            let clears = after(&faded).is_some_and(|n| n.alpha > q.alpha && q.alpha <= JUMP * (n.alpha - q.alpha));
            if grows || clears {
                (old[i].alpha, any) = (0.0, true);
            }
            continue;
        };
        let goes = |d: &dyn Fn(&Op, &Op) -> f64| {
            let step = d(p, q);
            // the change next to this one, and how far both lead together
            let fits = |size: f64, both: f64| step <= JUMP * size && both >= step - 1e-9;
            let before = early.iter().map(|k| twin(i, *k)).find(|o| o.is_none_or(|o| d(o, p) > 0.0));
            step > 0.0
                && (before.is_some_and(|o| o.is_none_or(|o| fits(d(o, p), d(o, q))))
                    || after(d).is_some_and(|n| fits(d(q, n), d(p, n))))
        };
        if goes(&moved) {
            let o = &mut old[i];
            (o.bbox, o.clip, o.rings, o.width) = (p.bbox, p.clip, p.rings.clone(), p.width);
            any = true;
        }
        if goes(&faded) {
            (old[i].paint, old[i].alpha) = (p.paint.clone(), p.alpha);
            any = true;
        }
    }
    any && pale(film, &Sheet::new(&old), me, limit, share)
}
