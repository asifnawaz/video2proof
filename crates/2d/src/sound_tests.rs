//! Tests of the sound checks. The waves are made here from sines and noise with a seed.
use super::*;
use film_core::{
    config::{Config, Loudness},
    model::{Intent, Line, Pixels, Sample},
    report::CheckReport,
    testkit::{at, one, rated, scaled, shifted, wave, Make, Rng},
};
use std::f64::consts::PI;

const RATE: u32 = 16_000;

fn film(s: Sound, seconds: f64) -> Film {
    let mut m = Make::frames([320.0, 180.0], 25.0, seconds, |_, t| at(t));
    m.def(Line::Sound(s));
    m.build()
}
fn same(s: Sound) -> Film {
    let long = s.duration;
    film(s, long)
}
fn cfg(toml: &str) -> Config {
    Config::parse(toml).unwrap()
}
fn run(c: impl Check + 'static, f: &Film) -> CheckReport {
    one(Box::new(c), f, &Config::default())
}
fn verdict(c: impl Check + 'static, f: &Film, toml: &str) -> Verdict {
    one(Box::new(c), f, &cfg(toml)).verdict
}
fn times(r: &CheckReport) -> Vec<f64> {
    r.findings.iter().map(|f| f.from).collect()
}
fn sine(hz: f64, t: f64) -> f64 {
    (2.0 * PI * hz * t).sin()
}
/// The same noise at the same time, from -1 to 1.
fn hiss(t: f64) -> f64 {
    Rng((t * RATE as f64).round() as u64).unit() * 2.0 - 1.0
}
fn db(x: f64) -> f64 {
    10f64.powf(x / 20.0)
}
/// A tone from a to b with a fade of so many seconds at both ends.
fn part(t: f64, a: f64, b: f64, fade: f64) -> f64 {
    if t < a || t >= b {
        return 0.0;
    }
    if fade == 0.0 {
        1.0
    } else {
        ((t - a) / fade).min((b - t) / fade).min(1.0)
    }
}

/// No sound in the film: every check of sound says so, and none of them passes.
#[test]
fn a_film_without_sound_is_skipped() {
    let f = Make::frames([320.0, 180.0], 25.0, 1.0, |_, t| at(t)).build();
    let all: Vec<_> = checks().into_iter().filter(|c| c.law().id.starts_with("sound.")).collect();
    assert_eq!(all.len(), 9);
    for c in all {
        let r = one(c, &f, &cfg("loudness = \"ebu-r128\""));
        let why = r.skipped.unwrap_or_default();
        assert!(r.verdict == Verdict::Skip && why.contains("the sound of a video"), "{}: {why}", r.id);
    }
}

