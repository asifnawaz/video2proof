//! The program as a user runs it.
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

struct Run {
    code: i32,
    out: String,
    err: String,
}
fn run_in(dir: &Path, args: &[&str], stdin: &str) -> Run {
    let mut c = Command::new(env!("CARGO_BIN_EXE_video2proof"));
    let mut p = (c.args(args).current_dir(dir))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = p.stdin.take().unwrap().write_all(stdin.as_bytes()); // the program may not read it
    let o = p.wait_with_output().unwrap();
    let s = |b: Vec<u8>| String::from_utf8(b).unwrap();
    Run { code: o.status.code().unwrap(), out: s(o.stdout), err: s(o.stderr) }
}
fn run(args: &[&str]) -> Run {
    run_in(&demo(), args, "")
}
fn demo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("demo")
}
/// a fresh folder under the build folder
fn folder(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn exit_codes() {
    assert_eq!(run(&["check", "good-2d.jsonl"]).code, 0);
    let r = run(&["check", "bad-2d.jsonl"]);
    assert_eq!(r.code, 1);
    assert!(r.out.contains("FAIL  text.safe") && r.out.contains("fix:") && !r.out.contains('\x1b'), "{}", r.out);
    assert_eq!(run(&["check", "good-3d.jsonl"]).code, 0);
    assert_eq!(run(&["check", "bad-3d.jsonl", "--only", "cam.solid"]).code, 1);
    for (args, word) in [
        (&["check"][..], "name the film"),
        (&["check", "none.jsonl"], "cannot open"),
        (&["check", "."], "folder"),
        (&["check", "a", "b"], "one too many"),
        (&["check", "bad-2d.jsonl", "--formt", "json"], "Did you mean \"format\""),
        (&["check", "bad-2d.jsonl", "--format", "xml"], "text, json, sarif"),
        (&["check", "bad-2d.jsonl", "--only", "text.saef"], "Did you mean \"text.safe\""),
        (&["check", "bad-2d.jsonl", "--profile", "tall"], "vertical, square, wide"),
        (&["check", "bad-2d.jsonl", "--config", "none.toml"], "cannot read"),
        (&["check", "bad-2d.jsonl", "--output", "./bad-2d.jsonl"], "overwrite"),
        (&["chek"], "Did you mean \"check\""),
        (&["bad-2d.jsonl"], "video2proof check bad-2d.jsonl"),
        (&[], "--help"),
        (&["explain", "nope"], "no check"),
        (&["record", "x.glb"], "-o"),
        (&["record", "x.txt", "-o", "y"], "record takes"),
        (&["record", "x.glb", "-o", "y", "--size", "big"], "WxH"),
        (&["demo", "4d"], "2d, 3d, sound or person"),
    ] {
        let r = run(args);
        assert_eq!(r.code, 2, "{args:?}: {}", r.err);
        assert!(r.err.contains(word) && r.out.is_empty(), "{args:?}: \"{}\" lacks {word}", r.err);
    }
}

#[test]
fn a_bad_film_names_its_line() {
    let r = run_in(&demo(), &["check", "-"], "{\"type\":\"header\"}\n");
    assert_eq!(r.code, 2);
    assert!(r.err.starts_with("video2proof: stdin:1: missing field"), "{}", r.err);
}

#[test]
fn stdin_and_strict() {
    let film = |op: &str| {
        format!("{{\"type\":\"header\",\"format\":1,\"size\":[100,100],\"fps\":10,\"duration\":1,\"sampling\":\"sparse\",\"safe\":{{\"text\":[10,10,80,80]}}}}\n{{\"type\":\"sample\",\"t\":0,\"ops\":[{op}]}}\n{{\"type\":\"sample\",\"t\":0.9,\"ops\":[{op}]}}\n{{\"type\":\"end\",\"samples\":2}}\n")
    };
    let unsure =
        film("{\"kind\":\"text\",\"box\":[0,20,50,10],\"inexact\":true,\"text\":{\"string\":\"hi\",\"px\":10}}");
    let args = ["check", "-", "--only", "text.safe"];
    let r = run_in(&demo(), &args, &unsure);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("UNSURE"));
    assert_eq!(run_in(&demo(), &[&args[..], &["--strict"]].concat(), &unsure).code, 1);
    let r = run_in(&demo(), &args, &film(""));
    assert!(r.out.contains("Nothing was tested"), "{}", r.out);
}

