//! The demo films are golden films for every check at once: the good ones must stay clean, and the bad ones hold a known
//! fault for each check named here. A check that does not exist yet is passed over and counted.
use film_core::{
    config::{Config, Crop, Loudness},
    contract::*,
    film::Film,
    report,
};

fn film(name: &str) -> Film {
    let p = format!("{}/demo/{name}.jsonl", env!("CARGO_MANIFEST_DIR"));
    Film::parse(&std::fs::read_to_string(p).unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"))
}
fn checks() -> Vec<Box<dyn Check>> {
    film_2d::checks().into_iter().chain(film_3d::checks()).collect()
}

/// Checks that only warn: in this film they have to.
const WARN: [(&str, &[&str]); 2] = [
    ("bad-sound", &["sound.clip", "sound.start", "sound.gap", "sound.stop", "sound.click", "sound.length"]),
    ("bad-person", &["rig.snap", "rig.through", "human.joint", "human.slide"]),
];

/// The sound films are judged by a named loudness profile, and the flat ones with a crop and a player, as in the command demo.
fn cfg(film: &Film) -> Config {
    let loudness = film.sound.as_ref().map(|_| Loudness::named("ebu-r128").unwrap());
    let mut c = Config { loudness, ..Default::default() };
    if film.samples.iter().any(|s| s.ops.is_some()) {
        c.crop.insert("feed".into(), Crop::Ratio(0.8));
        c.player.insert("caption".into(), [0.0, 0.84, 0.8, 0.1]);
    }
    c
}

const FAULTS: [(&str, &[&str]); 4] = [
    ("bad-person", &[]),
    ("bad-sound", &["sound.loud", "sound.peak", "sound.cue"]),
    (
        "bad-2d",
        &[
            "text.safe",
            "text.crop",
            "text.player",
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
    for name in ["good-2d", "good-3d", "good-sound", "good-person"] {
        let film = film(name);
        let r = report::run(&film, &cfg(&film), &checks());
        assert!(!r.broken() && r.counts.fail == 0 && r.counts.pass > 0, "{name}\n{}", report::text(&r, false));
        let sound = r.checks.iter().filter(|c| c.id.starts_with("sound."));
        assert!(
            name != "good-sound" || sound.clone().count() == 9 && sound.clone().all(|c| c.verdict == Verdict::Pass)
        );
    }
}

#[test]
fn bad_films_have_every_fault() {
    let mut waiting = Vec::new();
    for (name, ids) in FAULTS {
        let film = film(name);
        let r = report::run(&film, &cfg(&film), &checks());
        assert!(!r.broken());
        for id in WARN.iter().filter(|w| w.0 == name).flat_map(|w| w.1) {
            let c = r.checks.iter().find(|c| c.id == *id).unwrap();
            assert_eq!(c.verdict, Verdict::Info, "{id}\n{}", report::text(&r, false));
        }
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
