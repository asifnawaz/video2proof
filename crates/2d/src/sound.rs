//! Checks of the sound of a film: sound.loud, sound.peak, sound.clip, sound.start, sound.gap, sound.stop, sound.click,
//! sound.length and sound.cue. They read the line `sound` that the video recorder measures (core/src/sound.rs).
//!
//! Every limit on a level is counted from the level of the film itself, so a film that is turned up or down gets the same
//! verdict; only loudness, true peak and clipping are about full scale. Times are seconds of the film, never frames.
use film_core::{
    contract::*,
    film::Film,
    model::{Cue, Sound},
    sound::{loudness, own, power, FINE},
};

/// The checks of this file.
pub fn checks() -> Vec<Box<dyn Check>> {
    vec![
        Box::new(Loud),
        Box::new(Peak),
        Box::new(Clip),
        Box::new(Start),
        Box::new(Gap),
        Box::new(Stop),
        Box::new(Click),
        Box::new(Length),
        Box::new(OnCue),
    ]
}

/// one step of 5 ms, in seconds
const STEP: f64 = 1.0 / FINE as f64;
/// steps in so many seconds
fn many(seconds: f64) -> usize {
    (seconds / STEP).round().max(0.0) as usize
}

/// The sound with its own level, and the fine steps as decibels over or under it.
struct Ear<'a> {
    film: &'a Film,
    s: &'a Sound,
    own: f64,
}
impl<'a> Ear<'a> {
    fn of(cx: &Cx<'a>, out: &mut Out) -> Option<Ear<'a>> {
        let s = cx.film.sound.as_ref()?;
        match own(s) {
            Some(own) => Some(Ear { film: cx.film, s, own }),
            None => {
                out.skip("the sound track is silent from beginning to end");
                None
            }
        }
    }
    fn list(&self, of: &[i32]) -> Vec<f64> {
        of.iter().map(|v| *v as f64 / 100.0 - self.own).collect()
    }
    fn at(&self, step: usize) -> f64 {
        self.s.start + step as f64 * STEP
    }
}
/// FAIL when the user wrote one of these limits, else INFO.
fn said(cx: &Cx, law: &'static Law, names: &[&str]) -> Level {
    if names.iter().any(|n| cx.stated(law, n)) {
        Level::Fail
    } else {
        Level::Info
    }
}
struct Found {
    level: Level,
    from: f64,
    to: f64,
    measured: f64,
    limit: f64,
    unit: &'static str,
    bound: f64,
}
fn finding(film: &Film, law: &'static Law, f: Found, message: String) -> Finding {
    // what sounds before the first picture is shown at the first picture
    let (from, to) = (f.from.max(0.0), f.to.max(0.0));
    Finding {
        check: law.id,
        level: f.level,
        from,
        to,
        line: film.sound_line,
        seen: vec![Seen { id: "sound".into(), t: from, bbox: None }],
        measured: f.measured,
        limit: f.limit,
        unit: f.unit,
        bound: f.bound,
        basis: Basis::Record,
        message,
        waived: None,
    }
}
fn most(v: &[f64]) -> f64 {
    v.iter().copied().fold(f64::NEG_INFINITY, f64::max)
}
fn least(v: &[f64]) -> f64 {
    v.iter().copied().fold(f64::INFINITY, f64::min)
}
fn middle(v: &[f64]) -> f64 {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}
/// The mean of decibels, as power.
fn mean(v: &[f64]) -> f64 {
    10.0 * (v.iter().map(|x| power(*x)).sum::<f64>() / v.len() as f64).log10()
}

// ---------------------------------------------------------------- sound.loud
static LOUD: Law = Law {
    id: "sound.loud",
    title: "The film is as loud as it was meant to be",
    law: "The loudness of the whole sound, measured as in ITU-R BS.1770-4, lies between the limits of the loudness profile that was named, or no more than within LU from the target that was stated.",
    grade: Level::Fail,
    needs: &[Need::Sound],
    params: &[
        Param { name: "within", default: 1.0, unit: "LU", source: "EBU R 128-2023, item h: the tolerance where a target cannot be met in practice. Only used with a target of your own; the profile ebu-r128 has the same" },
        Param { name: "target", default: 0.0, unit: "LUFS", source: "none: 0 stands for no target. There is no loudness that is right for every film, so state one or name a profile" },
    ],
    proof: "The recorder filters every channel with the two filters of BS.1770-4 and keeps the weighted power of every tenth of a \
        second. From these come the blocks of 0.4 s, the two gates (-70 LUFS, and 10 LU under the mean) and the mean. The \
        meter reads the test signals 1 to 5 of EBU Tech 3341 within their 0.1 LU, and that is the bound; under 22 kHz the \
        filters bend near half the rate, and it is 0.3 LU.",
    limits: "Without a target or a profile it is SKIP and only tells the number. EBU R 128 allows 1 LU to either side only \
        where -23 LUFS cannot be met in practice, as in a live programme, and asks for -23 otherwise: PASS with ebu-r128 \
        means inside that widest tolerance, not on the target. It also allows a film to be lower on purpose when that is \
        said, which a file does not say. It is one number for the whole film: a film \
        with a quiet and a loud half can meet it. Sound with one channel reads 3 LU lower than the same sound on two, \
        because the Recommendation counts channels. More channels than 5.1, or an unknown order of them, is UNSURE. A \
        service may turn a film up or down by itself, and most do not publish how.",
    fix: "turn the whole mix up or down by the difference, then look at sound.peak again",
};
struct Loud;
impl Check for Loud {
    fn law(&self) -> &'static Law {
        &LOUD
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let Some(s) = &cx.film.sound else { return };
        let stated = cx.stated(&LOUD, "target");
        let named = cx.cfg.loudness.as_ref().filter(|_| !stated);
        let Some(l) = loudness(s) else {
            if own(s).is_none() {
                out.skip("the sound track is silent from beginning to end, so it has no loudness");
            } else if !stated && named.is_none() {
                out.skip("no target is stated, and the loudness cannot be measured");
            } else if s.loud.is_empty() {
                out.unsure(
                    "the order of the channels is unknown, or not in BS.1770-4, so the loudness cannot be measured",
                );
            } else {
                out.unsure("there is under 0.4 s of sound that is over -70 LUFS, too little to measure the loudness");
            }
            return;
        };
        let (low, high, by) = match named {
            _ if stated => {
                let (target, within) = (cx.param(&LOUD, "target"), cx.param(&LOUD, "within"));
                (Some(target - within), Some(target + within), format!("the stated {target} LUFS"))
            }
            Some(p) if p.low.is_none() && p.high.is_none() => {
                let (name, target, off) = (p.name, p.target, l - p.target);
                out.skip(format!(
                    "the film is at {l:.1} LUFS, {:.1} LU {} the {target} of {name}, which names no tolerance. State your own to have it judged",
                    off.abs(),
                    if off < 0.0 { "under" } else { "over" }
                ));
                return;
            }
            Some(p) => (p.low, p.high, format!("the {} LUFS of {}", p.target, p.name)),
            None => {
                out.skip(format!(
                    "no target is stated. The film is at {l:.1} LUFS. Name one with --loudness, or state it"
                ));
                return;
            }
        };
        out.tested();
        let over = high.filter(|h| l > *h).map(|h| (h, "over"));
        let Some((limit, side)) = over.or(low.filter(|x| l < *x).map(|x| (x, "under"))) else { return };
        let f = Found {
            level: Level::Fail,
            from: s.start,
            to: s.end(),
            measured: l,
            limit,
            unit: "LUFS",
            bound: if s.rate < 22_050 { 0.3 } else { 0.1 },
        };
        let say = format!("the film is at {l:.1} LUFS, {side} the limit of {limit} that goes with {by}");
        out.push(finding(cx.film, &LOUD, f, say));
    }
}

