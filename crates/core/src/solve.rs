//! Certified intervals. No sampling guess: every answer follows from a Lipschitz bound the caller proves.

/// yes: f > 0 on all of it. open: could not be decided at this tolerance. Everywhere else f <= 0.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spans {
    pub yes: Vec<(f64, f64)>,
    pub open: Vec<(f64, f64)>,
}

/// |f(x) - f(y)| <= lip * |x - y| must hold on [a, b]; noise bounds the rounding error of f.
/// Cells stop at width tol_t, or once f is known within tol_v.
pub fn positive_spans(f: &dyn Fn(f64) -> f64, lip: f64, a: f64, b: f64, tol_t: f64, tol_v: f64, noise: f64) -> Spans {
    let mut out = Spans::default();
    let mut stack = vec![(a, b)];
    while let Some((x0, x1)) = stack.pop() {
        let (mid, reach) = ((x0 + x1) / 2.0, lip * (x1 - x0) / 2.0 + noise);
        let v = f(mid);
        if v > reach {
            push(&mut out.yes, x0, x1)
        } else if v <= -reach {
        } else if x1 - x0 <= tol_t || (v.is_finite() && reach <= tol_v) || !v.is_finite() {
            push(&mut out.open, x0, x1)
        } else {
            stack.push((mid, x1));
            stack.push((x0, mid));
        }
    }
    out
}
fn push(v: &mut Vec<(f64, f64)>, a: f64, b: f64) {
    match v.last_mut() {
        Some(l) if l.1 == a => l.1 = b,
        _ => v.push((a, b)),
    }
}

/// Exact: the part of [a, b] where every linear function, given by its values at a and b, is above 0.
pub fn all_positive_linear(ends: &[(f64, f64)], a: f64, b: f64) -> Option<(f64, f64)> {
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    for &(u, v) in ends {
        if u <= 0.0 && v <= 0.0 {
            return None;
        }
        if u <= 0.0 {
            lo = lo.max(u / (u - v))
        } else if v <= 0.0 {
            hi = hi.min(u / (u - v))
        }
    }
    if lo < hi {
        Some((a + lo * (b - a), a + hi * (b - a)))
    } else {
        None
    }
}

/// Joins spans that touch or lie within `eps` of each other. The result is sorted and disjoint.
pub fn merge(mut v: Vec<(f64, f64)>, eps: f64) -> Vec<(f64, f64)> {
    v.retain(|s| s.0 <= s.1);
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for s in v {
        match out.last_mut() {
            Some(l) if s.0 <= l.1 + eps => l.1 = l.1.max(s.1),
            _ => out.push(s),
        }
    }
    out
}

/// The common part of two sorted, disjoint lists. Spans of length 0 are dropped.
pub fn intersect(a: &[(f64, f64)], b: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < a.len() && j < b.len() {
        let s = (a[i].0.max(b[j].0), a[i].1.min(b[j].1));
        if s.0 < s.1 {
            out.push(s)
        }
        if a[i].1 < b[j].1 {
            i += 1
        } else {
            j += 1
        }
    }
    out
}

/// The part of [from, to] outside a sorted, disjoint list.
pub fn complement(v: &[(f64, f64)], from: f64, to: f64) -> Vec<(f64, f64)> {
    let (mut at, mut out) = (from, Vec::new());
    for s in v {
        if s.0 > at {
            out.push((at, s.0.min(to)))
        }
        at = at.max(s.1);
        if at >= to {
            return out;
        }
    }
    if at < to {
        out.push((at, to))
    }
    out
}

