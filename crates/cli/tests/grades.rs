//! A law may only claim FAIL when it has a test on a good film, on a bad film, and a property test
//! (docs/DESIGN.md, section 4).
use film_core::{contract::*, registry::Registry};
use std::{fs, path::Path};

fn sources(krate: &str) -> String {
    let (mut folders, mut files) =
        (vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(krate).join("src")], vec![]);
    while let Some(d) = folders.pop() {
        for p in fs::read_dir(&d).unwrap().map(|f| f.unwrap().path()) {
            if p.is_dir() {
                folders.push(p)
            } else if p.extension().is_some_and(|e| e == "rs") {
                files.push(p)
            }
        }
    }
    files.sort();
    files.iter().map(|p| fs::read_to_string(p).unwrap() + "\n").collect()
}

/// a function of that name, marked as a test and not ignored
fn has_test(source: &str, name: &str) -> bool {
    let Some(at) = source.find(&format!("fn {name}()")) else { return false };
    let above = source[..at].rsplit_once('\n').map_or("", |s| s.0);
    let marks: Vec<&str> = above
        .lines()
        .rev()
        .take_while(|l| l.trim_start().starts_with("#[") || l.trim_start().starts_with("//"))
        .collect();
    marks.iter().any(|l| l.trim() == "#[test]") && !marks.iter().any(|l| l.contains("ignore"))
}

#[test]
fn every_fail_law_has_its_three_tests() {
    let mut missing = Vec::new();
    for (krate, checks) in [("2d", film_2d::checks()), ("3d", film_3d::checks())] {
        let source = sources(krate);
        for l in checks.iter().map(|c| c.law()).filter(|l| l.grade == Level::Fail) {
            for kind in ["good", "bad", "prop"] {
                let name = format!("{kind}_{}", l.id.replace('.', "_"));
                if !has_test(&source, &name) {
                    missing.push(format!("{krate}: {} has grade FAIL but no test {name}", l.id));
                }
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

#[test]
fn the_registry_is_sound() {
    let all = Registry::new(film_2d::checks().into_iter().chain(film_3d::checks()).collect());
    assert!(all.map_err(|e| panic!("{e}")).is_ok());
}

#[test]
fn a_missing_or_silenced_test_is_noticed() {
    let s = "#[test]\nfn good_a_b() {}\n#[test]\n#[ignore]\nfn bad_a_b() {}\nfn prop_a_b() {}\n";
    assert!(has_test(s, "good_a_b") && !has_test(s, "bad_a_b") && !has_test(s, "prop_a_b") && !has_test(s, "good_x"));
}

/// The macro `name!` and the package say the same name, and so do the film writers.
#[test]
fn the_name_is_the_same_everywhere() {
    assert_eq!(film_core::NAME, env!("CARGO_PKG_NAME"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (file, line) in [("recorders/js/film.mjs", "NAME = '@';"), ("recorders/python/film.py", "NAME = \"@\"")] {
        let text = fs::read_to_string(root.join(file)).unwrap();
        assert!(text.contains(&line.replace('@', film_core::NAME)), "{file}");
    }
}
