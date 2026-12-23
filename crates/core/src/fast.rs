//! The quick way through a sample line. A film is nearly all samples, and from one to the next most operations are written
//! with the same letters: those are copied, not read again. Points of outlines are read by hand. This way answers only for a
//! line in the form that the recorders write; everything else, and every fault, is left to serde, which has the last word.
use crate::model::{Op, Sample};
use std::ops::Range;

const HEAD: &str = "{\"type\":\"sample\",";
type Rings = Vec<Vec<[f64; 2]>>;

/// The last sample line that was read the quick way, and where each of its operations stands in it.
#[derive(Default)]
pub struct Fast {
    last: String,
    at: Vec<Range<usize>>,
    /// room for an operation without its rings
    rest: String,
}
impl Fast {
    /// Reads a sample line. before: the operations of the last sample. None: this line is not for the quick way.
    pub fn sample(&mut self, s: &str, before: Option<&[Op]>) -> Option<Sample> {
        let got = self.read(s, before.filter(|b| b.len() == self.at.len()));
        match &got {
            Some((_, at)) => {
                self.at.clone_from(at);
                self.last.clear();
                self.last.push_str(s);
            }
            None => self.at.clear(),
        }
        got.map(|g| g.0)
    }

    fn read(&mut self, s: &str, before: Option<&[Op]>) -> Option<(Sample, Vec<Range<usize>>)> {
        let body = s.strip_prefix(HEAD)?;
        let first = HEAD.len() + body.find(',').unwrap_or(body.len());
        const OPS: &str = ",\"ops\":[";
        if !(body.starts_with("\"t\":") && s[first..].starts_with(OPS)) {
            return Some((serde_json::from_str(&format!("{{{body}")).ok()?, Vec::new()));
        }
        let (mut p, mut ops, mut at) = (first + OPS.len(), Vec::new(), Vec::new());
        // the last rings of this line: a shape is often filled and then drawn around
        let mut rings: Option<(Range<usize>, usize)> = None;
        if s[p..].starts_with(']') {
            p += 1;
        } else {
            loop {
                let k = ops.len();
                let old = before.zip(self.at.get(k)).filter(|(_, r)| s[p..].starts_with(&self.last[(*r).clone()]));
                let end = if let Some((b, r)) = old {
                    ops.push(b[k].clone());
                    p + r.len()
                } else {
                    let (op, end) = self.op(s, p, &ops, &mut rings)?;
                    ops.push(op);
                    end
                };
                at.push(p..end);
                p = end + 1;
                match s.as_bytes().get(end)? {
                    b',' => {}
                    b']' => break,
                    _ => return None,
                }
            }
        }
        let mut all: Sample = serde_json::from_str(&format!("{{{}{}", &s[HEAD.len()..first], &s[p..])).ok()?;
        if all.ops.is_some() {
            return None;
        }
        all.ops = Some(ops);
        Some((all, at))
    }

    /// The operation that starts at p, and where it ends.
    fn op(&mut self, s: &str, p: usize, ops: &[Op], last: &mut Option<(Range<usize>, usize)>) -> Option<(Op, usize)> {
        rings_at(s, p).and_then(|r| self.with_rings(s, p, r, ops, last)).or_else(|| {
            let mut d = serde_json::Deserializer::from_str(&s[p..]).into_iter::<Op>();
            let op = d.next()?.ok()?;
            Some((op, p + d.byte_offset()))
        })
    }

    /// The same for one whose rings stand at r.
    fn with_rings(
        &mut self,
        s: &str,
        p: usize,
        r: usize,
        ops: &[Op],
        last: &mut Option<(Range<usize>, usize)>,
    ) -> Option<(Op, usize)> {
        let from = r + RINGS.len();
        let same = last.as_ref().filter(|l| s[from..].starts_with(&s[l.0.clone()]));
        let (rings, to) = match same {
            Some((of, k)) => (ops[*k].rings.clone()?, from + of.len()),
            None => points(s, from)?,
        };
        *last = Some((from..to, ops.len()));
        let end = close(s, to)?;
        self.rest.clear();
        self.rest.push_str(&s[p..r - 1]); // without the comma before the rings
        self.rest.push_str(&s[to..end]);
        let mut op: Op = serde_json::from_str(&self.rest).ok()?;
        if op.rings.is_some() {
            return None;
        }
        op.rings = Some(rings);
        Some((op, end))
    }
}

