//! The demo films are golden films for every check at once: the good ones must stay clean, and the bad ones hold a known
//! fault for each check named here. A check that does not exist yet is passed over and counted.
use film_core::{config::Config, contract::*, film::Film, report};

fn film(name: &str) -> Film {
    let p = format!("{}/demo/{name}.jsonl", env!("CARGO_MANIFEST_DIR"));
    Film::parse(&std::fs::read_to_string(p).unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"))
}
fn checks() -> Vec<Box<dyn Check>> {
    film_2d::checks().into_iter().chain(film_3d::checks()).collect()
}

const FAULTS: [(&str, &[&str]); 2] = [
    (
        "bad-2d",
        &[
            "text.safe",
            "text.overlap",
            "text.contrast",
            "text.font",
            "box.frame",
            "box.size",
            "box.hidden",
            "box.opaque",
            "box.apart",
            "box.inside",
            "box.contact",
        ],
    ),
    (
        "bad-3d",
        &[
            "cam.solid",
            "cam.roll",
            "view.frame",
            "view.size",
            "view.hidden",
            "touch.gap",
            "touch.slide",
            "rig.length",
            "texture.missing",
            "light.none",
            "spin.alias",
        ],
    ),
];

#[test]
fn good_films_have_no_fault() {
    for name in ["good-2d", "good-3d"] {
        let r = report::run(&film(name), &Config::default(), &checks());
        assert!(!r.broken() && r.counts.fail == 0 && r.counts.pass > 0, "{name}\n{}", report::text(&r, false));
    }
}

#[test]
fn bad_films_have_every_fault() {
    let mut waiting = Vec::new();
    for (name, ids) in FAULTS {
        let r = report::run(&film(name), &Config::default(), &checks());
        assert!(!r.broken());
        for id in ids {
            match r.checks.iter().find(|c| c.id == *id) {
                Some(c) if c.verdict == Verdict::Fail => {}
                Some(_) if checks().iter().any(|c| c.law().id == *id && c.law().grade == Level::Info) => {}
                Some(c) => panic!(
                    "{name} has a fault for {id}, but the verdict is {:?}\n{}",
                    c.verdict,
                    report::text(&r, false)
                ),
                None => waiting.push(*id),
            }
        }
    }
    println!("faults in the demo films with no check yet: {}", waiting.join(", "));
}