// ---------------------------------------------------------------- sound.peak
static PEAK: Law = Law {
    id: "sound.peak",
    title: "The wave stays under the ceiling",
    law: "The true peak of the sound, measured with the samples and three points between each two of them, is nowhere over peak dBTP.",
    grade: Level::Fail,
    needs: &[Need::Sound],
    params: &[Param { name: "peak", default: 0.0, unit: "dBTP", source: "full scale: a wave over it cannot be played as it is (ITU-R BS.1770-4, annex 2). A loudness profile brings its own ceiling" }],
    proof: "The points between the samples come from a sinc under a Kaiser window, four times the rate, as BS.1770-4, annex 2, \
        asks for. A wave between the points may go higher, never lower, so a finding stays true. The meter reads the test signals 15 to 19 of EBU \
        Tech 3341 within their tolerance; the ripple of the filter is under 0.01 dB, and 0.1 dB is taken as the bound.",
    limits: "INFO until a limit or a loudness profile is stated: much finished music goes over full scale, and few people hear it. \
        The highest tones may peak up to 0.7 dB higher than is measured. What is measured is the finished file; a service \
        that codes it once more can add some tenths of a decibel.",
    fix: "lower the ceiling of the limiter, or turn the mix down by the difference",
};
struct Peak;
impl Check for Peak {
    fn law(&self) -> &'static Law {
        &PEAK
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let Some(s) = &cx.film.sound else { return };
        let named = cx.cfg.loudness.as_ref().filter(|_| !cx.stated(&PEAK, "peak"));
        let (limit, level) = match named {
            Some(p) => (p.peak, Level::Fail),
            None => (cx.param(&PEAK, "peak"), said(cx, &PEAK, &["peak"])),
        };
        out.tested();
        let Some((k, top)) = s.peak.iter().enumerate().rev().max_by_key(|p| p.1) else { return };
        let top = *top as f64 / 100.0;
        if top <= limit + 1e-9 {
            return;
        }
        let over = s.peak.iter().filter(|p| **p as f64 / 100.0 > limit).count();
        let from = s.start + k as f64 / 10.0;
        let to = (from + 0.1).min(s.end());
        let say = format!(
            "the wave reaches {top:.1} dBTP ({limit} is the most); {} over it",
            if over == 1 { "one tenth of a second is".into() } else { format!("{over} tenths of a second are") }
        );
        out.push(finding(
            cx.film,
            &PEAK,
            Found { level, from, to, measured: top, limit, unit: "dBTP", bound: 0.1 },
            say,
        ));
    }
}

