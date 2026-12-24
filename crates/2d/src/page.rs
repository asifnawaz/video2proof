//! Checks on texts that belong together: text.last.
use crate::{
    legible::{floor_of, is_text, name_of, plain, shows},
    text::SEEN,
    track::{alpha, tracks, Track},
};
use film_core::{
    contract::*,
    film::Film,
    model::{Op, Rect, Sampling},
};

/// The checks of this file.
pub fn checks() -> Vec<Box<dyn Check>> {
    vec![Box::new(Last)]
}

static LAST: Law = Law {
    id: "text.last",
    title: "The last words of a page can be read",
    law: "When texts that came one after another leave together, each one that came after at least two of the others was settled for at least read seconds for each of its words.",
    grade: Level::Fail,
    needs: &[Need::Ops],
    params: &[Param {
        name: "read",
        default: 0.25,
        unit: "s for each word",
        source: "silent reading of English non-fiction, 238 words a minute on average (Brysbaert 2019, a review of 190 studies). An average is no law, so this default only gives INFO. A FAIL needs the user's own number",
    }],
    proof: "Which texts leave together is read from the samples: they are drawn in the same sample and in none after it. The order \
        in which they came is the order of their first samples. The settled time is a sum of differences of sample times. The \
        limit is the user's own number, or an INFO default.",
    limits: "It knows only words that are operations of their own; a line that is typed as one text is for text.time. Texts that \
        are drawn until the end of the film are not tested, since a recording may stop early, and neither are single letters, \
        which are often parts of a word. A word that is drawn again over the same word, or over its line, counts as settled for \
        as long as the longer of the two. Whether something covers the text is not looked at. In a sparse film a sample holds \
        until the next, which can only make a time longer.",
    fix: "let the page stand until its last word has been read, or start the next page with that word",
};
struct Last;