// ---------------------------------------------------------------- loud
#[test]
fn good_sound_loud() {
    let f = same(wave(48_000, 2, 3.0, |_, t| db(-16.0) * sine(1000.0, t)));
    assert_eq!(verdict(Loud, &f, "[check.\"sound.loud\"]\ntarget = -16"), Verdict::Pass);
    let named = |n: &str| Config { loudness: Some(Loudness::named(n).unwrap()), ..Default::default() };
    assert_eq!(one(Box::new(Loud), &f, &named("apple-podcasts")).verdict, Verdict::Pass);
    // no target, no verdict: only the number
    let r = run(Loud, &f);
    assert_eq!(r.verdict, Verdict::Skip);
    assert!(r.skipped.unwrap().contains("-16.0 LUFS"));
    let r = one(Box::new(Loud), &f, &named("spotify"));
    assert!(r.verdict == Verdict::Skip && r.skipped.unwrap().contains("2.0 LU under the -14 of spotify"));
    // silence has no loudness
    let r = one(Box::new(Loud), &same(wave(RATE, 1, 1.0, |_, _| 0.0)), &named("ebu-r128"));
    assert!(r.verdict == Verdict::Skip && r.skipped.unwrap().contains("silent"));
}
#[test]
fn bad_sound_loud() {
    let f = same(wave(48_000, 2, 3.0, |_, t| db(-16.0) * sine(1000.0, t)));
    let r = one(Box::new(Loud), &f, &cfg("loudness = \"ebu-r128\""));
    assert_eq!(r.verdict, Verdict::Fail);
    assert!(r.findings[0].message.contains("over the limit of -22"), "{}", r.findings[0].message);
    assert_eq!(verdict(Loud, &f, "[check.\"sound.loud\"]\ntarget = -14\nwithin = 1"), Verdict::Fail);
    // a number of the user comes before a named profile
    assert_eq!(verdict(Loud, &f, "loudness = \"ebu-r128\"\n[check.\"sound.loud\"]\ntarget = -16"), Verdict::Pass);
    // six channels in an order that nobody knows
    let mut odd = f.clone();
    odd.sound.as_mut().unwrap().loud.clear();
    assert_eq!(verdict(Loud, &odd, "loudness = \"ebu-r128\""), Verdict::Unsure);
}
/// BS.1770-4 written down once more: both filters by the table for 48 kHz in another form, blocks summed from the samples.
fn slow_loudness(x: &[f64]) -> Option<f64> {
    let mut y = x.to_vec();
    for (b, a) in [
        ([1.53512485958697, -2.69169618940638, 1.19839281085285], [-1.69065929318241, 0.73248077421585]),
        ([1.0, -2.0, 1.0], [-1.99004745483398, 0.99007225036621]),
    ] {
        let (mut p, mut q) = (0.0, 0.0);
        for v in y.iter_mut() {
            let o = b[0] * *v + p;
            p = b[1] * *v - a[0] * o + q;
            q = b[2] * *v - a[1] * o;
            *v = o;
        }
    }
    let lufs = |z: f64| -0.691 + 10.0 * z.log10();
    let mut blocks: Vec<f64> = vec![];
    let mut k = 0;
    while k + 19_200 <= y.len() {
        blocks.push(y[k..k + 19_200].iter().map(|v| v * v).sum::<f64>() / 19_200.0);
        k += 4800;
    }
    let mean = |v: &Vec<f64>| v.iter().sum::<f64>() / v.len() as f64;
    blocks.retain(|z| lufs(*z) > -70.0);
    if blocks.is_empty() {
        return None;
    }
    let gate = lufs(mean(&blocks)) - 10.0;
    blocks.retain(|z| lufs(*z) > gate);
    Some(lufs(mean(&blocks)))
}
#[test]
fn prop_sound_loud() {
    let (mut r, mut near) = (Rng(11), 0);
    for _ in 0..40 {
        let parts: Vec<(f64, f64, f64)> =
            (0..3).map(|_| (db(r.range(-60.0, -6.0)), r.range(60.0, 9000.0), r.range(0.0, 0.3))).collect();
        let long = r.range(0.9, 2.4);
        let noise = r.below(1 << 30) as u64;
        let f = |t: f64| {
            let (a, hz, n) = parts[((t / long * 3.0) as usize).min(2)];
            a * (sine(hz, t) + n * (Rng(noise + (t * 48_000.0).round() as u64).unit() - 0.5))
        };
        let x: Vec<f64> =
            (0..(long * 48_000.0).round() as usize).map(|k| (f(k as f64 / 48_000.0) as f32) as f64).collect();
        let want = slow_loudness(&x);
        let s = wave(48_000, 1, long, |_, t| f(t));
        let got = loudness(&s);
        assert!((got.unwrap_or(-99.0) - want.unwrap_or(-99.0)).abs() < 0.02, "{got:?} {want:?}");
        let (Some(l), target) = (want, (r.range(-30.0, -10.0)).round()) else { continue };
        if ((l - target).abs() - 1.0).abs() < 0.12 {
            near += 1;
            continue;
        }
        let v = verdict(Loud, &same(s), &format!("[check.\"sound.loud\"]\ntarget = {target}"));
        assert_eq!(v == Verdict::Fail, (l - target).abs() > 1.0, "{l} against {target}");
    }
    println!("sound.loud: {near} left out near the limit");
}

// ---------------------------------------------------------------- peak
#[test]
fn good_sound_peak() {
    let f = same(wave(48_000, 2, 0.5, |_, t| 0.8 * sine(997.0, t)));
    assert_eq!(run(Peak, &f).verdict, Verdict::Pass);
    assert_eq!(verdict(Peak, &f, "loudness = \"ebu-r128\""), Verdict::Pass);
}
#[test]
fn bad_sound_peak() {
    // every sample is 0.92 at most, and the wave between them reaches 1.3
    let f = same(wave(48_000, 1, 0.5, |_, t| 1.3 * (2.0 * PI * 12_000.0 * t + PI / 4.0).sin()));
    let r = run(Peak, &f);
    assert_eq!(r.verdict, Verdict::Info);
    assert!((r.findings[0].measured - 2.28).abs() < 0.2, "{}", r.findings[0].measured);
    assert_eq!(verdict(Peak, &f, "[check.\"sound.peak\"]\npeak = -1"), Verdict::Fail);
    assert_eq!(verdict(Peak, &f, "loudness = \"spotify\""), Verdict::Fail);
}
#[test]
fn prop_sound_peak() {
    let (mut r, mut near) = (Rng(5), 0);
    for _ in 0..60 {
        let rate = [22_050u32, 44_100, 48_000][r.below(3)];
        let waves: Vec<(f64, f64, f64)> =
            (0..3).map(|_| (r.range(0.05, 0.5), r.range(50.0, 0.4 * rate as f64), r.range(0.0, 6.3))).collect();
        let long = 0.06;
        let f = |t: f64| {
            let edge = (t / 0.01).min((long - t) / 0.01).clamp(0.0, 1.0);
            edge * waves.iter().map(|(a, hz, p)| a * (2.0 * PI * hz * t + p).sin()).sum::<f64>()
        };
        // the wave itself, looked at 40 times as closely
        let top = (0..(long * rate as f64 * 40.0) as usize)
            .map(|k| f(k as f64 / 40.0 / rate as f64).abs())
            .fold(0.0, f64::max);
        let top = 20.0 * top.log10();
        let s = wave(rate, 1, long, |_, t| f(t));
        let got = *s.peak.iter().max().unwrap() as f64 / 100.0;
        // four points for each sample can miss the top of the highest tone by 0.45 dB
        assert!(got <= top + 0.1 && got >= top - 0.6, "{got} dBTP, and the wave has {top}");
        if (top + 1.0).abs() < 0.7 {
            near += 1;
            continue;
        }
        let v = verdict(Peak, &same(s), "[check.\"sound.peak\"]\npeak = -1");
        assert_eq!(v == Verdict::Fail, top > -1.0, "{top}");
    }
    println!("sound.peak: {near} left out near the limit");
}