// ---------------------------------------------------------------- sound.clip
static CLIP: Law = Law {
    id: "sound.clip",
    title: "No wave is cut off at the top",
    law: "No channel holds samples samples or more on end that are all at or over the largest value of a 16-bit sample.",
    grade: Level::Fail,
    needs: &[Need::Sound],
    params: &[Param { name: "samples", default: 3.0, unit: "samples on end", source: "a wave may touch full scale with one sample, and with two when they lie on both sides of its top; three make a flat top (choice)" }],
    proof: "The samples are taken as the decoder gives them, at their own rate and as floating point numbers, and counted. A \
        player that plays 16-bit samples makes each of them the same largest value. This is a count, with no error.",
    limits: "INFO until you state a number: loud music is often made this way on purpose. Sound that was cut off and then turned \
        down is not seen, and neither is most of what was cut off before a lossy codec, which rounds the flat tops. A \
        square wave at full scale counts.",
    fix: "lower the sound before it is mixed or limited, not after",
};
struct Clip;
impl Check for Clip {
    fn law(&self) -> &'static Law {
        &CLIP
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let Some(s) = &cx.film.sound else { return };
        let run = cx.param(&CLIP, "samples").max(2.0);
        let level = said(cx, &CLIP, &["samples"]);
        out.tested();
        // places less than a second apart are one
        let mut places: Vec<(u32, u32, u32, usize)> = vec![];
        for [k, n] in s.full.iter().filter(|f| f[1] as f64 >= run) {
            match places.last_mut() {
                Some(p) if k - p.1 <= 10 => *p = (p.0, *k, p.2.max(*n), p.3 + 1),
                _ => places.push((*k, *k, *n, 1)),
            }
        }
        for (a, b, n, steps) in places {
            let (from, to) = (s.start + a as f64 / 10.0, (s.start + (b + 1) as f64 / 10.0).min(s.end()));
            let say = format!(
                "{n} samples on end at or over full scale{} ({run} make a flat top)",
                if steps > 1 { format!(", and more in {steps} tenths of a second") } else { String::new() }
            );
            let f = Found { level, from, to, measured: n as f64, limit: run - 1.0, unit: "samples", bound: 0.0 };
            out.push(finding(cx.film, &CLIP, f, say));
        }
    }
}