/// One text from its first sample to its last.
struct Life<'a> {
    track: &'a Track,
    text: String,
    first: usize,
    last: usize,
    settled: f64,
    /// where it shows in its last sample
    place: Rect,
}
impl<'a> Life<'a> {
    fn new(track: &'a Track, film: &Film) -> Option<Life<'a>> {
        let (peak, floor) = floor_of(track, film);
        let (a, b) = (track.steps.first()?, track.steps.last()?);
        let own: Vec<_> = track.steps.iter().filter(|s| alpha(s.get(film)) > floor).collect();
        let settled = own.iter().map(|s| film.hold(s.sample)).map(|(from, to)| to - from).sum();
        let op: &Op = b.get(film);
        (peak >= SEEN).then(|| Life {
            track,
            text: plain(op),
            first: a.sample,
            last: b.sample,
            settled,
            place: shows(op),
        })
    }
    /// The same words at the same place, or a line that holds them there.
    fn holds(&self, o: &Life) -> bool {
        let ([x, y, w, h], p) = (self.place, o.place);
        let (cx, cy) = (p[0] + p[2] / 2.0, p[1] + p[3] / 2.0);
        let word = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        let (all, part) = (word(&self.text), word(&o.text));
        cx >= x && cx <= x + w && cy >= y && cy <= y + h && all.windows(part.len()).any(|v| v == part)
    }
}

impl Check for Last {
    fn law(&self) -> &'static Law {
        &LAST
    }
    fn run(&self, cx: &Cx, out: &mut Out) {
        let film = cx.film;
        let level = if cx.stated(&LAST, "read") { Level::Fail } else { Level::Info };
        let read = cx.param(&LAST, "read");
        let all = tracks(film, is_text);
        let mut lives: Vec<Life> = all.iter().filter_map(|t| Life::new(t, film)).collect();
        // what is drawn until the film ends did not leave
        lives.retain(|l| l.last + 1 < film.samples.len());
        lives.sort_by_key(|l| (l.last, l.first));
        for page in lives.chunk_by(|a, b| a.last == b.last) {
            // a word that is drawn twice is one word of the page
            let words: Vec<&Life> = (page.iter().enumerate())
                .filter(|(i, l)| {
                    !page.iter().enumerate().any(|(j, o)| j != *i && o.holds(l) && (o.first, j) < (l.first, *i))
                })
                .map(|(_, l)| l)
                .collect();
            for l in &words {
                let before = words.iter().filter(|o| o.first < l.first).count();
                if before < 2 || l.text.chars().filter(|c| c.is_alphanumeric()).count() < 2 {
                    continue;
                }
                out.tested();
                let settled = page.iter().filter(|o| o.holds(l)).map(|o| o.settled).fold(l.settled, f64::max);
                let need = read * l.text.split_whitespace().count() as f64;
                // one frame less is a fault, rounding is not
                if settled >= need - 1e-9 {
                    continue;
                }
                let (from, to) = (film.samples[l.first].t, film.hold(l.last).1);
                let op = l.track.steps[0].get(film);
                let frames = film.header.sampling == Sampling::Frames;
                out.push(Finding {
                    check: LAST.id,
                    level,
                    from,
                    to,
                    line: film.lines[l.first],
                    seen: vec![Seen { id: name_of(op), t: from, bbox: Some(shows(op)) }],
                    measured: settled,
                    limit: need,
                    unit: "s",
                    bound: 1e-9,
                    basis: if frames { Basis::Sample } else { Basis::Between },
                    message: format!(
                        "\"{}\" is settled for {settled:.2} s before it leaves at {to:.2} s with the {before} texts that came before it \
                         ({need:.2} s is the least)",
                        l.track.steps[l.track.steps.len() - 1].get(film).text.as_ref().map_or("", |t| &t.string)
                    ),
                    waived: None,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use film_core::{config::*, model::*, report::CheckReport, testkit::*};

    const FPS: f64 = 30.0;
    /// A word of a page: it comes at this frame, fades in over some frames, and the page leaves before frame end.
    #[derive(Clone, Copy)]
    struct Word {
        from: usize,
        fade: usize,
        end: usize,
    }
    fn strength(w: Word, k: usize) -> f64 {
        ((k - w.from + 1) as f64 / (w.fade + 1) as f64).min(1.0)
    }
    const NAMES: [&str; 6] = ["Boats", "leave", "at", "nine", "from", "here"];
    fn word(i: usize, alpha: f64) -> Op {
        Op { alpha, ..words(&format!("w{i}"), NAMES[i], [90.0 + 150.0 * i as f64, 300.0, 130.0, 48.0]) }
    }
    fn film(page: &[Word]) -> Film {
        let ops = |k: usize| {
            let on = page.iter().enumerate().filter(|(_, w)| k >= w.from && k < w.end);
            on.map(|(i, w)| word(i, strength(*w, k))).collect()
        };
        Make::frames([1080.0, 1920.0], FPS, 3.0, |k, t| Sample { ops: Some(ops(k)), ..at(t) }).build()
    }
    fn stated() -> Config {
        Config::parse("[check.\"text.last\"]\nread = 0.25\n").expect("a config")
    }
    fn go(f: &Film) -> CheckReport {
        one(Box::new(Last), f, &stated())
    }
    /// Four words, ten frames apart, and the last one is there for so many frames.
    fn page(last: usize) -> Vec<Word> {
        (0..4).map(|i| Word { from: 10 * i, fade: 0, end: 30 + last }).collect()
    }

    #[test]
    fn good_text_last() {
        // 8 frames are 0.267 s
        let r = go(&film(&page(8)));
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Pass, 0), "{r:?}");
        // words that all come at once have no last one, and neither have two
        let at_once: Vec<Word> = (0..4).map(|_| Word { from: 5, fade: 0, end: 9 }).collect();
        assert_eq!(go(&film(&at_once)).verdict, Verdict::Skip);
        assert_eq!(go(&film(&page(2)[2..])).verdict, Verdict::Skip);
        // the words leave one by one
        let one_by_one: Vec<Word> = (0..4).map(|i| Word { from: 10 * i, fade: 0, end: 10 * i + 5 }).collect();
        assert_eq!(go(&film(&one_by_one)).verdict, Verdict::Skip);
        // the film ends with the page
        let to_the_end: Vec<Word> = (0..4).map(|i| Word { from: 58 + 10 * i, fade: 0, end: 90 }).collect();
        assert_eq!(go(&film(&to_the_end)).verdict, Verdict::Skip);
    }

    #[test]
    fn bad_text_last() {
        // 7 frames are 0.233 s
        let r = go(&film(&page(7)));
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Fail, 1), "{r:?}");
        let f = &r.findings[0];
        assert_eq!((f.from, f.to, f.seen[0].id.as_str()), (1.0, 37.0 / FPS, "op:w3"));
        assert!((f.measured - 7.0 / FPS).abs() < 1e-9, "{f:?}");
        // the fade in does not count
        let slow: Vec<Word> = page(12).into_iter().map(|w| Word { fade: 8, ..w }).collect();
        assert_eq!(go(&film(&slow)).verdict, Verdict::Fail);
        // two words come too late
        let mut two = page(3);
        two[2].from = 28;
        assert_eq!(go(&film(&two)).findings.len(), 2);
        // without a stated limit it is only INFO
        assert_eq!(one(Box::new(Last), &film(&page(7)), &Config::default()).verdict, Verdict::Info);
    }

    #[test]
    fn a_word_that_lights_up_in_a_line_that_stands_can_be_read() {
        // all words stand from the start in grey, and light up one after another
        let lit = |line: bool| {
            let ops = move |k: usize| {
                let mut ops: Vec<Op> = vec![];
                if k < 34 && line {
                    ops.push(words("line", "Boats leave at nine", [90.0, 300.0, 580.0, 48.0]));
                } else if k < 34 {
                    ops.extend((0..4).map(|i| Op { id: Some(format!("grey{i}")), ..word(i, 0.4) }));
                }
                ops.extend((0..4).filter(|i| k >= 10 * i && k < 34).map(|i| word(i, 1.0)));
                ops
            };
            Make::frames([1080.0, 1920.0], FPS, 3.0, |k, t| Sample { ops: Some(ops(k)), ..at(t) }).build()
        };
        for line in [true, false] {
            let r = go(&lit(line));
            assert!(r.findings.is_empty(), "{r:?}");
        }
        // two words, each drawn twice, are two words and not four
        let twice = |k: usize| {
            let on = (0..2).filter(|i| k >= 10 * i && k < 12);
            on.flat_map(|i| {
                [("under", 0.4), ("over", 1.0)].map(|(n, a)| Op { id: Some(format!("{n}{i}")), ..word(i, a) })
            })
            .collect()
        };
        let f = Make::frames([1080.0, 1920.0], FPS, 3.0, |k, t| Sample { ops: Some(twice(k)), ..at(t) }).build();
        assert_eq!(go(&f).verdict, Verdict::Skip);
        // the last word fades in slowly, and a copy over it is there at once: it can be read by the copy
        let copy = |k: usize| {
            let mut ops: Vec<Op> = (0..2).filter(|i| k >= 5 * i && k < 40).map(|i| word(i, 1.0)).collect();
            if (20..40).contains(&k) {
                ops.push(word(2, (k - 19) as f64 / 20.0));
            }
            if (21..40).contains(&k) {
                ops.push(Op { id: Some("copy".into()), ..word(2, 1.0) });
            }
            ops
        };
        let f = Make::frames([1080.0, 1920.0], FPS, 3.0, |k, t| Sample { ops: Some(copy(k)), ..at(t) }).build();
        let r = go(&f);
        assert_eq!((r.verdict, r.findings.len()), (Verdict::Pass, 0), "{r:?}");
        // letters that make up a word are no words
        let letters = |k: usize| {
            let on = (0..4).filter(|i| k >= 2 * i && k < 9);
            on.map(|i| words(&format!("l{i}"), &NAMES[3][i..=i], [90.0 + 40.0 * i as f64, 300.0, 36.0, 48.0])).collect()
        };
        let f = Make::frames([1080.0, 1920.0], FPS, 3.0, |k, t| Sample { ops: Some(letters(k)), ..at(t) }).build();
        assert_eq!(go(&f).verdict, Verdict::Skip);
    }

    /// Random pages, decided again by counting frames from the numbers they were made of.
    #[test]
    fn prop_text_last() {
        let (mut r, mut good, mut bad) = (Rng(77), 0, 0);
        for _ in 0..600 {
            let leave = 40 + r.below(30);
            let spec: Vec<Word> = (0..3 + r.below(4))
                .map(|_| {
                    let from = r.below(leave - 1);
                    // most leave with the page, some before it
                    let end = if r.below(5) == 0 { from + 1 + r.below(leave - from - 1) } else { leave };
                    Word { from, fade: r.below(6), end }
                })
                .collect();
            let mut want: Vec<String> = vec![];
            for (i, w) in spec.iter().enumerate() {
                let peak = (w.from..w.end).map(|k| strength(*w, k)).fold(0.0, f64::max);
                let still = (0..90).filter(|k| *k >= w.from && *k < w.end && strength(*w, *k) >= 0.95 * peak).count();
                let mut before = 0;
                for (j, o) in spec.iter().enumerate() {
                    before += (i != j && o.end == w.end && o.from < w.from) as usize;
                }
                // a quarter of a second is 7.5 frames
                if before >= 2 && still <= 7 {
                    want.push(format!("op:w{i}"));
                }
            }
            let mut got: Vec<String> = go(&film(&spec)).findings.iter().map(|f| f.seen[0].id.clone()).collect();
            got.sort();
            assert_eq!(got, want);
            if want.is_empty() {
                good += 1
            } else {
                bad += 1
            }
        }
        println!("text.last: {good} good and {bad} bad films, none left out");
        assert!(good > 50 && bad > 50, "{good} {bad}");
    }
}