// ---------------------------------------------------------------- clip
#[test]
fn good_sound_clip() {
    let f = same(wave(RATE, 1, 1.0, |_, t| 0.999 * sine(440.0, t)));
    assert_eq!(run(Clip, &f).verdict, Verdict::Pass);
}
#[test]
fn bad_sound_clip() {
    let f = same(wave(RATE, 2, 3.0, |c, t| {
        if c == 1 && t > 2.0 {
            (1.6 * sine(440.0, t)).clamp(-1.0, 1.0)
        } else {
            0.5 * sine(440.0, t)
        }
    }));
    let r = run(Clip, &f);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Info, 1));
    assert_eq!((r.findings[0].from, r.findings[0].to), (2.0, 3.0));
    assert_eq!(verdict(Clip, &f, "[check.\"sound.clip\"]\nsamples = 3"), Verdict::Fail);
    assert_eq!(verdict(Clip, &f, "[check.\"sound.clip\"]\nsamples = 40"), Verdict::Pass);
}
#[test]
fn prop_sound_clip() {
    let mut r = Rng(8);
    for _ in 0..80 {
        let n = 4000;
        let mut x = vec![0.2; n];
        for _ in 0..r.below(5) {
            let (a, len) = (r.below(n - 9), 1 + r.below(6));
            let v = if r.below(2) == 0 { 1.0 } else { -1.3 };
            x[a..a + len].iter_mut().for_each(|x| *x = v);
        }
        let s = wave(RATE, 1, n as f64 / RATE as f64, |_, t| x[(t * RATE as f64).round() as usize]);
        // by looking at every start
        let want = (0..n - 3).any(|k| x[k..k + 3].iter().all(|v| v.abs() >= 1.0));
        assert_eq!(verdict(Clip, &same(s), "[check.\"sound.clip\"]\nsamples = 3") == Verdict::Fail, want);
    }
}

// ---------------------------------------------------------------- start
#[test]
fn good_sound_start() {
    // a fade from silence, and a very quiet film
    for loud in [0.0, -40.0] {
        let f = same(wave(RATE, 1, 4.0, |_, t| db(loud) * 0.5 * (t / 2.0).min(1.0) * sine(300.0, t)));
        assert_eq!(run(Start, &f).verdict, Verdict::Pass);
    }
}
#[test]
fn bad_sound_start() {
    let f = same(wave(RATE, 1, 4.0, |_, t| if t < 1.5 { 0.0001 * hiss(t) } else { 0.5 * sine(300.0, t) }));
    let r = run(Start, &f);
    assert_eq!(r.verdict, Verdict::Info);
    assert!((r.findings[0].measured - 1.5).abs() < 0.006);
    assert_eq!(verdict(Start, &f, "[check.\"sound.start\"]\nlate = 0.5"), Verdict::Fail);
    // a track with nothing in it
    let f = same(wave(RATE, 1, 4.0, |_, _| 0.0));
    let r = run(Start, &f);
    assert!(r.verdict == Verdict::Info && r.findings[0].message.contains("silent from beginning to end"));
    // a part of a longer film
    let mut f = f;
    f.sound.as_mut().unwrap().begun = true;
    assert_eq!(run(Start, &f).verdict, Verdict::Skip);
}