/// A root of f in [a, b] by bisection, to width tol. None when f has the same strict sign at both ends.
/// f must be continuous. When there are several roots, any one of them is returned.
pub fn root(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64, tol: f64) -> Option<f64> {
    let (fa, fb) = (f(a), f(b));
    if fa == 0.0 {
        return Some(a);
    }
    if fb == 0.0 {
        return Some(b);
    }
    if !fa.is_finite() || !fb.is_finite() || (fa > 0.0) == (fb > 0.0) {
        return None;
    }
    while b - a > tol {
        let m = a + (b - a) / 2.0;
        if m <= a || m >= b {
            break;
        }
        let v = f(m);
        if v == 0.0 {
            return Some(m);
        }
        if (v > 0.0) == (fa > 0.0) {
            a = m
        } else {
            b = m
        }
    }
    Some(a + (b - a) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rng(s: &mut u64) -> f64 {
        *s = s.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = *s;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    #[test]
    fn narrow_spike_is_not_missed() {
        let f = |t: f64| 0.001 - (t - 0.51234).abs(); // 2 ms wide in 10 s
        let s = positive_spans(&f, 1.0, 0.0, 10.0, 1e-7, 1e-9, 1e-12);
        assert_eq!(s.yes.len(), 1);
        assert!((s.yes[0].0 - 0.51134).abs() < 1e-6 && (s.yes[0].1 - 0.51334).abs() < 1e-6);
    }
    #[test]
    fn agrees_with_brute_force() {
        let mut s = 7u64;
        for _ in 0..400 {
            let c: Vec<(f64, f64, f64)> =
                (0..4).map(|_| (rng(&mut s) * 2.0 - 1.0, rng(&mut s) * 20.0, rng(&mut s) * 6.3)).collect();
            let off = rng(&mut s) - 0.5;
            let f = |t: f64| off + c.iter().map(|(a, w, p)| a * (w * t + p).sin()).sum::<f64>();
            let lip: f64 = c.iter().map(|(a, w, _)| (a * w).abs()).sum();
            let r = positive_spans(&f, lip, 0.0, 3.0, 1e-6, 1e-7, 1e-12);
            let has = |v: &[(f64, f64)], t: f64| v.iter().any(|x| x.0 <= t && t <= x.1);
            for i in 0..=3000 {
                let t = i as f64 * 0.001;
                let v = f(t);
                if has(&r.yes, t) {
                    assert!(v > 0.0)
                } else if !has(&r.open, t) {
                    assert!(v <= 0.0)
                }
            }
            assert!(r.open.iter().map(|x| x.1 - x.0).sum::<f64>() < 1e-3);
        }
    }
    #[test]
    fn linear_is_exact() {
        let mut s = 3u64;
        for _ in 0..2000 {
            let e: Vec<(f64, f64)> = (0..4).map(|_| (rng(&mut s) * 2.0 - 0.8, rng(&mut s) * 2.0 - 0.8)).collect();
            let r = all_positive_linear(&e, 1.0, 3.0);
            for i in 0..=200 {
                let k = i as f64 / 200.0;
                let m = e.iter().map(|(u, v)| u + (v - u) * k).fold(f64::MAX, f64::min);
                let t = 1.0 + 2.0 * k;
                if m > 1e-9 {
                    let r = r.unwrap();
                    assert!(r.0 <= t && t <= r.1)
                } else if m < -1e-9 {
                    assert!(r.is_none_or(|r| t <= r.0 + 1e-9 || t >= r.1 - 1e-9))
                }
            }
        }
    }
    #[test]
    fn span_sets_match_a_point_test() {
        let mut s = 11u64;
        for _ in 0..500 {
            let mut set = |n: usize| {
                merge(
                    (0..n)
                        .map(|_| {
                            let a = (rng(&mut s) * 100.0).floor();
                            (a, a + 1.0 + (rng(&mut s) * 9.0).floor())
                        })
                        .collect(),
                    0.0,
                )
            };
            let (a, b) = (set(6), set(5));
            let (both, not_a) = (intersect(&a, &b), complement(&a, 0.0, 110.0));
            let has = |v: &[(f64, f64)], t: f64| v.iter().any(|x| x.0 < t && t < x.1);
            for i in 0..110 {
                let t = i as f64 + 0.5;
                assert_eq!(has(&both, t), has(&a, t) && has(&b, t));
                assert_eq!(has(&not_a, t), !has(&a, t));
            }
        }
    }
    #[test]
    fn root_is_found_and_absence_is_said() {
        let r = root(&|x| x * x * x - 2.0, 0.0, 2.0, 1e-12).unwrap();
        assert!((r - 2f64.cbrt()).abs() < 1e-11);
        assert_eq!(root(&|x| x * x + 1.0, -1.0, 1.0, 1e-9), None);
        assert_eq!(root(&|x| x, 0.0, 1.0, 1e-9), Some(0.0));
    }
}