const RINGS: &str = "\"rings\":";
/// How far into an operation its rings are looked for.
const NEAR: usize = 600;

/// Where the rings of the operation that starts at p stand, when they are not its first field.
fn rings_at(s: &str, p: usize) -> Option<usize> {
    let b = s.as_bytes();
    let (mut depth, mut k) = (0, p);
    while k < b.len().min(p + NEAR) {
        match b[k] {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    return None;
                }
            }
            b'"' => {
                if depth == 1 && b[k - 1] == b',' && b[k..].starts_with(RINGS.as_bytes()) {
                    return Some(k);
                }
                k = string(b, k)?;
            }
            _ => {}
        }
        k += 1;
    }
    None
}
/// The closing mark of the string that opens at k.
fn string(b: &[u8], mut k: usize) -> Option<usize> {
    loop {
        k += 1;
        match b.get(k)? {
            b'"' => return Some(k),
            b'\\' => k += 1,
            _ => {}
        }
    }
}
/// Just after the bracket that closes the object that p lies in.
fn close(s: &str, p: usize) -> Option<usize> {
    let b = s.as_bytes();
    let (mut depth, mut k) = (1, p);
    loop {
        match b.get(k)? {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(k + 1);
                }
            }
            b'"' => k = string(b, k)?,
            _ => {}
        }
        k += 1;
    }
}

/// Rings written without spaces, and where they end: [[[x,y],[x,y]],[[x,y]]].
fn points(s: &str, from: usize) -> Option<(Rings, usize)> {
    let b = s.as_bytes();
    let mut k = from;
    let take = |k: &mut usize, c: u8| {
        *k += 1;
        (*b.get(*k - 1)? == c).then_some(())
    };
    let mut rings = Vec::new();
    take(&mut k, b'[')?;
    loop {
        let mut ring = Vec::new();
        take(&mut k, b'[')?;
        loop {
            take(&mut k, b'[')?;
            let x = number(b, &mut k)?;
            take(&mut k, b',')?;
            let y = number(b, &mut k)?;
            take(&mut k, b']')?;
            ring.push([x, y]);
            if b.get(k) != Some(&b',') {
                break;
            }
            k += 1;
        }
        take(&mut k, b']')?;
        rings.push(ring);
        if b.get(k) != Some(&b',') {
            break;
        }
        k += 1;
    }
    take(&mut k, b']')?;
    Some((rings, k))
}