// ---------------------------------------------------------------- gap
#[test]
fn good_sound_gap() {
    // a pause with the air of the room in it, and a rest of 1.5 s with nothing
    let f = same(wave(RATE, 1, 8.0, |_, t| {
        0.3 * (part(t, 0.0, 2.0, 0.1) + part(t, 5.0, 6.0, 0.1) + part(t, 7.5, 8.0, 0.1)) * sine(200.0, t)
            + if t < 6.0 { 0.003 * hiss(t) } else { 0.0 }
    }));
    assert_eq!(run(Gap, &f).verdict, Verdict::Pass);
}
#[test]
fn bad_sound_gap() {
    let f = same(wave(RATE, 1, 9.0, |_, t| 0.3 * (part(t, 1.0, 2.0, 0.1) + part(t, 5.0, 6.0, 0.1)) * sine(200.0, t)));
    let r = run(Gap, &f);
    assert_eq!(r.verdict, Verdict::Info);
    let t = times(&r);
    assert!(t.len() == 2 && (t[0] - 2.0).abs() < 0.02 && (t[1] - 6.0).abs() < 0.02, "{t:?}");
    assert!(r.findings[1].message.contains("until the end"));
    assert_eq!(verdict(Gap, &f, "[check.\"sound.gap\"]\ngap = 2.5"), Verdict::Fail);
    assert_eq!(verdict(Gap, &f, "[check.\"sound.gap\"]\ngap = 3.5"), Verdict::Pass);
}
/// Pieces of tone and silence whose lengths are known; both laws are decided from the list.
#[test]
fn prop_sound_start_and_gap() {
    let (mut r, mut near) = (Rng(21), 0);
    for _ in 0..70 {
        let mut parts = vec![];
        let mut t = 0.0;
        for k in 0..5 {
            let len = r.range(0.05, 1.2);
            parts.push((t, t + len, (k + r.below(2)) % 2 == 0));
            t += len;
        }
        if !parts.iter().any(|p| p.2) {
            continue;
        }
        let (long, loud) = (t, db(r.range(-30.0, -3.0)));
        let s = wave(RATE, 1, long, |_, t| {
            if parts.iter().any(|p| p.2 && t >= p.0 && t < p.1) {
                loud * sine(500.0, t)
            } else {
                0.0
            }
        });
        let first = parts.iter().find(|p| p.2).unwrap().0;
        let mut gap: f64 = 0.0;
        let mut open = None;
        for p in parts.iter().filter(|p| p.0 >= first) {
            if p.2 {
                open = None;
            } else {
                let a = *open.get_or_insert(p.0);
                gap = gap.max(p.1 - a);
            }
        }
        let f = same(s);
        for (what, value, limit) in [("start", first, 0.6), ("gap", gap, 0.8)] {
            if (value - limit).abs() < 0.02 {
                near += 1;
                continue;
            }
            let v = match what {
                "start" => verdict(Start, &f, "[check.\"sound.start\"]\nlate = 0.6"),
                _ => verdict(Gap, &f, "[check.\"sound.gap\"]\ngap = 0.8"),
            };
            assert_eq!(v == Verdict::Fail, value > limit, "{what}: {value} s in {parts:?}");
        }
    }
    println!("sound.start and sound.gap: {near} left out near the limit");
}
#[test]
fn prop_sound_start() {
    prop_sound_start_and_gap();
}
#[test]
fn prop_sound_gap() {
    prop_sound_start_and_gap();
}