#[test]
fn machine_formats() {
    let r = run(&["check", "bad-2d.jsonl", "--format", "json"]);
    let v: serde_json::Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!(
        (v["file"].as_str(), v["verdict"].as_str(), v["format"].as_u64()),
        (Some("bad-2d.jsonl"), Some("FAIL"), Some(1))
    );
    assert_eq!(r.out, run(&["check", "bad-2d.jsonl", "--format=json"]).out, "the same bytes each time");
    // an absolute path does not reach the report
    let full = demo().join("bad-2d.jsonl");
    let r = run_in(&folder("away"), &["check", full.to_str().unwrap(), "--format", "json"], "");
    assert!(r.out.contains("\"file\": \"bad-2d.jsonl\"") && !r.out.contains(demo().to_str().unwrap()));
    let r = run(&["check", "bad-2d.jsonl", "--format", "sarif"]);
    let v: serde_json::Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!(v["version"], "2.1.0");
    assert_eq!(
        v["runs"][0]["results"][0]["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "bad-2d.jsonl"
    );
}

#[test]
fn config_is_found_and_misspelt_limits_are_refused() {
    // outside the build folder: that one may lie in a repository, and its .git would be found
    let d = std::env::temp_dir().join(format!("video2proof-config-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(d.join("a/b")).unwrap();
    fs::copy(demo().join("bad-2d.jsonl"), d.join("a/b/film.jsonl")).unwrap();
    let off = "[[waive]]\ncheck = \"text.safe\"\nof = \"op:low\"\nreason = \"the small print goes there\"\n";
    fs::write(d.join("video2proof.toml"), off).unwrap();
    let args = ["check", "a/b/film.jsonl", "--only", "text.safe"];
    // some machines have a .git above their temporary folder too
    if !d.ancestors().any(|f| f.join(".git").exists()) {
        assert_eq!(run_in(&d, &args, "").code, 1, "without .git only the folder of the film is searched");
    }
    fs::create_dir(d.join(".git")).unwrap();
    let r = run_in(&d, &args, "");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("reason: the small print goes there") && r.err.contains("using"));
    for (text, word) in [
        (
            "[check.\"text.safe\"]\nhodl = 1\n",
            "video2proof.toml:2: text.safe has no parameter \"hodl\". Did you mean \"hold\"",
        ),
        ("[check.\"text.sfae\"]\nhold = 1\n", "video2proof.toml:1: there is no check"),
        ("[[subject]]\nof = \"op:none\"\n", "no operation with id"),
    ] {
        fs::write(d.join("a/b/video2proof.toml"), text).unwrap();
        let r = run_in(&d, &args, "");
        assert!(r.code == 2 && r.err.contains(word), "{}", r.err);
    }
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn explain_and_demo() {
    let r = run(&["explain", "text.safe"]);
    assert!(r.code == 0 && ["law ", "proof ", "limits ", "fix "].iter().all(|w| r.out.contains(w)), "{}", r.out);
    let r = run(&["explain", "--all"]);
    assert!(r.out.contains("| `cam.solid` | FAIL |"), "{}", r.out);
    let v: serde_json::Value = serde_json::from_str(&run(&["explain", "--all", "--format", "json"]).out).unwrap();
    assert!(v.as_array().unwrap().iter().any(|l| l["id"] == "text.safe" && l["params"][0]["name"] == "tol"));
    let r = run(&["demo"]);
    assert!(r.code == 0 && r.out.contains("text.safe") && r.out.contains("cam.solid"), "{}", r.out);
    let d = folder("films");
    assert_eq!(run_in(&d, &["demo", "--write", "out"], "").code, 0);
    assert_eq!(fs::read_dir(d.join("out")).unwrap().count(), 8);
    assert_eq!(run_in(&d, &["check", "out/good-3d.jsonl"], "").code, 0);
    // how loud a film should be is asked for on the command line, in the config, or not at all
    let sound = ["check", "out/bad-sound.jsonl", "--only", "sound.loud,sound.peak"];
    assert_eq!(run_in(&d, &sound, "").code, 0);
    assert_eq!(run_in(&d, &[&sound[..], &["--loudness", "ebu-r128"]].concat(), "").code, 1);
    let r = run_in(&d, &[&sound[..], &["--loudness", "ebu-r12"]].concat(), "");
    assert!(r.code == 2 && r.err.contains("Did you mean \"ebu-r128\"?"), "{}", r.err);
    assert_eq!(run_in(&d, &["demo", "--write", "out"], "").code, 2, "it does not overwrite");
    assert!(run(&["--version"]).out.starts_with("video2proof 0."));
    assert!(run(&["check", "--help"]).out.contains("exit code"));
}