/// A plain decimal number. Up to 2^53 the digits are an exact float, and so is a power of ten up to 10^22, so the one
/// division gives the nearest float to the number, as a careful reader does.
fn number(b: &[u8], k: &mut usize) -> Option<f64> {
    let minus = b.get(*k) == Some(&b'-');
    *k += minus as usize;
    let start = *k;
    let (mut n, mut digits) = (0u64, 0);
    let mut run = |k: &mut usize| {
        let from = *k;
        while let Some(d) = b.get(*k).map(|c| c.wrapping_sub(b'0')).filter(|d| *d < 10) {
            n = n.wrapping_mul(10).wrapping_add(d as u64);
            *k += 1;
        }
        digits += *k - from;
        *k - from
    };
    let whole = run(k);
    if whole == 0 || (whole > 1 && b[start] == b'0') {
        return None;
    }
    let mut part = 0;
    if b.get(*k) == Some(&b'.') {
        *k += 1;
        part = run(k);
        if part == 0 {
            return None;
        }
    }
    if digits > 15 || matches!(b.get(*k), Some(b'e' | b'E')) {
        return None;
    }
    let x = n as f64 / TENS[part];
    Some(if minus { -x } else { x })
}
const TENS: [f64; 16] = [1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{film::parse_line, model::Line, testkit::*};

    /// serde has the last word: where the quick way answers, it answers the same.
    fn both(fast: &mut Fast, s: &str, before: Option<&[Op]>) -> (Option<Sample>, bool) {
        let (quick, slow) = (fast.sample(s, before), parse_line(s));
        if let Some(q) = &quick {
            let Ok(Line::Sample(p)) = &slow else { panic!("serde refuses {s}: {slow:?}") };
            assert_eq!(q, p, "{s}");
        }
        let was = quick.is_some();
        (
            quick.or(match slow {
                Ok(Line::Sample(p)) => Some(p),
                _ => None,
            }),
            was,
        )
    }

    #[test]
    fn prop_the_quick_way_reads_what_serde_reads() {
        let mut r = Rng(31);
        let (mut quick, mut all, mut broken) = (0, 0, 0);
        for round in 0..300 {
            let mut fast = Fast::default();
            let mut last: Option<Sample> = None;
            let mut keep: Vec<Op> = Vec::new();
            for l in random_lines(&mut r) {
                let Line::Sample(mut p) = l else { continue };
                // some operations stay as they were, some come and go
                let ops = p.ops.as_mut().unwrap();
                for o in keep.iter().filter(|_| round % 3 > 0) {
                    let at = r.below(ops.len() + 1);
                    ops.insert(at, o.clone());
                }
                if r.below(3) == 0 {
                    let of = ops[r.below(ops.len())].clone();
                    let digits = 10f64.powi(r.below(12) as i32);
                    let ring =
                        (0..3 + r.below(40)).map(|_| r.point(3e3)).map(|q| [q[0], (q[1] * digits).round() / digits]);
                    ops.push(Op { rings: Some(vec![ring.collect(), vec![[-0.0, 1e-7], [5.0, 12345678.0]]]), ..of });
                }
                keep = ops.iter().filter(|_| r.below(2) == 0).cloned().collect();
                let s = serde_json::to_string(&Line::Sample(p.clone())).unwrap();
                let (got, was) = both(&mut fast, &s, last.as_ref().and_then(|l| l.ops.as_deref()));
                assert_eq!(got.as_ref(), Some(&p));
                all += 1;
                quick += was as usize;
                last = got;
                // the same line with one byte changed: a fault, or another sample
                let mut b = s.into_bytes();
                let (i, c) = (r.below(b.len()), b"{}[],:\"\\0-1.e tr"[r.below(16)]);
                b[i] = c;
                if let Ok(s) = String::from_utf8(b) {
                    let mut again = Fast { last: fast.last.clone(), at: fast.at.clone(), ..Default::default() };
                    broken += (both(&mut again, &s, last.as_ref().and_then(|l| l.ops.as_deref())).0.is_none()) as usize;
                }
            }
        }
        println!("samples read the quick way: {quick} of {all}; {broken} broken lines refused");
        assert!(quick * 10 > all * 5 && broken > 300);
    }
    #[test]
    fn numbers_are_the_nearest_floats() {
        let mut r = Rng(8);
        let mut read = 0;
        for _ in 0..200_000 {
            let digits = r.below(13);
            let s = format!("{:.digits$}", r.range(-1.0, 1.0) * 10f64.powi(r.below(9) as i32));
            let mut k = 0;
            if let Some(x) = number(s.as_bytes(), &mut k) {
                assert_eq!((x.to_bits(), k), (s.parse::<f64>().unwrap().to_bits(), s.len()), "{s}");
                read += 1;
            }
        }
        assert!(read > 120_000, "{read}");
        for bad in ["", "-", ".5", "5.", "01", "1e5", "1234567890123456", "x"] {
            assert_eq!(number(bad.as_bytes(), &mut 0), None, "{bad}");
        }
    }
    #[test]
    fn a_text_that_looks_like_rings_is_a_text() {
        let line = |op: &str| format!("{{\"type\":\"sample\",\"t\":0,\"ops\":[{op},{op}]}}");
        for op in [
            r#"{"id":"}","kind":"fill","box":[0,0,1,1],"ext":{"rings":[[[1,2]]]}}"#,
            r#"{"id":"a,\"rings\":[","kind":"fill","box":[0,0,1,1],"rings":[[[1,2],[3,4.5]]],"alpha":0.5}"#,
            r#"{"kind":"fill","box":[0,0,1,1],"rings":[[[1,2],[3,4]]]}"#,
        ] {
            let (got, was) = both(&mut Fast::default(), &line(op), None);
            assert!(was && got.is_some(), "{op}");
        }
        for op in [
            r#"{"kind":"fill","box":[0,0,1,1],"rings":[[[1,2]]],"rings":[[[1,2]]]}"#,
            r#"{"kind":"fill","box":[0,0,1,1],"rings":[[[1,2]]],}"#,
            r#"{"kind":"fill","box":[0,0,1,1],"rings":[[[1,2]]]"x":1}"#,
            r#"{"kind":"fill","box":[0,0,1,1],"ringz":[[[1,2]]]}"#,
        ] {
            assert_eq!(both(&mut Fast::default(), &line(op), None), (None, false), "{op}");
        }
    }
}