// ---------------------------------------------------------------- stop
#[test]
fn good_sound_stop() {
    let bed = |t: f64| 0.02 * hiss(t);
    // fades, taps over a bed, a tail that rings, the end of the track, and a word with a closed mouth in it
    let f = same(wave(RATE, 1, 5.0, |_, t| {
        let tail = if (1.0..2.0).contains(&t) { db(-60.0 * (t - 1.0)) } else { 0.0 };
        let taps = [2.2, 2.6, 3.0].iter().map(|a| part(t, *a, a + 0.03, 0.0)).sum::<f64>();
        let word = part(t, 3.4, 3.7, 0.01) + part(t, 3.78, 4.0, 0.06);
        0.5 * (part(t, 0.0, 0.9, 0.05)
            + tail
            + taps
            + word
            + part(t, 4.3, 5.0, 0.05).max(if t > 4.5 { 1.0 } else { 0.0 }))
            * sine(400.0, t)
            + bed(t)
    }));
    let r = run(Stop, &f);
    assert_eq!(r.verdict, Verdict::Pass, "{:?}", times(&r));
}
/// A sound that is back before `away` is over has not broken off; one that is back later has.
#[test]
fn a_short_hole_is_no_break() {
    let hole = |long: f64| {
        let f = same(wave(RATE, 1, 4.0, |_, t| {
            0.5 * (part(t, 0.0, 2.0, 0.0) + part(t, 2.0 + long, 4.0, 0.0)) * sine(400.0, t)
        }));
        times(&run(Stop, &f))
    };
    assert_eq!(hole(0.08), Vec::<f64>::new());
    let t = hole(0.4);
    assert!(t.len() == 1 && (t[0] - 2.0).abs() < 0.025, "{t:?}");
}
/// Bursts are not even, so their end is no break by itself. It is one when the bed under them goes with them.
#[test]
fn a_bed_that_goes_with_the_sound_is_a_break() {
    let bursts = |bed: f64| {
        let f = same(wave(RATE, 1, 4.0, |_, t| {
            let on = t < 2.46 && (t / 0.12).fract() < 0.5;
            (if on { 0.5 } else { 0.0 }) * sine(400.0, t) + if t < 2.46 { bed * hiss(t) } else { 0.0 }
        }));
        run(Stop, &f)
    };
    assert_eq!(times(&bursts(0.0)), Vec::<f64>::new());
    let r = bursts(0.05);
    let t = times(&r);
    assert!(t.len() == 1 && (t[0] - 2.46).abs() < 0.025, "{t:?}");
    assert!(r.findings[0].message.contains("its background goes with it"), "{}", r.findings[0].message);
}
/// The fades that people make: a straight one of 50 ms or more, or half a cosine of 60 ms, down to nothing.
#[test]
fn a_short_fade_is_no_break() {
    for (long, round) in [
        (0.05, false),
        (0.06, false),
        (0.08, false),
        (0.15, false),
        (0.06, true),
        (0.1, true),
        (0.01, false),
        (0.0, false),
    ] {
        for hz in [110.0, 440.0, 2500.0] {
            let s = wave(48_000, 1, 2.0, |_, t| {
                let u = if long == 0.0 {
                    if t < 1.0 {
                        1.0
                    } else {
                        0.0
                    }
                } else {
                    ((1.0 - t) / long).clamp(0.0, 1.0)
                };
                0.5 * if round { 0.5 - 0.5 * (PI * u).cos() } else { u } * sine(hz, t)
            });
            let r = run(Stop, &same(s));
            assert_eq!(r.verdict == Verdict::Info, long < 0.02, "a fade of {long} s at {hz} Hz: {:?}", times(&r));
        }
    }
}
#[test]
fn bad_sound_stop() {
    let s = wave(RATE, 1, 4.0, |_, t| 0.5 * part(t, 0.5, 1.5, 0.0) * sine(400.0, t) + 0.03 * hiss(t));
    let r = run(Stop, &same(s.clone()));
    assert_eq!(r.verdict, Verdict::Pass, "a fall of 26 dB onto a bed is not 30: {:?}", times(&r));
    let s = wave(RATE, 1, 4.0, |_, t| {
        0.5 * part(t, 0.5, 1.5, 0.0) * sine(400.0, t) + if t < 2.8 { 0.008 * hiss(t) } else { 0.0 }
    });
    let f = same(s);
    let r = run(Stop, &f);
    let t = times(&r);
    assert_eq!(r.verdict, Verdict::Info);
    assert!(t.len() == 1 && (t[0] - 1.5).abs() < 0.025, "{t:?}");
    assert_eq!(verdict(Stop, &f, "[check.\"sound.stop\"]\nfall = 30"), Verdict::Fail);
    // the bed alone, when it is loud enough to be heard
    let f = same(wave(RATE, 1, 4.0, |_, t| if t < 2.8 { 0.1 * hiss(t) } else { 0.0 }));
    assert!((times(&run(Stop, &f))[0] - 2.8).abs() < 0.02);
    // at a cut of the picture it is an edit, declared or seen
    let mut cut = f.clone();
    cut.header.cuts = vec![2.8];
    assert_eq!(run(Stop, &cut).verdict, Verdict::Pass);
    let mut seen = f;
    for (i, s) in seen.samples.iter_mut().enumerate() {
        let diff = (i > 0).then_some(if i == 70 { 60.0 } else { 1.0 });
        s.pixels =
            Some(Pixels { cols: 1, rows: 1, lum: vec![0.5], white: 0.0, black: 0.0, diff, frames: None, tiles: None });
    }
    assert_eq!(run(Stop, &seen).verdict, Verdict::Pass);
}
#[test]
fn prop_sound_stop() {
    // a tone that dies away by so many dB in 20 ms, down to silence: a break exactly when that is over the limit
    let (mut r, mut near) = (Rng(31), 0);
    for _ in 0..70 {
        let (speed, hz, loud, at) =
            (r.range(2.0, 90.0), r.range(150.0, 3000.0), db(r.range(-30.0, -3.0)), r.range(0.4, 0.7));
        if (24.0..38.0).contains(&speed) {
            near += 1;
            continue;
        }
        let s = wave(RATE, 1, 1.6, |_, t| loud * db(-(speed * (t - at).max(0.0) / 0.02).min(200.0)) * sine(hz, t));
        let v = verdict(Stop, &same(s), "[check.\"sound.stop\"]\nfall = 30");
        assert_eq!(v == Verdict::Fail, speed > 30.0, "{speed} dB in 20 ms at {hz} Hz");
    }
    println!("sound.stop: {near} left out near the limit");
}