// ---------------------------------------------------------------- sound.start
static START: Law = Law {
    id: "sound.start",
    title: "The sound begins with the film",
    law: "Within late seconds of the first picture there is a step of 5 ms that is no more than under dB below the level of the film's own sound.",
    grade: Level::Fail,
    needs: &[Need::Sound],
    params: &[
        Param { name: "late", default: 1.0, unit: "s", source: "long enough for a fade from silence, short enough to be missed when nothing comes (choice)" },
        Param { name: "under", default: 40.0, unit: "dB", source: "a sound this far under the rest is lost in the room of the listener (choice)" },
    ],
    proof: "The level of the film's own sound is the mean power of all steps of 5 ms over -70 dBFS that are no more than 10 dB \
        under the mean of those. The first step that comes near it is looked for. Arithmetic on recorded numbers; the \
        time is known to one step.",
    limits: "INFO until you state a number: a silent first picture can be meant. A quiet sound that a listener would hear at \
        night can lie more than under below a very loud film. A track with no sound in it at all is told as one that \
        never begins.",
    fix: "let the sound begin with the first picture, or move it forward",
};
struct Start;
impl Check for Start {
    fn law(&self) -> &'static Law {
        &START
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let Some(s) = &cx.film.sound else { return };
        if s.begun {
            out.skip("this is a part of a longer video, so its first picture is not the first one");
            return;
        }
        let (late, under) = (cx.param(&START, "late"), cx.param(&START, "under"));
        let level = said(cx, &START, &["late", "under"]);
        let long = cx.film.header.duration;
        let Some(ear) = Ear::of(cx, &mut Out::default()) else {
            if long > late {
                out.tested();
                let f = Found { level, from: 0.0, to: long, measured: long, limit: late, unit: "s", bound: STEP };
                out.push(finding(
                    cx.film,
                    &START,
                    f,
                    "the film has a sound track, and it is silent from beginning to end".into(),
                ));
            }
            return;
        };
        out.tested();
        let d = ear.list(&s.level);
        let first = d.iter().position(|v| *v >= -under).map_or(s.end(), |k| ear.at(k));
        if first <= late + 1e-9 {
            return;
        }
        let f = Found { level, from: 0.0, to: first.min(long), measured: first, limit: late, unit: "s", bound: STEP };
        out.push(finding(cx.film, &START, f, format!("the first sound comes at {first:.2} s ({late} s is the most)")));
    }
}

// ---------------------------------------------------------------- sound.gap
static GAP: Law = Law {
    id: "sound.gap",
    title: "The sound does not fall silent for long",
    law: "After the sound has begun there is no stretch of gap seconds or more in which every step of 5 ms is more than under dB below the level of the film's own sound.",
    grade: Level::Fail,
    needs: &[Need::Sound],
    params: &[
        Param { name: "gap", default: 2.0, unit: "s", source: "as in pixel.still for the picture: this long reads as a fault (choice)" },
        Param { name: "under", default: 50.0, unit: "dB", source: "a quiet room or a low bed under a voice stays over it, an empty track does not (choice)" },
    ],
    proof: "Steps of 5 ms under the line are counted on end. Arithmetic on recorded numbers; the length is known to two steps.",
    limits: "INFO until you state a number: silence can be meant, and it is loudest after a noise. The silence before the first \
        sound belongs to sound.start, and a track that ends before the picture to sound.length. One click in the middle \
        makes two stretches of it. A film whose own sound is a few loud hits has a high level, so a very quiet bed \
        between them can count as silence.",
    fix: "lay a quiet bed under the stretch, or shorten it",
};
struct Gap;
impl Check for Gap {
    fn law(&self) -> &'static Law {
        &GAP
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let Some(ear) = Ear::of(cx, out) else { return };
        let (gap, under) = (cx.param(&GAP, "gap"), cx.param(&GAP, "under"));
        let level = said(cx, &GAP, &["gap", "under"]);
        let d = ear.list(&ear.s.level);
        out.tested();
        let Some(first) = d.iter().position(|v| *v >= -under) else { return };
        let mut quiet = None;
        for k in first..=d.len() {
            if k < d.len() && d[k] < -under {
                quiet = quiet.or(Some(k));
                continue;
            }
            let Some(a) = quiet.take() else { continue };
            let (from, to) = (ear.at(a), ear.at(k).min(ear.s.end()));
            if to - from >= gap - 1e-9 {
                let how = if k == d.len() { "until the end of the sound" } else { "and then it goes on" };
                let say = format!("silence for {:.1} s, {how} ({gap} s is the most)", to - from);
                let f = Found { level, from, to, measured: to - from, limit: gap, unit: "s", bound: 2.0 * STEP };
                out.push(finding(cx.film, &GAP, f, say));
            }
        }
    }
}

