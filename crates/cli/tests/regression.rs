//! The regression set: films of the kinds that people really make, each as it should be and some with one planted fault.
//! regression/expected.txt says what must come out. A FAIL on a good film is the worst fault this program can have.
use serde_json::Value;
use std::{collections::BTreeSet, fs, process::Command};

const SET: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../regression");
/// A fault may be found a frame or so late: the films hold ten frames a second.
const NEAR: f64 = 0.15;

fn check(film: &str, profile: &str) -> Value {
    let mut c = Command::new(env!("CARGO_BIN_EXE_video2proof"));
    c.args(["check", film, "--format", "json"]).current_dir(SET);
    if profile != "-" {
        c.args(["--profile", profile]);
    }
    let o = c.output().unwrap();
    serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("{film}: {e}\n{}", String::from_utf8_lossy(&o.stderr)))
}
/// Every FAIL as (check, from, to), and the checks that are not sure.
fn found(r: &Value) -> (Vec<(String, f64, f64)>, BTreeSet<String>) {
    let (mut fails, mut unsure) = (Vec::new(), BTreeSet::new());
    for c in r["checks"].as_array().unwrap() {
        let id = c["id"].as_str().unwrap();
        for f in c["findings"].as_array().unwrap().iter().filter(|f| f["level"].as_str() == Some("FAIL")) {
            fails.push((id.to_string(), f["from"].as_f64().unwrap(), f["to"].as_f64().unwrap()));
        }
        if !c["unsure"].as_array().unwrap().is_empty() {
            unsure.insert(id.to_string());
        }
    }
    (fails, unsure)
}
fn list() -> Vec<[String; 3]> {
    let text = fs::read_to_string(format!("{SET}/expected.txt")).unwrap();
    let cut = |l: &str| {
        let p: Vec<String> = l.split('|').map(|s| s.trim().to_string()).collect();
        <[String; 3]>::try_from(p).unwrap_or_else(|_| panic!("three parts: {l}"))
    };
    text.lines().filter(|l| !l.starts_with('#') && !l.is_empty()).map(cut).collect()
}

#[test]
fn the_set_gives_what_is_expected() {
    let mut wrong = Vec::new();
    let (mut good, mut bad) = (0, 0);
    for [name, profile, want] in list() {
        let (fails, unsure) = found(&check(&format!("films/{name}.jsonl"), &profile));
        if name.contains("/good-") {
            good += 1;
            let may: BTreeSet<String> = want.split(' ').skip(1).map(String::from).collect();
            if !fails.is_empty() || unsure != may {
                wrong.push(format!("{name}: wanted {want}, got FAIL {fails:?}, unsure {unsure:?}"));
            }
            continue;
        }
        bad += 1;
        let planted: Vec<(&str, f64, f64)> = want
            .split("; ")
            .map(|w| {
                let p: Vec<&str> = w.split(' ').collect();
                (p[0], p[1].parse().unwrap(), p[2].parse().unwrap())
            })
            .collect();
        let is = |f: &(String, f64, f64), p: &(&str, f64, f64)| {
            f.0 == p.0 && (f.1 - p.1).abs() <= NEAR && (f.2 - p.2).abs() <= NEAR
        };
        if !planted.iter().all(|p| fails.iter().any(|f| is(f, p)))
            || !fails.iter().all(|f| planted.iter().any(|p| is(f, p)))
        {
            wrong.push(format!("{name}: wanted {want}, got {fails:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(good >= 80 && bad >= 20, "{good} good and {bad} bad films");
}

#[test]
fn every_film_is_on_the_list_and_every_line_has_a_film() {
    let on_disk: BTreeSet<String> = ["2d", "3d"]
        .iter()
        .flat_map(|d| {
            fs::read_dir(format!("{SET}/films/{d}"))
                .unwrap()
                .map(move |f| format!("{d}/{}", f.unwrap().file_name().into_string().unwrap()))
        })
        .collect();
    let listed: BTreeSet<String> = list().into_iter().map(|l| format!("{}.jsonl", l[0])).collect();
    assert_eq!(on_disk, listed);
}

/// One minute with one subject that is known by its bounds, on a floor, with nothing in front. This took a minute once.
#[test]
fn a_long_film_with_nothing_in_front_is_settled() {
    let mut film = String::from(
        r#"{"type":"header","format":1,"size":[1920,1080],"fps":30,"duration":60,"sampling":"frames","clip_z":"neg_one_one","delta":true}
{"type":"material","id":"m","lit":false}
{"type":"mesh","id":"floor","positions":[[-20,0,-20],[20,0,-20],[20,0,20],[-20,0,20]],"triangles":[[0,2,1],[0,3,2]]}
{"type":"node","id":"floor","bounds":[[-20,0,-20],[20,0,20]],"mesh":"floor","material":"m"}
{"type":"node","id":"hero","bounds":[[-0.4,0,-0.4],[0.4,1.8,0.4]],"material":"m"}
{"type":"intent","subjects":[{"of":"node:hero","min_visible":0.5}]}
"#,
    );
    let place = |x: f64| format!("[1,0,0,0,0,1,0,0,0,0,1,0,{x},0,0,1]");
    for k in 0..1800 {
        let view = r#""camera":{"id":"c","view":[1,0,0,0,0,1,0,0,0,0,1,0,0,-1.2,-6,1],"proj":[1.5409755894846282,0,0,0,0,2.7395121590837834,0,0,0,0,-1.002002002002002,-1,0,0,-0.20020020020020018,0],"near":0.1,"far":100},"#;
        let floor = format!(r#""floor":{{"world":{}}},"#, place(0.0));
        let (view, floor) = if k == 0 { (view, floor.as_str()) } else { ("", "") };
        let hero = place((k as f64 / 1000.0).sin());
        film += &format!(
            "{{\"type\":\"sample\",\"t\":{},{view}\"nodes\":{{{floor}\"hero\":{{\"world\":{hero}}}}}}}\n",
            k as f64 / 30.0
        );
    }
    film += "{\"type\":\"end\",\"samples\":1800}\n";
    let path = std::env::temp_dir().join(format!("video2proof-minute-{}.jsonl", std::process::id()));
    fs::write(&path, film).unwrap();
    let r = check(path.to_str().unwrap(), "-");
    fs::remove_file(&path).unwrap();
    assert_eq!(r["verdict"], "PASS", "{r}");
    let seen = r["checks"].as_array().unwrap().iter().find(|c| c["id"] == "view.hidden").unwrap();
    assert_eq!(seen["verdict"], "PASS");
}
