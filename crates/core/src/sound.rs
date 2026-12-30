//! The sound of a film: how a recorder turns samples into the line `sound`, and the levels that checks read from that line.
//! Everything here is arithmetic on the samples: no file, no clock and no other program. See docs/FORMAT.md, section 9.
//!
//! Loudness and true peak follow Recommendation ITU-R BS.1770-4. Its two filters are given there as a table for 48 kHz.
//! Other rates need other numbers with the same response, so the table is turned back into the analogue filter it stands
//! for and that one is made again at the rate of the film.
use crate::model::Sound;
use std::{collections::BTreeMap, f64::consts::PI};

/// Steps a second of `level` and `edge`.
pub const FINE: u32 = 200;
/// Steps a second of `loud` and `peak`.
pub const COARSE: u32 = 10;
/// Hundredths of a decibel that stand for silence.
pub const SILENCE: i32 = -12_000;
/// The largest value of a 16-bit sample. A sample at or over it cannot be told from one that was cut off there.
pub const FULL: f64 = 32767.0 / 32768.0;
/// Filters of BS.1770 below this rate would have their corner over half of it.
const LEAST_RATE: u32 = 8000;

/// How many steps a sound of n samples has.
pub fn steps(n: u64, rate: u32, a_second: u32) -> usize {
    if n == 0 {
        return 0;
    }
    ((n - 1) * a_second as u64 / rate as u64) as usize + 1
}
/// Hundredths of a decibel of a power, where 1 is 0 dB.
fn decibel(power: f64) -> i32 {
    if power <= 1e-12 {
        SILENCE
    } else {
        ((1000.0 * power.log10()).round() as i32).clamp(SILENCE, -SILENCE)
    }
}
/// The power of so many decibels.
pub fn power(db: f64) -> f64 {
    10f64.powf(db / 10.0)
}

// ---------- filters ----------
#[derive(Clone)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
}
impl Biquad {
    /// The filter that has these numbers at 48 kHz, at another rate. With s = (1 - 1/z) / (1 + 1/z) / k the response is
    /// (n2 s^2 + n1 s + n0) / (s^2 + s/q + 1), and k is the tangent of half the corner in radians a sample.
    fn from_48k(b: [f64; 3], a: [f64; 2], rate: u32) -> Biquad {
        let k2 = (1.0 + a[0] + a[1]) / (1.0 - a[0] + a[1]);
        let (k, a0) = (k2.sqrt(), 4.0 / (1.0 - a[0] + a[1]));
        let over_q = a0 * (1.0 - a[1]) / 2.0 / k;
        let n2 = a0 * (b[0] - b[1] + b[2]) / 4.0;
        let n1 = a0 * (b[0] - b[2]) / 2.0 / k;
        let n0 = a0 * (b[0] + b[1] + b[2]) / 4.0 / k2;
        let k = (k.atan() * 48_000.0 / rate as f64).tan();
        let a0 = 1.0 + over_q * k + k * k;
        Biquad {
            b: [(n2 + n1 * k + n0 * k * k) / a0, 2.0 * (n0 * k * k - n2) / a0, (n2 - n1 * k + n0 * k * k) / a0],
            a: [2.0 * (k * k - 1.0) / a0, (1.0 - over_q * k + k * k) / a0],
            x: [0.0; 2],
            y: [0.0; 2],
        }
    }
    fn go(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1]
            - self.a[0] * self.y[0]
            - self.a[1] * self.y[1];
        (self.x, self.y) = ([x, self.x[0]], [y, self.y[0]]);
        y
    }
}
/// BS.1770-4, annex 1, tables 1 and 2.
fn k_weight(rate: u32) -> [Biquad; 2] {
    [
        Biquad::from_48k(
            [1.53512485958697, -2.69169618940638, 1.19839281085285],
            [-1.69065929318241, 0.73248077421585],
            rate,
        ),
        Biquad::from_48k([1.0, -2.0, 1.0], [-1.99004745483398, 0.99007225036621], rate),
    ]
}