// ---------------------------------------------------------------- sound.stop
static STOP: Law = Law {
    id: "sound.stop",
    title: "No sound breaks off",
    law: "There is no time, but for the end of the track and a cut of the picture, at which the level falls by fall dB within 20 ms and stays 20 dB down for away seconds, when the sound had been going on evenly for even seconds or its background goes with it.",
    grade: Level::Fail,
    needs: &[Need::Sound],
    params: &[
        Param { name: "fall", default: 30.0, unit: "dB", source: "a sound that dies out in a room falls by a few dB in this time (choice)" },
        Param { name: "even", default: 0.15, unit: "s", source: "a tap or a click is shorter and ends as fast as it began (choice)" },
        Param { name: "away", default: 0.15, unit: "s", source: "longer than the closed lips before a p or the tongue before a t in speech (choice)" },
    ],
    proof: "Steps of 5 ms are compared with the one 20 ms later, where the sound was no more than 30 dB under the level of the \
        film's own sound. Even means that no 20 ms of the time before were 12 dB under the loudest 20 ms of it. A sound that is \
        already 6 dB lower than it was 20 to 40 ms before is fading, not breaking. The \
        background goes with it when what is left is 15 dB under the quietest 20 ms of the 0.3 s before. Arithmetic on \
        recorded numbers; the time is known to one step.",
    limits: "INFO until you state a number: a hard stop can be meant, and a gate on a voice makes them too. Where another sound \
        covers the break the level does not fall, and nothing is said. A hole of under away seconds is not seen. A zero line of the wave that wanders slowly counts as sound, though nobody hears it, and its return can look like a break. The end of \
        the track is not judged, because a loop ends like that. A change of the picture within 50 ms, seen in the film or \
        declared as a cut, makes it an edit, and it passes.",
    fix: "fade the sound out over 50 ms or more, or let its echo ring on",
};
struct Stop;
impl Check for Stop {
    fn law(&self) -> &'static Law {
        &STOP
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let Some(ear) = Ear::of(cx, out) else { return };
        let (fall, even, away) = (cx.param(&STOP, "fall"), cx.param(&STOP, "even"), cx.param(&STOP, "away"));
        let level = said(cx, &STOP, &["fall", "even", "away"]);
        let d = ear.list(&ear.s.level);
        let (even, away, bed) = (many(even).max(5), many(away).max(2), many(0.3));
        if d.len() < even + 4 {
            out.skip("the sound is too short");
            return;
        }
        out.tested();
        let cuts = cuts(ear.film);
        let near = 0.05 + 1.0 / ear.film.header.fps;
        let mut i = even;
        // the last tenth of a second is the end of the track
        while i + 4 + many(0.1) < d.len() {
            if d[i] < -30.0 || d[i] - d[i + 4] < fall || most(&d[i + 4..(i + 4 + away).min(d.len())]) > d[i] - 20.0 {
                i += 1;
                continue;
            }
            // 20 ms each, up to 15 ms before the fall
            let parts =
                |n: usize| (i.saturating_sub(n)..=i - 3).map(|k| mean(&d[k..(k + 4).min(i + 1)])).collect::<Vec<f64>>();
            let after = middle(&d[i + 4..(i + 4 + away).min(d.len())]).max(-60.0);
            let (before, floor) = (parts(even), least(&parts(bed)));
            // a fade is on its way down before the last 20 ms of it; a sound that breaks off is not
            let whole = most(&d[i.saturating_sub(bed)..=i]) - d[i] <= 12.0
                && mean(&d[i.saturating_sub(8)..i - 3]) - d[i] <= 6.0;
            let goes_on = least(&before) >= most(&before) - 12.0;
            let gone = floor > -40.0 && floor - after > 15.0;
            let t = ear.at(i);
            if whole && (goes_on || gone) && !cuts.iter().any(|c| (c - t).abs() <= near) {
                let by = d[i] - d[i + 4];
                let say = format!(
                    "the sound falls by {} dB in 20 ms and stays away{}",
                    if by > 60.0 { "over 60".into() } else { format!("{by:.0}") },
                    if goes_on { ", and it had been going on evenly" } else { ", and its background goes with it" }
                );
                let f =
                    Found { level, from: t, to: t + 4.0 * STEP, measured: by, limit: fall, unit: "dB", bound: 0.02 };
                out.push(finding(ear.film, &STOP, f, say));
            }
            i += 4;
        }
    }
}
/// Times at which the picture changes at once: declared cuts, a new camera, or a picture that differs from the one before
/// it far more than its neighbours do from theirs.
fn cuts(film: &Film) -> Vec<f64> {
    let mut all = film.header.cuts.clone();
    all.extend((0..film.samples.len().saturating_sub(1)).filter(|i| film.cut_after(*i)).map(|i| film.samples[i + 1].t));
    let diff = |i: usize| film.samples.get(i).and_then(|s| s.pixels.as_ref()).and_then(|p| p.diff);
    for i in 1..film.samples.len() {
        let Some(d) = diff(i) else { continue };
        let beside = diff(i - 1).unwrap_or(0.0).max(diff(i + 1).unwrap_or(0.0));
        if d >= 8.0 && d >= 4.0 * beside {
            all.push(film.samples[i].t);
        }
    }
    all
}

