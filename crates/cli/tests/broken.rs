//! No check may panic, hang or answer with a time that is not a number, whatever film the reader accepts.
//! Films are made strange by putting odd numbers into the demo films.
use film_core::{config::Config, contract::Check, film::Film, report, testkit::Rng};

const ODD: [&str; 16] = [
    "0", "-1", "1", "1e-9", "-1e-9", "0.5", "2", "90", "255", "1e6", "-1e6", "1e12", "1e150", "-1e150", "1e300",
    "1e-300",
];

#[test]
fn odd_numbers_break_no_check() {
    let checks: Vec<Box<dyn Check>> = film_2d::checks().into_iter().chain(film_3d::checks()).collect();
    let mut cfg = Config::default();
    cfg.safe.insert("text".into(), [0.1, 0.1, 0.8, 0.8]);
    let (mut r, mut taken, mut refused) = (Rng(77), 0, 0);
    for name in ["good-2d", "bad-2d", "good-3d", "bad-3d", "good-sound", "bad-sound", "bad-person"] {
        let text = std::fs::read_to_string(format!("{}/demo/{name}.jsonl", env!("CARGO_MANIFEST_DIR"))).unwrap();
        // the start and end of every number
        let b = text.as_bytes();
        let part = |c: u8| c.is_ascii_digit() || b"+-.eE".contains(&c);
        let mut spots = Vec::new();
        let mut i = 1;
        while i < b.len() {
            if (b[i].is_ascii_digit() || b[i] == b'-') && b":,[".contains(&b[i - 1]) {
                let end = (i..b.len()).find(|k| !part(b[*k])).unwrap_or(b.len());
                spots.push((i, end));
                i = end;
            }
            i += 1;
        }
        for _ in 0..400 {
            let mut t = text.clone();
            let mut at: Vec<_> = (0..1 + r.below(4)).map(|_| spots[r.below(spots.len())]).collect();
            at.sort();
            at.dedup();
            for (a, b) in at.into_iter().rev() {
                t.replace_range(a..b, ODD[r.below(ODD.len())]);
            }
            let Ok(film) = Film::parse(&t) else {
                refused += 1;
                continue;
            };
            taken += 1;
            let rep = report::run(&film, &cfg, &checks);
            for c in &rep.checks {
                assert!(c.error.is_none(), "{} on a changed {name}: {:?}", c.id, c.error);
            }
            assert!(serde_json::from_str::<serde_json::Value>(&report::json(&rep)).is_ok());
        }
    }
    println!("{taken} strange films went through every check, {refused} were refused by the reader");
    assert!(taken > 400);
}