const TAPS: usize = 24;
/// Three points between two samples, for four times the rate: a sinc under a Kaiser window. The ripple is under 0.01 dB up
/// to 0.41 of the rate, which is 20 kHz at 48 kHz.
fn between() -> [[f64; TAPS]; 3] {
    let bessel = |x: f64| {
        let (mut sum, mut term) = (1.0, 1.0);
        for i in 1..30 {
            term *= (x / 2.0 / i as f64).powi(2);
            sum += term;
        }
        sum
    };
    let mut all = [[0.0; TAPS]; 3];
    for (p, h) in all.iter_mut().enumerate() {
        let at = (TAPS / 2 - 1) as f64 + (p + 1) as f64 / 4.0;
        for (i, v) in h.iter_mut().enumerate() {
            let d = i as f64 - at;
            let edge = 1.0 - (d / (TAPS as f64 / 2.0)).powi(2);
            *v = (PI * d).sin() / (PI * d) * bessel(6.2 * edge.max(0.0).sqrt()) / bessel(6.2);
        }
        let sum: f64 = h.iter().sum();
        h.iter_mut().for_each(|v| *v /= sum);
    }
    all
}

// ---------- the meter ----------
struct Channel {
    weigh: [Biquad; 2],
    /// the last samples, twice in a row, so that TAPS of them always lie side by side
    past: [f64; 2 * TAPS],
    /// the sum of the fine step that is open, and of each one before: they tell a constant offset, which is no sound
    sum: f64,
    sums: Vec<f32>,
    last: [f64; 2],
    /// how many samples on end were at full scale, and the coarse step in which that began
    full: (u32, u32),
}
/// Takes the samples of a sound in pieces and gives the line `sound` at the end.
pub struct Meter {
    rate: u32,
    channels: Vec<Channel>,
    weights: Option<Vec<f64>>,
    between: [[f64; TAPS]; 3],
    /// samples so far
    n: u64,
    /// sum of squares, largest edge, and how many samples, of the fine step that is open
    fine: (f64, f64, u32),
    coarse: (f64, u32),
    /// sum of squares and number of samples of each fine step
    level: Vec<(f64, u32)>,
    edge: Vec<i32>,
    loud: Vec<i32>,
    peak: Vec<f64>,
    full: BTreeMap<u32, u32>,
}
impl Meter {
    /// weights: what each channel counts in the loudness (BS.1770-4, table 3: 1 in front, 1.41 at the sides, 0 for the low
    /// frequency channel). None when nobody knows where the channels belong: then there is no loudness.
    pub fn new(rate: u32, channels: usize, weights: Option<Vec<f64>>) -> Result<Meter, String> {
        if rate == 0 || channels == 0 {
            return Err("a sound needs a rate and a channel".into());
        }
        if weights.as_ref().is_some_and(|w| w.len() != channels) {
            return Err("there must be one weight for each channel".into());
        }
        let one = || Channel {
            weigh: k_weight(rate.max(LEAST_RATE)),
            past: [0.0; 2 * TAPS],
            sum: 0.0,
            sums: vec![],
            last: [0.0; 2],
            full: (0, 0),
        };
        Ok(Meter {
            rate,
            channels: (0..channels).map(|_| one()).collect(),
            weights: weights.filter(|_| rate >= LEAST_RATE),
            between: between(),
            n: 0,
            fine: (0.0, 0.0, 0),
            coarse: (0.0, 0),
            level: vec![],
            edge: vec![],
            loud: vec![],
            peak: vec![],
            full: BTreeMap::new(),
        })
    }
    pub fn channels(&self) -> usize {
        self.channels.len()
    }
    /// Samples of all channels in turn, from -1 to 1. A decoder may give more than 1, and that is kept. What is no number
    /// counts as 0.
    pub fn push(&mut self, turn: &[f32]) {
        for all in turn.chunks_exact(self.channels.len()) {
            self.one(all);
        }
    }
    fn one(&mut self, all: &[f32]) {
        let (n, rate) = (self.n, self.rate as u64);
        if n > 0 && n * FINE as u64 / rate != (n - 1) * FINE as u64 / rate {
            self.close_fine();
        }
        if n > 0 && n * COARSE as u64 / rate != (n - 1) * COARSE as u64 / rate {
            self.close_coarse();
        }
        let now = (n * COARSE as u64 / rate) as u32;
        for (c, x) in all.iter().enumerate() {
            let x = if x.is_finite() { (*x as f64).clamp(-1e6, 1e6) } else { 0.0 };
            let ch = &mut self.channels[c];
            ch.sum += x;
            self.fine.0 += x * x;
            // how far the last sample stood out of the line between its neighbours: a step of 1 gives 1
            self.fine.1 = self.fine.1.max((x - 2.0 * ch.last[0] + ch.last[1]).abs());
            ch.last = [x, ch.last[0]];
            if let Some(w) = self.weights.as_ref().map(|w| w[c]).filter(|w| *w > 0.0) {
                let y = ch.weigh[0].go(x);
                let y = ch.weigh[1].go(y);
                self.coarse.0 += w * y * y;
            }
            if x.abs() >= FULL {
                if ch.full.0 == 0 {
                    ch.full.1 = now;
                }
                ch.full.0 += 1;
                let most = self.full.entry(ch.full.1).or_default();
                *most = (*most).max(ch.full.0);
            } else {
                ch.full.0 = 0;
            }
            peak(&mut self.peak, now as usize, x.abs());
        }
        self.points(all.iter().map(|x| if x.is_finite() { (*x as f64).clamp(-1e6, 1e6) } else { 0.0 }), n);
        self.fine.2 += 1;
        self.coarse.1 += 1;
        self.n += 1;
    }
    /// The points between the samples n - TAPS / 2 and the one after it.
    fn points(&mut self, all: impl Iterator<Item = f64>, n: u64) {
        let slot = (n % TAPS as u64) as usize;
        let at = n.checked_sub(TAPS as u64 / 2).map(|k| (k * COARSE as u64 / self.rate as u64) as usize);
        for (ch, x) in self.channels.iter_mut().zip(all) {
            ch.past[slot] = x;
            ch.past[slot + TAPS] = x;
            let line = &ch.past[slot + 1..slot + 1 + TAPS];
            for h in &self.between {
                let v: f64 = h.iter().zip(line).map(|(a, b)| a * b).sum();
                peak(&mut self.peak, at.unwrap_or(0), v.abs());
            }
        }
    }
    fn close_fine(&mut self) {
        let (sum, edge, n) = std::mem::take(&mut self.fine);
        self.level.push((sum, n));
        for c in &mut self.channels {
            c.sums.push(std::mem::take(&mut c.sum) as f32);
        }
        self.edge.push(decibel(edge * edge));
    }
    fn close_coarse(&mut self) {
        let (sum, n) = std::mem::take(&mut self.coarse);
        if self.weights.is_some() {
            // -0.691 dB makes a sine of 997 Hz read as its own level (BS.1770-4, equation 2)
            self.loud.push(if sum > 0.0 { (decibel(sum / n.max(1) as f64) - 69).max(SILENCE) } else { SILENCE });
        }
    }
    /// The line for the film. start: when the first sample is heard, in seconds of the film.
    pub fn finish(mut self, start: f64) -> Option<Sound> {
        if self.n == 0 {
            return None;
        }
        let n = self.n;
        for k in 0..TAPS as u64 / 2 {
            let none = vec![0.0; self.channels.len()];
            self.points(none.into_iter(), n + k);
        }
        self.close_fine();
        self.close_coarse();
        self.peak.truncate(steps(n, self.rate, COARSE));
        // the mean of each channel over the whole sound is taken off, where that leaves less, so that silence stays silence
        // in a sound with rumble: the sum of (x - m)^2 is the sum of x^2 - 2 m times the sum of x + n m^2
        let means: Vec<f64> =
            self.channels.iter().map(|c| c.sums.iter().map(|s| *s as f64).sum::<f64>() / n as f64).collect();
        let level = |(k, (sum, n)): (usize, &(f64, u32))| {
            let off = self
                .channels
                .iter()
                .zip(&means)
                .map(|(c, m)| (*n as f64 * m - 2.0 * c.sums[k] as f64) * m)
                .sum::<f64>();
            let mean = (sum + off.min(0.0)) / (*n as f64 * self.channels.len() as f64);
            // what is left of an offset by rounding is no sound
            decibel(if mean > 1e-7 * sum / *n as f64 { mean } else { 0.0 })
        };
        let level = self.level.iter().enumerate().map(level).collect();
        Some(Sound {
            rate: self.rate,
            channels: self.channels.len() as u32,
            start,
            duration: n as f64 / self.rate as f64,
            level,
            edge: self.edge,
            loud: self.loud,
            peak: self.peak.iter().map(|p| decibel(p * p)).collect(),
            full: self.full.into_iter().filter(|(_, n)| *n > 1).map(|(k, n)| [k, n]).collect(),
            begun: false,
            goes_on: false,
        })
    }
}
fn peak(list: &mut Vec<f64>, k: usize, v: f64) {
    if list.len() <= k {
        list.resize(k + 1, 0.0);
    }
    list[k] = list[k].max(v);
}