// ---------------------------------------------------------------- sound.click
static CLICK: Law = Law {
    id: "sound.click",
    title: "No click",
    law: "There is no step of 5 ms, but for a cut of the picture, in which one sample stands out of the line between its neighbours by more than the level of the film's own sound, and by over dB more than any sample does from 10 to 40 ms before and after it.",
    grade: Level::Fail,
    needs: &[Need::Sound],
    params: &[Param { name: "over", default: 26.0, unit: "dB", source: "twenty times as far as the sound around it (choice)" }],
    proof: "A smooth wave has samples close to the line between their neighbours; two pieces that do not meet leave one that is \
        far from it. The recorder writes for every 5 ms how far the farthest one was. A click is alone: a hit on a drum \
        goes on after it began. Arithmetic on recorded numbers; the time is known to one step.",
    limits: "INFO until you state a number: a key, a mouse, a spark or a drop of water can be this short, and meant. A click in \
        the middle of noise or of cymbals is covered, and not seen. At a low rate of samples a click is less sharp, so \
        fewer are found. Three or more within 2 s of each other are told as one row, so a fault among wanted ticks is seen \
        only when it is 10 dB larger than they are. A lossy codec blurs it, and a low bit rate can hide it.",
    fix: "cut where the wave crosses zero, or fade over 5 ms on both sides of the cut",
};
/// Clicks that follow each other within 2 s, three or more, are one row, such as the ticks of a counter. One that is 10 dB
/// larger than the middle one of its row is another sound, and stays alone.
fn rows(all: Vec<(f64, f64, f64)>) -> Vec<Vec<(f64, f64, f64)>> {
    let mut out = Vec::new();
    for near in all.chunk_by(|a, b| b.0 - a.0 <= 2.0) {
        let mut size: Vec<f64> = near.iter().map(|c| c.2).collect();
        size.sort_by(f64::total_cmp);
        let (loud, row): (Vec<_>, Vec<_>) = near.iter().partition(|c| c.2 > size[(size.len() - 1) / 2] + 10.0);
        if row.len() >= 3 {
            out.push(row);
            out.extend(loud.into_iter().map(|c| vec![c]));
        } else {
            out.extend(near.iter().map(|c| vec![*c]));
        }
    }
    out
}
struct Click;
impl Check for Click {
    fn law(&self) -> &'static Law {
        &CLICK
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let Some(ear) = Ear::of(cx, out) else { return };
        let over = cx.param(&CLICK, "over");
        let level = said(cx, &CLICK, &["over"]);
        let e = ear.list(&ear.s.edge);
        let (skip, far) = (2, many(0.04));
        out.tested();
        let cuts = cuts(ear.film);
        let mut last = None;
        // when, how far it stands out of the sound beside it, and how large it is
        let mut all: Vec<(f64, f64, f64)> = Vec::new();
        for k in 0..e.len() {
            if e[k] < 0.0 || last.is_some_and(|l| k - l < far) {
                continue;
            }
            let (before, after) = (
                &e[k.saturating_sub(far)..k.saturating_sub(skip - 1)],
                &e[(k + skip).min(e.len())..(k + far + 1).min(e.len())],
            );
            let around = most(before).max(most(after)).max(-120.0);
            let t = ear.at(k);
            if e[k] - around <= over || cuts.iter().any(|c| (c - t).abs() <= 1.0 / ear.film.header.fps) {
                continue;
            }
            last = Some(k);
            all.push((t, e[k] - around, e[k]));
        }
        for row in rows(all) {
            let by = row.iter().map(|c| c.1).fold(f64::MIN, f64::max);
            let (from, to) = (row[0].0, row[row.len() - 1].0 + STEP);
            let say = if row.len() == 1 {
                format!("one sample jumps {by:.0} dB farther than any near it ({over} is the most)")
            } else {
                let what = if level == Level::Info { ": a sound that is repeated, likely meant" } else { "" };
                format!(
                    "{} clicks in a row, up to {by:.0} dB farther than any sample near them ({over} is the most){what}",
                    row.len()
                )
            };
            let f = Found { level, from, to, measured: by, limit: over, unit: "dB", bound: 0.02 };
            out.push(finding(ear.film, &CLICK, f, say));
        }
    }
}