// ---------------------------------------------------------------- click
#[test]
fn good_sound_click() {
    let f = same(wave(48_000, 1, 3.0, |_, t| {
        // a drum: it begins at once and goes on; a bright bed; a low tone
        let drum: f64 =
            [0.5, 1.0, 1.5].iter().filter(|a| t >= **a).map(|a| db(-90.0 * (t - a)) * sine(180.0, t - a)).sum();
        let stick: f64 =
            [0.5, 1.0, 1.5].iter().filter(|a| t >= **a).map(|a| db(-400.0 * (t - a)) * 0.4 * hiss(t)).sum();
        0.5 * drum + stick + 0.1 * sine(80.0, t) + 0.02 * hiss(t)
    }));
    let r = run(Click, &f);
    assert_eq!(r.verdict, Verdict::Pass, "{:?}", times(&r));
}
/// A click has to stand out of the film's own sound too, not only of the silence around it.
#[test]
fn a_click_far_under_the_sound_is_let_pass() {
    let click = |size: f64| {
        let f = same(wave(48_000, 1, 3.0, |_, t| {
            0.5 * part(t, 0.0, 1.5, 0.1) * sine(100.0, t) + if (t - 2.2).abs() < 1e-5 { size } else { 0.0 }
        }));
        times(&run(Click, &f))
    };
    assert_eq!(click(0.02), Vec::<f64>::new());
    let t = click(0.9);
    assert!(t.len() == 1 && (t[0] - 2.2).abs() < 0.01, "{t:?}");
}
#[test]
fn bad_sound_click() {
    // a splice where the wave does not meet, and a track that begins at the top of a wave
    let f = same(wave(48_000, 1, 3.0, |_, t| {
        let turn = if t < 1.2 { 0.0 } else { 0.5 };
        if t < 0.2 {
            0.0
        } else {
            0.4 * (2.0 * PI * (220.0 * t + turn) + PI / 2.0).sin()
        }
    }));
    let r = run(Click, &f);
    assert_eq!(r.verdict, Verdict::Info);
    let t = times(&r);
    assert!(t.len() == 2 && (t[0] - 0.2).abs() < 0.01 && (t[1] - 1.2).abs() < 0.01, "{t:?}");
    assert_eq!(verdict(Click, &f, "[check.\"sound.click\"]\nover = 26"), Verdict::Fail);
}
#[test]
fn many_clicks_in_a_row_are_one_finding() {
    // a counter that slows down, then one click alone, two that are near each other, and a loud one among the ticks
    let mut ticks: Vec<f64> = (0..20).map(|k| 0.5 + 0.1 * k as f64 + 0.004 * (k * k) as f64).collect();
    let row = ticks.clone();
    ticks.extend([8.0, 12.0, 13.0]);
    let sound = |loud: f64| {
        let ticks = ticks.clone();
        same(wave(48_000, 1, 15.0, move |_, t| {
            let tick = |a: &f64, size: f64| if (t - a).abs() < 1e-5 { size } else { 0.0 };
            let lone: f64 = tick(&2.004, loud);
            0.05 * sine(100.0, t) + lone + ticks.iter().map(|a| tick(a, 0.15 + 0.03 * (a * 7.0).sin())).sum::<f64>()
        }))
    };
    let f = sound(0.0);
    let r = run(Click, &f);
    assert_eq!((r.verdict, r.findings.len()), (Verdict::Info, 4), "{:?}", r.findings);
    let one = &r.findings[0];
    assert!((one.from - 0.5).abs() < 0.01 && (one.to - row[19]).abs() < 0.02, "{one:?}");
    assert!(one.message.starts_with("20 clicks in a row") && one.message.contains("likely meant"), "{one:?}");
    let near =
        |t: Vec<f64>, want: &[f64]| t.len() == want.len() && t.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.01);
    assert!(near(times(&r), &[0.5, 8.0, 12.0, 13.0]), "{:?}", times(&r));
    // one that is far louder than the ticks around it is told alone
    let t = times(&run(Click, &sound(0.9)));
    assert!(near(t.clone(), &[0.5, 2.004, 8.0, 12.0, 13.0]), "{t:?}");
    // with a number of the user the row is a fault like any other, and is not called meant
    let mut cfg = Config::default();
    cfg.checks.entry("sound.click".into()).or_default().params.insert("over".into(), 26.0);
    let r = film_core::testkit::one(Box::new(Click), &f, &cfg);
    assert!(r.verdict == Verdict::Fail && r.findings.len() == 4 && !r.findings[0].message.contains("meant"), "{r:?}");
}
#[test]
fn prop_sound_click() {
    // a step in a soft tone or in noise, decided again from the samples: the step against the largest second difference
    let (mut r, mut near) = (Rng(41), 0);
    for _ in 0..80 {
        let (hz, a, n, at) =
            (r.range(60.0, 1500.0), r.range(0.05, 0.4), r.range(0.0, 0.05), (r.range(0.2, 0.6) * RATE as f64) as usize);
        let step = if r.below(4) == 0 { 0.0 } else { db(r.range(-60.0, -4.0)) };
        let seed = r.below(1 << 30) as u64;
        let x: Vec<f64> = (0..RATE as usize * 4 / 5)
            .map(|k| {
                let t = k as f64 / RATE as f64;
                // the step goes back slowly, so that it stays one step
                a * sine(hz, t)
                    + n * (Rng(seed + k as u64).unit() - 0.5)
                    + if k >= at { step * (-((k - at) as f64) / 800.0).exp() } else { 0.0 }
            })
            .collect();
        let s = wave(RATE, 1, x.len() as f64 / RATE as f64, |_, t| x[(t * RATE as f64).round() as usize]);
        let bend = |k: usize| (x[k] - 2.0 * x[k - 1] + x[k - 2]).abs();
        let top = bend(at).max(bend(at + 1));
        let around = (at - 560..at - 90).chain(at + 90..at + 560).map(bend).fold(0.0, f64::max);
        let rms = (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt();
        let (by, over) = (20.0 * (top / around).log10(), 20.0 * (top / rms).log10());
        if (by - 20.0).abs() < 1.5 || over.abs() < 1.5 && by > 18.0 {
            near += 1;
            continue;
        }
        let v = verdict(Click, &same(s), "[check.\"sound.click\"]\nover = 20");
        assert_eq!(
            v == Verdict::Fail,
            by > 20.0 && over > 0.0,
            "{by} dB over the sound around it, {over} over the film"
        );
    }
    println!("sound.click: {near} left out near the limit");
}

// ---------------------------------------------------------------- length
#[test]
fn good_sound_length() {
    let s = wave(RATE, 1, 2.04, |_, t| 0.3 * sine(300.0, t));
    assert_eq!(run(Length, &film(s, 2.0)).verdict, Verdict::Pass);
}
#[test]
fn bad_sound_length() {
    let s = wave(RATE, 1, 1.4, |_, t| 0.3 * sine(300.0, t));
    let r = run(Length, &film(s.clone(), 2.0));
    assert_eq!(r.verdict, Verdict::Info);
    assert_eq!((r.findings[0].from, r.findings[0].to), (1.4, 2.0));
    assert_eq!(verdict(Length, &film(s.clone(), 1.0), "[check.\"sound.length\"]\napart = 0.1"), Verdict::Fail);
    let mut f = film(s, 2.0);
    f.sound.as_mut().unwrap().goes_on = true;
    assert_eq!(run(Length, &f).verdict, Verdict::Skip);
}
#[test]
fn prop_sound_length() {
    let (mut r, mut near) = (Rng(51), 0);
    let whole = wave(8000, 1, 0.2, |_, t| 0.3 * sine(300.0, t));
    for _ in 0..300 {
        let (start, picture) = (r.range(-0.4, 0.4), (1 + r.below(20)) as f64 / 25.0);
        let mut f = film(whole.clone(), picture);
        f.sound.as_mut().unwrap().start = start;
        // counted in samples
        let off = ((start + 0.2 - picture) * 8000.0).abs() / 8000.0;
        if (off - 0.25).abs() < 0.042 {
            near += 1;
            continue;
        }
        assert_eq!(verdict(Length, &f, "[check.\"sound.length\"]\napart = 0.25") == Verdict::Fail, off > 0.25, "{off}");
    }
    println!("sound.length: {near} left out near the limit");
}

// ---------------------------------------------------------------- cue
fn cues(f: &Film, list: &[(f64, &str)]) -> Film {
    let cues = list.iter().map(|(at, n)| Cue { at: *at, name: Some(n.to_string()), early: None, late: None }).collect();
    let mut f = f.clone();
    f.add_intent(&Intent { cues, ..Default::default() }).unwrap();
    f
}
fn knock(t: f64, at: f64) -> f64 {
    if t < at {
        0.0
    } else {
        db(-150.0 * (t - at)) * sine(700.0, t - at)
    }
}
#[test]
fn good_sound_cue() {
    let f = same(wave(RATE, 1, 4.0, |_, t| 0.6 * (knock(t, 1.0) + knock(t, 2.05) + knock(t, 2.97)) + 0.01 * hiss(t)));
    let r = run(OnCue, &cues(&f, &[(1.0, "door"), (2.0, "cup"), (3.0, "ball")]));
    assert_eq!((r.verdict, r.tested), (Verdict::Pass, 3), "{:?}", r.unsure);
    assert_eq!(run(OnCue, &f).verdict, Verdict::Skip);
    // written in the config, with a limit of its own
    let toml = "[[cue]]\nat = 1.2\nname = \"echo\"\nearly = 0.25";
    assert_eq!(verdict(OnCue, &f, toml), Verdict::Pass);
}
#[test]
fn bad_sound_cue() {
    let f = same(wave(RATE, 1, 6.0, |_, t| {
        0.6 * (knock(t, 1.12) + knock(t, 1.9))
            + if t < 3.0 {
                0.003 * hiss(t)
            } else if t > 5.0 {
                0.2 * sine(200.0, t)
            } else {
                0.0
            }
    }));
    let r = run(OnCue, &cues(&f, &[(1.0, "late"), (2.0, "early"), (4.0, "nothing")]));
    assert_eq!(r.verdict, Verdict::Fail);
    let m: Vec<&str> = r.findings.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(m.len(), 3, "{m:?} {:?}", r.unsure);
    assert!(m[0].contains("after it") && m[1].contains("before it") && m[2].contains("silence"), "{m:?}");
    assert_eq!(r.findings[0].seen[0].id, "cue:late");
    // under a steady sound nobody can tell
    let r = run(OnCue, &cues(&f, &[(5.5, "hidden")]));
    assert_eq!(r.verdict, Verdict::Unsure);
}
#[test]
fn prop_sound_cue() {
    let (mut r, mut near, mut open) = (Rng(61), 0, 0);
    for _ in 0..90 {
        let (off, at, bed) = (r.range(-0.2, 0.2), r.range(0.5, 0.9), db(r.range(-60.0, -36.0)));
        let s = wave(RATE, 1, 1.5, |_, t| 0.6 * knock(t, at + off) + bed * hiss(t));
        // the first sample that stands out of the bed tells the time of the sound
        let k = (0..(1.5 * RATE as f64) as usize)
            .find(|k| 0.6 * knock(*k as f64 / RATE as f64, at + off).abs() > 1.5 * bed)
            .unwrap();
        let begins = k as f64 / RATE as f64 - at;
        if (begins + 0.04).abs() < 0.008 || (begins - 0.06).abs() < 0.008 {
            near += 1;
            continue;
        }
        let v = run(OnCue, &cues(&same(s), &[(at, "knock")])).verdict;
        let want = if (-0.04..=0.06).contains(&begins) { Verdict::Pass } else { Verdict::Fail };
        // a little too early, and still as loud when its time comes: that may stay open, but it is never a pass
        if v == Verdict::Unsure && (-0.07..-0.04).contains(&begins) {
            open += 1;
            continue;
        }
        assert_eq!(v, want, "{begins} s, bed {bed}");
    }
    assert!(open < 10, "{open}");
    println!("sound.cue: {near} left out near the limits, {open} open");
}

// ---------------------------------------------------------------- what all of them have
/// A film with one fault for each check, turned up or down, at another rate of samples, another frame rate, another size and
/// some frames later: the same verdicts at the same times.
#[test]
fn the_verdict_does_not_hang_on_level_rate_frames_or_size() {
    let make = |rate: u32, gain: f64| {
        let s = wave(rate, 1, 9.0, |_, t| {
            let tone = part(t, 1.3, 2.4, 0.0) + part(t, 5.2, 5.9, 0.08) + part(t, 6.4, 7.5, 0.08);
            let turn = if t < 5.5 { 0.0 } else { 0.5 };
            gain * (0.4 * tone * (2.0 * PI * (220.0 * t + turn)).cos() + 0.4 * knock(t, 8.12))
        });
        let mut f = cues(&film(s, 9.6), &[(8.0, "late")]);
        for s in &mut f.samples {
            let pixels = Pixels {
                cols: 1,
                rows: 1,
                lum: vec![0.5],
                white: 0.0,
                black: 0.0,
                diff: Some(1.0),
                frames: None,
                tiles: None,
            };
            *s = Sample { pixels: Some(pixels), ..s.clone() };
        }
        f
    };
    type New = fn() -> Box<dyn Check>;
    let relative: [(&str, New); 6] = [
        ("start", || Box::new(Start)),
        ("gap", || Box::new(Gap)),
        ("stop", || Box::new(Stop)),
        ("click", || Box::new(Click)),
        ("length", || Box::new(Length)),
        ("cue", || Box::new(OnCue)),
    ];
    let first = make(48_000, 1.0);
    let list = |f: &Film| -> Vec<(Verdict, Vec<f64>)> {
        relative.iter().map(|(_, c)| one(c(), f, &Config::default())).map(|r| (r.verdict, times(&r))).collect()
    };
    let want = list(&first);
    for ((name, _), (v, t)) in relative.iter().zip(&want) {
        assert!(
            !t.is_empty() && *v == if *name == "cue" { Verdict::Fail } else { Verdict::Info },
            "{name}: {v:?} {t:?}"
        );
    }
    let agree = |what: &str, f: &Film, later: f64| {
        for ((name, _), (a, b)) in relative.iter().zip(want.iter().zip(&list(f))) {
            // a shifted film has an empty beginning, where the finding of sound.start begins too
            let later = if *name == "start" { 0.0 } else { later };
            let near = a.1.len() == b.1.len() && a.1.iter().zip(&b.1).all(|(x, y)| (x + later - y).abs() < 0.0101);
            assert!(a.0 == b.0 && near, "{what}, {name}: {b:?}, not {a:?}");
        }
    };
    agree("turned down", &make(48_000, 0.03), 0.0);
    agree("44.1 kHz", &make(44_100, 1.0), 0.0);
    agree("32 kHz", &make(32_000, 0.3), 0.0);
    agree("twice the frames", &rated(&first, 2), 0.0);
    agree("five times the frames", &rated(&first, 5), 0.0);
    agree("another size", &scaled(&first, 0.37), 0.0);
    agree("later", &shifted(&first, 7), 7.0 / 25.0);
}