// ---------- what a check reads ----------
/// Loudness of the whole sound in LUFS (BS.1770-4, equations 3 to 7): blocks of 0.4 s, one every 0.1 s, first those over
/// -70 LUFS, then those that are no more than 10 under the mean of the first. None: no such block, or no `loud`.
pub fn loudness(s: &Sound) -> Option<f64> {
    // a step that the end cuts short belongs to no whole block
    let whole = ((s.duration * COARSE as f64 + 1e-6) as usize).min(s.loud.len());
    let p: Vec<f64> =
        s.loud[..whole].iter().map(|v| if *v <= SILENCE { 0.0 } else { power(*v as f64 / 100.0) }).collect();
    gated(p.windows(4).map(|w| w.iter().sum::<f64>() / 4.0).collect())
}
/// The level of the sound itself in dBFS: the mean power of the steps of `level` that are over -70 dBFS and no more than
/// 10 dB under the mean of those. Every limit that is relative is counted from it, so a film that is turned up or down gets
/// the same verdict. None: silence.
pub fn own(s: &Sound) -> Option<f64> {
    gated(s.level.iter().map(|v| if *v <= SILENCE { 0.0 } else { power(*v as f64 / 100.0) }).collect())
}
fn gated(p: Vec<f64>) -> Option<f64> {
    let mean = |over: f64| {
        let (sum, n) = p.iter().filter(|x| **x > over).fold((0.0, 0), |(s, n), x| (s + x, n + 1));
        (n > 0).then(|| sum / n as f64)
    };
    let first = mean(power(-70.0))?;
    mean(power(-70.0).max(first / 10.0)).map(|x| 10.0 * x.log10())
}