// ---------------------------------------------------------------- sound.length
static LENGTH: Law = Law {
    id: "sound.length",
    title: "Sound and picture end together",
    law: "The sound track ends no more than apart seconds before or after the last picture.",
    grade: Level::Fail,
    needs: &[Need::Sound],
    params: &[Param { name: "apart", default: 0.25, unit: "s", source: "over the 20 to 60 ms that the frames of a codec add, under what is noticed at the end (choice)" }],
    proof: "The end of the sound is its first sample and its number of samples, both counted from the first picture; the end of \
        the picture is the end of its last frame. Both are facts of the file. The picture is known to one frame.",
    limits: "INFO until you state a number. A track of the right length can be silent at its end: sound.gap tells that. Players \
        differ in what they do: some hold the last picture, some stop the sound.",
    fix: "cut both to one length when the film is written",
};
struct Length;
impl Check for Length {
    fn law(&self) -> &'static Law {
        &LENGTH
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let Some(s) = &cx.film.sound else { return };
        if s.begun || s.goes_on {
            out.skip("this is a part of a longer video, so its end is not the end");
            return;
        }
        let apart = cx.param(&LENGTH, "apart");
        let (sound, picture) = (s.end(), cx.film.header.duration);
        out.tested();
        let off = sound - picture;
        if off.abs() <= apart + 1e-9 {
            return;
        }
        let say = format!(
            "the sound ends {:.2} s {} the picture ({apart} s is the most)",
            off.abs(),
            if off < 0.0 { "before" } else { "after" }
        );
        let f = Found {
            level: said(cx, &LENGTH, &["apart"]),
            from: sound.min(picture),
            to: sound.max(picture),
            measured: off.abs(),
            limit: apart,
            unit: "s",
            bound: (1.0 / cx.film.header.fps).min(0.05),
        };
        out.push(finding(cx.film, &LENGTH, f, say));
    }
}

