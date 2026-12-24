//! Colour by the WCAG 2 definitions. Channels are sRGB codes from 0 to 255, alpha from 0 to 1, straight (not premultiplied).
//! Layers are mixed on the sRGB codes, as a 2D canvas and CSS do.
use crate::model::Paint;

pub type Rgb = [f64; 3];

/// One sRGB code, 0..255, to linear light, 0..1.
pub fn linear(code: f64) -> f64 {
    let c = (code / 255.0).clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG relative luminance, 0 (black) to 1 (white).
pub fn luminance(c: Rgb) -> f64 {
    0.2126 * linear(c[0]) + 0.7152 * linear(c[1]) + 0.0722 * linear(c[2])
}

/// WCAG contrast of two luminances, 1 to 21.
pub fn contrast(a: f64, b: f64) -> f64 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// c with alpha a, laid over an opaque ground.
pub fn over(c: Rgb, a: f64, ground: Rgb) -> Rgb {
    [0, 1, 2].map(|i| c[i] * a + ground[i] * (1.0 - a))
}

/// A colour known only to lie between lo and hi, channel by channel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub lo: Rgb,
    pub hi: Rgb,
}

impl Range {
    /// nothing is known
    pub const ANY: Range = Range { lo: [0.0; 3], hi: [255.0; 3] };

    pub fn exact(c: Rgb) -> Range {
        Range { lo: c, hi: c }
    }
    /// the smallest range that holds both
    pub fn join(self, o: Range) -> Range {
        Range { lo: [0, 1, 2].map(|i| self.lo[i].min(o.lo[i])), hi: [0, 1, 2].map(|i| self.hi[i].max(o.hi[i])) }
    }
    /// this colour, with an alpha between a.0 and a.1, laid over ground. The result holds every possible mix:
    /// c a + g (1 - a) is linear in each of c, a and g, so its ends lie at corners.
    pub fn over(self, a: (f64, f64), ground: Range) -> Range {
        let mix = |c: f64, g: f64, a: f64| c * a + g * (1.0 - a);
        Range {
            lo: [0, 1, 2].map(|i| mix(self.lo[i], ground.lo[i], a.0).min(mix(self.lo[i], ground.lo[i], a.1))),
            hi: [0, 1, 2].map(|i| mix(self.hi[i], ground.hi[i], a.0).max(mix(self.hi[i], ground.hi[i], a.1))),
        }
    }
    /// smallest and largest luminance. Luminance rises with every channel, so the ends decide it.
    pub fn luminance(self) -> (f64, f64) {
        (luminance(self.lo), luminance(self.hi))
    }
}

/// CIE L*a*b* of an sRGB colour under D65: lightness 0 to 100, and two axes of colour.
pub fn lab(c: Rgb) -> [f64; 3] {
    let [r, g, b] = c.map(linear);
    let f = |v: f64| if v > 216.0 / 24389.0 { v.cbrt() } else { (24389.0 / 27.0 * v + 16.0) / 116.0 };
    let x = f((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047);
    let y = f(0.2126 * r + 0.7152 * g + 0.0722 * b);
    let z = f((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883);
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}
/// The CIE76 difference between two sRGB colours: their distance in L*a*b*. About 2.3 is the least an eye tells apart.
pub fn delta_e(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (lab(a), lab(b));
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Smallest and largest contrast between two luminance ranges.
pub fn contrast_range(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let least = if a.0 <= b.1 && b.0 <= a.1 { 1.0 } else { contrast(a.0, b.1).min(contrast(a.1, b.0)) };
    (least, contrast(a.0, b.1).max(contrast(a.1, b.0)))
}

/// The colours a paint can have anywhere, and the range of its alpha. None: unknown.
pub fn paint_range(p: Option<&Paint>) -> (Range, (f64, f64)) {
    let of = |c: &[f64; 4]| (Range::exact([c[0], c[1], c[2]]), (c[3], c[3]));
    let join =
        |a: (Range, (f64, f64)), b: (Range, (f64, f64))| (a.0.join(b.0), (a.1 .0.min(b.1 .0), a.1 .1.max(b.1 .1)));
    match p {
        None => (Range::ANY, (0.0, 1.0)),
        Some(Paint::Solid(c)) => of(c),
        Some(Paint::Range { range }) => join(of(&range[0]), of(&range[1])),
        Some(Paint::Linear { stops, .. }) => {
            stops.iter().map(|s| of(&s.1)).reduce(join).unwrap_or((Range::ANY, (0.0, 1.0)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::Rng;

    #[test]
    fn known_values() {
        assert!((contrast(luminance([255.0; 3]), luminance([0.0; 3])) - 21.0).abs() < 1e-12);
        // #767676 on white is the well-known grey just above 4.5
        let r = contrast(luminance([118.0; 3]), 1.0);
        assert!(r > 4.5 && r < 4.6, "{r}");
        assert_eq!(over([255.0, 0.0, 0.0], 0.5, [0.0, 0.0, 255.0]), [127.5, 0.0, 127.5]);
        assert_eq!(luminance([0.0, 255.0, 0.0]), 0.7152);
    }

    #[test]
    fn a_range_holds_every_mix_and_no_more_than_needed() {
        let mut r = Rng(5);
        for _ in 0..500 {
            let mut range = || {
                let (a, b) = ([0; 3].map(|_| r.range(0.0, 255.0)), [0; 3].map(|_| r.range(0.0, 255.0)));
                Range::exact(a).join(Range::exact(b))
            };
            let (c, g, other) = (range(), range(), range());
            let (a0, a1) = (r.unit(), r.unit());
            let a = (a0.min(a1), a0.max(a1));
            let out = c.over(a, g);
            let ratio = contrast_range(out.luminance(), other.luminance());
            let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
            for k in 0..200 {
                // corners first, then the inside
                let mut pick = |x: f64, y: f64| if k < 100 { [x, y][r.below(2)] } else { r.range(x, y) };
                let al = pick(a.0, a.1);
                let col = [0, 1, 2].map(|i| pick(c.lo[i], c.hi[i]));
                let gr = [0, 1, 2].map(|i| pick(g.lo[i], g.hi[i]));
                let ot = [0, 1, 2].map(|i| pick(other.lo[i], other.hi[i]));
                let m = over(col, al, gr);
                for i in 0..3 {
                    assert!(m[i] >= out.lo[i] - 1e-9 && m[i] <= out.hi[i] + 1e-9);
                    lo[i] = lo[i].min(m[i]);
                    hi[i] = hi[i].max(m[i]);
                }
                let q = contrast(luminance(m), luminance(ot));
                assert!(q >= ratio.0 - 1e-9 && q <= ratio.1 + 1e-9);
            }
            for i in 0..3 {
                assert!(lo[i] - out.lo[i] < 1e-6 && out.hi[i] - hi[i] < 1e-6, "the range is wider than the mixes");
            }
        }
    }
}
