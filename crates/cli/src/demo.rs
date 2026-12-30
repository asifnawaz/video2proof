//! The command demo: films with known faults, inside the program.
use crate::{args::Args, registry, say};
use film_core::{
    config::{Config, Crop, Loudness},
    film::Film,
    report,
};
use std::{fs, io::Write, path::Path};

const FILMS: [(&str, &str); 8] = [
    ("good-2d", include_str!("../demo/good-2d.jsonl")),
    ("bad-2d", include_str!("../demo/bad-2d.jsonl")),
    ("good-3d", include_str!("../demo/good-3d.jsonl")),
    ("bad-3d", include_str!("../demo/bad-3d.jsonl")),
    ("good-sound", include_str!("../demo/good-sound.jsonl")),
    ("bad-sound", include_str!("../demo/bad-sound.jsonl")),
    ("good-person", include_str!("../demo/good-person.jsonl")),
    ("bad-person", include_str!("../demo/bad-person.jsonl")),
];

pub fn run(a: Args) -> Result<u8, String> {
    if let Some(dir) = a.get("write") {
        return save(Path::new(dir));
    }
    let names: &[&str] = match a.words() {
        [] => &["bad-2d", "bad-3d", "bad-sound", "bad-person"],
        [w] if w == "2d" => &["bad-2d"],
        [w] if w == "3d" => &["bad-3d"],
        [w] if w == "sound" => &["bad-sound"],
        [w] if w == "person" => &["bad-person"],
        _ => return Err("demo takes 2d, 3d, sound or person, or nothing for all".into()),
    };
    let all = registry()?;
    let mut broken = false;
    for (name, text) in FILMS.iter().filter(|f| names.contains(&f.0)) {
        let film = Film::parse(text).map_err(|e| format!("{name}: {e}"))?;
        // how loud a film should be, how it is cropped and what a player covers is for the user to say, so the demo says it
        // like a user
        let loudness = film.sound.as_ref().map(|_| Loudness::named("ebu-r128")).transpose()?;
        let mut with = loudness.as_ref().map_or(String::new(), |l| format!(", with --loudness {}", l.name));
        let mut cfg = Config { loudness, ..Default::default() };
        if *name == "bad-2d" {
            cfg.crop.insert("feed".into(), Crop::Ratio(0.8));
            cfg.player.insert("caption".into(), [0.0, 0.84, 0.8, 0.1]);
            with = ", with [crop] feed = \"4:5\" and [player] caption = [0, 0.84, 0.8, 0.1]".into();
        }
        let r = report::run(&film, &cfg, all.checks());
        broken |= r.broken();
        say(&format!(
            "{name}: {} samples, {} s{with}\n\n{}\n",
            film.samples.len(),
            film.header.duration,
            report::text(&r, false)
        ))?;
    }
    say(concat!("These faults are there on purpose. ", film_core::name!(), " demo --write DIR saves the films.\n"))?;
    Ok(if broken { 3 } else { 0 })
}

fn save(dir: &Path) -> Result<u8, String> {
    fs::create_dir_all(dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
    for (name, text) in FILMS {
        let p = dir.join(format!("{name}.jsonl"));
        // create_new: a file of the user is never overwritten
        let mut f = fs::File::options()
            .write(true)
            .create_new(true)
            .open(&p)
            .map_err(|e| format!("cannot write {}: {e}", p.display()))?;
        f.write_all(text.as_bytes()).map_err(|e| format!("cannot write {}: {e}", p.display()))?;
    }
    say(&format!("six films written to {}\n", dir.display()))
}