/// Weights of BS.1770-4 for a layout by the name that ffmpeg gives it. None: not in the Recommendation, or unknown.
pub fn weights(layout: &str, channels: usize) -> Option<Vec<f64>> {
    let side = 1.41;
    let w: &[f64] = match (layout, channels) {
        ("mono", _) | ("" | "unknown", 1) => &[1.0],
        ("stereo" | "downmix", _) | ("" | "unknown", 2) => &[1.0, 1.0],
        ("2.1", _) => &[1.0, 1.0, 0.0],
        ("3.0", _) => &[1.0, 1.0, 1.0],
        ("quad" | "quad(side)", _) => &[1.0, 1.0, side, side],
        ("5.0" | "5.0(side)", _) => &[1.0, 1.0, 1.0, side, side],
        ("5.1" | "5.1(side)", _) => &[1.0, 1.0, 1.0, 0.0, side, side],
        _ => return None,
    };
    (w.len() == channels).then(|| w.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{wave, Rng};

    /// Both channels alike: pieces of a tone at levels in dBFS of their peak, as in the test signals of EBU Tech 3341.
    fn tones(rate: u32, hz: f64, parts: &[(f64, f64)]) -> Sound {
        let ends: Vec<(f64, f64)> = parts
            .iter()
            .scan(0.0, |t, (len, db)| {
                *t += len;
                Some((*t, 10f64.powf(db / 20.0)))
            })
            .collect();
        let long = ends.last().unwrap().0;
        wave(rate, 2, long, |_, t| {
            let a = ends.iter().find(|e| t < e.0).map_or(0.0, |e| e.1);
            a * (2.0 * PI * hz * t).sin()
        })
    }

    #[test]
    fn the_filters_of_the_recommendation_come_back_at_48_khz() {
        let [a, b] = k_weight(48_000);
        let near = |x: f64, y: f64| assert!((x - y).abs() < 1e-11, "{x} and {y}");
        for (x, y) in a.b.iter().zip([1.53512485958697, -2.69169618940638, 1.19839281085285]) {
            near(*x, y)
        }
        for (x, y) in
            a.a.iter().chain(&b.a).zip([-1.69065929318241, 0.73248077421585, -1.99004745483398, 0.99007225036621])
        {
            near(*x, y)
        }
        for (x, y) in b.b.iter().zip([1.0, -2.0, 1.0]) {
            near(*x, y)
        }
    }

    #[test]
    fn loudness_agrees_with_the_test_signals_of_the_ebu() {
        // Tech 3341, table 1, signals 1 to 5; tolerance 0.1 LU. Each part is a fifth as long, so the gates see the same shares
        let signals: [(&[(f64, f64)], f64); 5] = [
            (&[(20.0, -23.0)], -23.0),
            (&[(20.0, -33.0)], -33.0),
            (&[(10.0, -36.0), (60.0, -23.0), (10.0, -36.0)], -23.0),
            (&[(10.0, -72.0), (10.0, -36.0), (60.0, -23.0), (10.0, -36.0), (10.0, -72.0)], -23.0),
            (&[(20.0, -26.0), (20.1, -20.0), (20.0, -26.0)], -23.0),
        ];
        for (parts, want) in signals {
            let parts: Vec<(f64, f64)> = parts.iter().map(|p| (p.0 / 5.0, p.1)).collect();
            let l = loudness(&tones(48_000, 1000.0, &parts)).unwrap();
            assert!((l - want).abs() <= 0.1, "{parts:?}: {l} LUFS, not {want}");
        }
        // the same response at other rates, at a low, a middle and a high tone
        for hz in [60.0, 1000.0, 3000.0] {
            let at = |rate| loudness(&tones(rate, hz, &[(1.0, -23.0)])).unwrap();
            for (rate, most) in [(8000, 0.3), (16_000, 0.3), (22_050, 0.1), (44_100, 0.1), (96_000, 0.1)] {
                let off = at(rate) - at(48_000);
                assert!(off.abs() <= most, "{hz} Hz at {rate}: off by {off}");
            }
        }
        // BS.1770-4, annex 1: a sine of 997 Hz at full scale in one front channel reads -3.01
        let one = wave(48_000, 2, 5.0, |c, t| if c == 0 { (2.0 * PI * 997.0 * t).sin() } else { 0.0 });
        assert!((loudness(&one).unwrap() + 3.01).abs() < 0.02);
    }

    #[test]
    fn the_true_peak_agrees_with_the_test_signals_of_the_ebu() {
        // Tech 3341, table 1, signals 15 to 19: +0.2 / -0.4 dB
        let part = |rate: f64, over: f64, amp: f64, turn: f64| {
            wave(rate as u32, 2, 1.0, move |_, t| {
                let fade = (t / 0.01).min((1.0 - t) / 0.01).clamp(0.0, 1.0);
                fade * amp * (2.0 * PI * rate / over * t + turn * PI / 180.0).sin()
            })
        };
        for rate in [44_100.0, 48_000.0] {
            for (over, amp, turn, want) in [
                (4.0, 0.5, 0.0, -6.0),
                (4.0, 0.5, 45.0, -6.0),
                (6.0, 0.5, 60.0, -6.0),
                (8.0, 0.5, 67.5, -6.0),
                (4.0, 1.41, 45.0, 3.0),
            ] {
                let p = *part(rate, over, amp, turn).peak.iter().max().unwrap() as f64 / 100.0;
                assert!((want - 0.4..=want + 0.2).contains(&p), "rate / {over}, {turn} degrees: {p} dBTP, not {want}");
            }
        }
    }

    #[test]
    fn every_step_is_there_and_time_does_not_drift() {
        let mut r = Rng(3);
        for _ in 0..60 {
            let rate = [8000, 11_025, 22_050, 44_100, 48_000][r.below(5)];
            let n = 1 + r.below(rate as usize) as u64;
            let mut m = Meter::new(rate, 1, weights("mono", 1)).unwrap();
            m.push(&vec![0.5; n as usize]);
            let s = m.finish(0.0).unwrap();
            assert_eq!((s.level.len(), s.edge.len()), (steps(n, rate, FINE), steps(n, rate, FINE)));
            assert_eq!((s.loud.len(), s.peak.len()), (steps(n, rate, COARSE), steps(n, rate, COARSE)));
            assert_eq!(s.duration, n as f64 / rate as f64);
        }
        // one loud sample shows in its own step
        for at in [0.0, 1.2345, 7.77, 9.999] {
            let s = wave(44_100, 1, 10.0, |_, t| if (t - at).abs() < 0.5 / 44_100.0 { 0.5 } else { 0.0 });
            let k = (0..s.edge.len()).max_by_key(|k| (s.edge[*k], usize::MAX - *k)).unwrap();
            assert!((k as f64 / FINE as f64 - at).abs() <= 0.006, "{at} was found at step {k}");
        }
    }

    #[test]
    fn runs_at_full_scale_are_counted_for_each_channel() {
        let n = |t: f64| (t * 48_000.0).round() as i64;
        let s = wave(48_000, 2, 1.0, |c, t| match (c, n(t)) {
            (0, 100..=104) | (1, 105..=106) | (0, 30_000) => 1.0,
            (1, 40_000..=40_002) => -1.2,
            _ => 0.1,
        });
        assert_eq!(s.full, [[0, 5], [8, 3]]);
        // the largest sample is 1.2, which is 1.58 dB, and the wave between the samples goes higher
        assert!((158..300).contains(s.peak.iter().max().unwrap()));
    }

    #[test]
    fn a_constant_offset_is_no_sound_and_odd_numbers_do_no_harm() {
        let s = wave(48_000, 1, 2.0, |_, _| 0.3);
        assert!(s.level.iter().all(|v| *v == SILENCE), "{:?}", &s.level[..4]);
        // and silence stays silence when the rest has a mean of its own
        let s = wave(48_000, 1, 2.0, |_, t| if t < 1.0 { 0.3 + 0.1 * (300.0 * t).sin() } else { 0.0 });
        assert!(s.level[201..].iter().all(|v| *v == SILENCE) && s.level[100] > -4000);
        let mut m = Meter::new(48_000, 1, None).unwrap();
        m.push(&[f32::NAN, f32::INFINITY, -f32::MAX, 0.0]);
        let s = m.finish(0.0).unwrap();
        assert!(s.loud.is_empty() && loudness(&s).is_none());
        assert!(Meter::new(48_000, 2, None).unwrap().finish(0.0).is_none());
        assert_eq!(weights("7.1", 8), None);
        assert_eq!(weights("5.1", 2), None);
    }
}