// ---------------------------------------------------------------- sound.cue
static CUE: Law = Law {
    id: "sound.cue",
    title: "A declared sound comes with its picture",
    law: "At each declared cue a sound begins no more than early seconds before and no more than late seconds after the picture.",
    grade: Level::Fail,
    needs: &[Need::Sound, Need::Intent],
    params: &[
        Param { name: "early", default: 0.04, unit: "s", source: "EBU R37-2007, table 1: sound before picture, at most 40 ms at the output" },
        Param { name: "late", default: 0.06, unit: "s", source: "EBU R37-2007, table 1: sound after picture, at most 60 ms at the output" },
    ],
    proof: "A sound begins where the level rises by 10 dB or more over the loudest step from 20 to 50 ms before. All such times \
        within a quarter of a second of the cue are found. FAIL needs one of two things: silence all around the cue, or a \
        sound that begins at the wrong time while none of its strength begins in the right one: all that is heard there is 12 dB \
        weaker, or it is the end of the same sound and only falls. The time is known to one step of 5 ms, and that is the bound.",
    limits: "Only what is declared is checked, with cues in the film or [[cue]] in the config: nobody can tell from a picture \
        what should be heard. It hears that something begins, not whether it is the right sound. A sound that swells \
        slowly, or one under a louder bed, is UNSURE.",
    fix: "move the sound to its picture",
};
struct OnCue;
impl Check for OnCue {
    fn law(&self) -> &'static Law {
        &CUE
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let cues = &cx.film.intent.cues;
        if cues.is_empty() {
            out.skip("no cue is declared");
            return;
        }
        let Some(ear) = Ear::of(cx, out) else { return };
        let d = ear.list(&ear.s.level);
        for c in cues {
            self.cue(cx, &ear, &d, c, out);
        }
    }
}
impl OnCue {
    fn cue(&self, cx: &Cx, ear: &Ear, d: &[f64], c: &Cue, out: &mut Out) {
        let (early, late) = (c.early.unwrap_or(cx.param(&CUE, "early")), c.late.unwrap_or(cx.param(&CUE, "late")));
        let name =
            c.name.as_ref().map_or(format!("the cue at {} s", c.at), |n| format!("the cue \"{n}\" at {} s", c.at));
        let reach = 0.25f64.max(early + 0.1).max(late + 0.1);
        let step = |t: f64| ((t - ear.s.start) / STEP).floor();
        let (a, b) = (step(c.at - reach), step(c.at + reach));
        if a < 10.0 && ear.s.begun || b as usize >= d.len() && ear.s.goes_on {
            out.unsure(format!("{name} is at the edge of the part that was recorded"));
            return;
        }
        // before its first sample and after its last one a track is silent
        let at = |k: f64| if k < 0.0 || k as usize >= d.len() { -100.0 } else { d[k as usize].max(-100.0) };
        let span = |a: f64, b: f64| (0..=(b - a).max(0.0) as usize).map(|i| at(a + i as f64)).fold(-100.0, f64::max);
        let all: Vec<f64> = (0..=(b - a) as usize).map(|i| a + i as f64).collect();
        let begins = |k: &f64| {
            at(*k) > -50.0 && at(*k) - span(*k - 10.0, *k - 4.0) >= 10.0 && at(*k) - span(*k - 3.0, *k - 1.0) >= 3.0
        };
        let off = |k: f64| ear.s.start + k * STEP - c.at;
        let starts: Vec<f64> = all.iter().copied().filter(begins).collect();
        let fits = |k: &&f64| off(**k) >= -early - STEP && off(**k) <= late + 1e-9;
        if starts.iter().any(|k| fits(&k)) {
            out.tested();
            return;
        }
        let right = span(step(c.at - early), step(c.at + late));
        let seen = |f: &mut Finding| {
            let id = c.name.clone().unwrap_or_else(|| format!("{}", c.at));
            f.seen = vec![Seen { id: format!("cue:{id}"), t: c.at, bbox: None }];
        };
        let near = starts.iter().copied().min_by(|x, y| off(*x).abs().total_cmp(&off(*y).abs()));
        let (from, to) = (c.at, c.at);
        // a sound that began too early may still ring in the right time; then nothing may rise there
        let (x, y) = (step(c.at - early), step(c.at + late));
        let falls = all.iter().filter(|k| **k >= x && **k <= y).all(|k| at(*k) - span(*k - 4.0, *k - 1.0) < 3.0);
        let clear = |k: &f64| {
            let by = span(*k, *k + 6.0) - right;
            by >= 12.0 || off(*k) > 0.0 && right < -50.0 || off(*k) < 0.0 && by >= 3.0 && falls
        };
        if let Some(k) = near.filter(clear) {
            out.tested();
            let t = off(k);
            let (limit, side) = if t < 0.0 { (early, "before") } else { (late, "after") };
            let f = Found {
                level: Level::Fail,
                from: from.min(c.at + t),
                to: to.max(c.at + t),
                measured: t.abs(),
                limit,
                unit: "s",
                bound: STEP,
            };
            let ms = |x: f64| (x * 1000.0).round();
            let mut f = finding(
                ear.film,
                &CUE,
                f,
                format!("{name}: its sound begins {} ms {side} it ({} is the most)", ms(t.abs()), ms(limit)),
            );
            seen(&mut f);
            out.push(f);
        } else if starts.is_empty() && span(a, b) < -50.0 {
            out.tested();
            let f = Found {
                level: Level::Fail,
                from: c.at - early,
                to: c.at + late,
                measured: 1.0,
                limit: 0.0,
                unit: "missing",
                bound: 0.0,
            };
            let mut f =
                finding(ear.film, &CUE, f, format!("{name}: there is silence for {reach} s before and after it"));
            seen(&mut f);
            out.push(f);
        } else {
            out.unsure(format!(
                "{name}: no clear beginning of a sound near it. It may swell slowly or lie under a louder one"
            ));
        }
    }
}

#[cfg(test)]
#[path = "sound_tests.rs"]
mod tests;
