//! Runs checks and enforces the grade rules, so that no single check can break them.
use crate::{
    config::{Config, Waive},
    contract::*,
    film::Film,
    model::{Intent, NodeDef, Sample, Sampling},
};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    },
};

#[derive(Debug, Serialize)]
pub struct Report {
    /// name and version of the program
    pub tool: &'static str,
    pub version: &'static str,
    /// version of this report
    pub format: u32,
    /// set by the caller; never an absolute path
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    pub verdict: Verdict,
    /// checks by verdict; waived counts findings
    pub counts: Counts,
    /// remarks on the run itself, such as a waiver that matched nothing
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    pub checks: Vec<CheckReport>,
}
#[derive(Debug, Default, Serialize)]
pub struct Counts {
    pub pass: usize,
    pub fail: usize,
    pub info: usize,
    pub unsure: usize,
    pub skip: usize,
    pub waived: usize,
}
#[derive(Debug, Serialize)]
pub struct CheckReport {
    pub id: &'static str,
    pub title: &'static str,
    pub fix: &'static str,
    pub verdict: Verdict,
    pub tested: usize,
    pub findings: Vec<Finding>,
    pub unsure: Vec<String>,
    pub skipped: Option<String>,
    /// a fault of the program, not of the film
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Report {
    /// true when the program itself went wrong
    pub fn broken(&self) -> bool {
        self.checks.iter().any(|c| c.error.is_some())
    }
}

/// The intent of cfg must be in the film already (Film::add_intent).
pub fn run(film: &Film, cfg: &Config, checks: &[Box<dyn Check>]) -> Report {
    // more than this many never helps: one check is the longest
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    let (mut out, used) = run_all(film, cfg, checks, threads);
    out.sort_by_key(|c| c.id);
    let mut n = Counts::default();
    for c in &out {
        *match c.verdict {
            Verdict::Pass => &mut n.pass,
            Verdict::Fail => &mut n.fail,
            Verdict::Info => &mut n.info,
            Verdict::Unsure => &mut n.unsure,
            Verdict::Skip => &mut n.skip,
        } += 1;
        n.waived += c.findings.iter().filter(|f| f.waived.is_some()).count();
    }
    let verdict = match &n {
        Counts { fail: 1.., .. } => Verdict::Fail,
        // one open question leaves the film open, so that a reader of this one word is not told more than is known
        Counts { unsure: 1.., .. } => Verdict::Unsure,
        Counts { pass: 0, info: 0, .. } => Verdict::Skip,
        _ => Verdict::Pass,
    };
    let mut notes = Vec::new();
    if let Some(p) = &cfg.profile {
        let [w, h] = film.header.size;
        if (w / h / p.ratio - 1.0).abs() > 0.01 {
            let (name, want) = (p.name, p.ratio);
            notes.push(format!(
                "the {name} profile is for a width over height of {want:.4}, but this film is {w} x {h}, {:.4}",
                w / h
            ));
        }
    }
    if !cfg.ignore.is_empty() && film.samples.iter().any(|s| s.pixels.as_ref().is_some_and(|p| p.tiles.is_some())) {
        let names: Vec<&str> = cfg.ignore.keys().map(String::as_str).collect();
        notes.push(format!("the checks on tiles leave out a part of the picture, by [ignore]: {}", names.join(", ")));
    }
    for (w, _) in cfg.waive.iter().zip(&used).filter(|(w, u)| !**u && out.iter().any(|c| c.id == w.check)) {
        let (id, line) = (&w.check, w.line);
        notes.push(format!("the waiver for {id} (line {line}) matched no finding. Remove it when the fault is gone"));
    }
    Report {
        tool: crate::NAME,
        version: env!("CARGO_PKG_VERSION"),
        format: 1,
        file: None,
        verdict,
        counts: n,
        notes,
        checks: out,
    }
}

/// Every check by itself, in the order of the list, and which waivers matched something. No check sees another one, so the
/// number of threads decides only how long it takes.
fn run_all(film: &Film, cfg: &Config, checks: &[Box<dyn Check>], threads: usize) -> (Vec<CheckReport>, Vec<bool>) {
    type Done = (CheckReport, Vec<bool>);
    let (next, done) = (AtomicUsize::new(0), Mutex::new(Vec::<Option<Done>>::new()));
    let slots = || done.lock().unwrap_or_else(|e| e.into_inner());
    slots().resize_with(checks.len(), || None);
    let work = || {
        while let Some((k, c)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|k| Some((k, checks.get(k)?))) {
            let mut used = vec![false; cfg.waive.len()];
            let r = check(c.as_ref(), film, cfg, &mut used);
            slots()[k] = Some((r, used));
        }
    };
    std::thread::scope(|s| {
        for _ in 1..threads.min(checks.len()) {
            // when no thread can be had, the ones there are do all of it
            if std::thread::Builder::new().stack_size(8 << 20).spawn_scoped(s, work).is_err() {
                break;
            }
        }
        work();
    });
    let mut used = vec![false; cfg.waive.len()];
    let mut out = Vec::with_capacity(checks.len());
    for (r, own) in std::mem::take(&mut *slots()).into_iter().flatten() {
        used.iter_mut().zip(own).for_each(|(u, o)| *u |= o);
        out.push(r);
    }
    (out, used)
}

fn check(c: &dyn Check, film: &Film, cfg: &Config, used: &mut [bool]) -> CheckReport {
    let law = c.law();
    let mut r = CheckReport {
        id: law.id,
        title: law.title,
        fix: law.fix,
        verdict: Verdict::Skip,
        tested: 0,
        findings: vec![],
        unsure: vec![],
        skipped: None,
        error: None,
    };
    let own = cfg.checks.get(law.id);
    if own.is_some_and(|c| c.off) {
        r.skipped = Some(format!("turned off in {}", crate::CONFIG_FILE));
        return r;
    }
    if let Some(n) = law.needs.iter().find(|n| !has(film, cfg, **n)) {
        r.skipped = Some(format!("needs {}", n.words()));
        return r;
    }
    let mut out = Out::default();
    if let Err(e) = catch_unwind(AssertUnwindSafe(|| c.run(&Cx { film, cfg }, &mut out))) {
        let m = e.downcast_ref::<String>().map(|s| s.as_str()).or(e.downcast_ref::<&str>().copied());
        broken(&mut r, m.unwrap_or("the check stopped").to_string());
        return r;
    }
    let cap = own.and_then(|c| c.level).unwrap_or(Level::Fail).min(law.grade);
    let sparse = film.header.sampling == Sampling::Sparse;
    for mut f in out.findings {
        if !(f.from.is_finite() && f.to.is_finite() && f.from <= f.to) {
            broken(&mut r, format!("a finding from {} to {}: {}", f.from, f.to, f.message));
            return r;
        }
        f.level = f.level.min(cap);
        if sparse && f.basis == Basis::Between {
            f.level = Level::Info;
        }
        // the measured value must beat the limit by more than its own error (a fact has bound 0)
        let clear = (f.measured - f.limit).abs() >= f.bound;
        if f.level == Level::Fail && !clear {
            f.level = Level::Info;
            let (m, b, u) = (&f.message, f.bound, f.unit);
            out.unsure.push(format!("{m} (too close to the limit to be sure: the error may be {b:e} {u})"));
        }
        for (w, u) in cfg.waive.iter().zip(used.iter_mut()) {
            if f.waived.is_none() && covers(w, &f, film) {
                f.waived = Some(w.reason.clone());
                *u = true;
            }
        }
        r.findings.push(f);
    }
    r.findings.sort_by(|a, b| {
        a.from.total_cmp(&b.from).then(a.to.total_cmp(&b.to)).then(a.line.cmp(&b.line)).then(a.message.cmp(&b.message))
    });
    let mut told = std::collections::BTreeSet::new();
    out.unsure.retain(|u| told.insert(u.clone()));
    r.unsure = out.unsure;
    r.tested = out.tested;
    let open = |l: Level| r.findings.iter().any(|f| f.waived.is_none() && f.level == l);
    r.verdict = if open(Level::Fail) {
        Verdict::Fail
    } else if !r.unsure.is_empty() {
        Verdict::Unsure
    } else if open(Level::Info) {
        Verdict::Info
    } else if r.tested == 0 && r.findings.is_empty() {
        r.skipped = Some(out.skipped.unwrap_or_else(|| "nothing to test".into()));
        Verdict::Skip
    } else {
        Verdict::Pass
    };
    r
}

fn broken(r: &mut CheckReport, m: String) {
    r.verdict = Verdict::Unsure;
    r.findings.clear();
    r.unsure = vec!["an error inside the program stopped this check".into()];
    r.error = Some(m);
}

/// The whole finding must lie in the time of the waiver, so that a fault that grows comes back.
fn covers(w: &Waive, f: &Finding, film: &Film) -> bool {
    let slack = 0.5 / film.header.fps; // times written by hand are rounded
    w.check == f.check
        && w.of.as_ref().is_none_or(|o| f.seen.iter().any(|s| s.id == *o))
        && w.from.is_none_or(|t| f.from >= t - slack)
        && w.to.is_none_or(|t| f.to <= t + slack)
}

fn has(film: &Film, cfg: &Config, n: Need) -> bool {
    let any = |f: &dyn Fn(&Sample) -> bool| film.samples.iter().any(f);
    let drawn = |f: &dyn Fn(&NodeDef) -> bool| {
        any(&|s| s.nodes.iter().flatten().any(|(id, _)| film.nodes.get(id).is_some_and(f)))
    };
    match n {
        Need::Ops => any(&|s| s.ops.is_some()),
        Need::Pixels => any(&|s| s.pixels.is_some()),
        Need::Camera => any(&|s| s.camera.is_some()),
        Need::Nodes => any(&|s| s.nodes.as_ref().is_some_and(|n| !n.is_empty())),
        Need::Meshes => drawn(&|d| d.mesh.is_some()),
        Need::Materials => drawn(&|d| d.material.is_some()),
        Need::Rigs => any(&|s| s.rigs.as_ref().is_some_and(|n| !n.is_empty())),
        Need::Lights => any(&|s| s.lights.is_some()),
        Need::Sound => film.sound.is_some(),
        Need::Intent => film.intent != Intent::default(),
        Need::Crop => !cfg.crop.is_empty(),
        Need::Player => !cfg.player.is_empty(),
        Need::Safe => cfg.safe_rect("text", &film.header).is_some(),
    }
}

// ---------- text ----------
/// Findings printed for one check. All of them are in the JSON.
const SHOWN: usize = 20;

/// Text from a film is data: control characters could move the cursor or recolour a terminal, and direction marks
/// could reorder a line.
pub fn plain(s: &str) -> String {
    let odd = |c: char| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    s.chars().map(|c| if odd(c) { ' ' } else { c }).collect()
}

pub fn text(r: &Report, colour: bool) -> String {
    let word = |v: &str| {
        let code = match v.trim_end() {
            "FAIL" | "ERROR" => "1;31",
            "PASS" => "1;32",
            "UNSURE" => "1;33",
            _ => "1",
        };
        if colour {
            format!("\x1b[{code}m{v}\x1b[0m")
        } else {
            v.to_string()
        }
    };
    let more = |n: usize, id: &str| {
        if n > SHOWN {
            format!("      and {} more of {id}; --format json lists all\n", n - SHOWN)
        } else {
            String::new()
        }
    };
    let mut o = String::new();
    for (level, name) in [(Level::Fail, "FAIL"), (Level::Info, "INFO")] {
        for c in &r.checks {
            let list: Vec<&Finding> = c.findings.iter().filter(|f| f.level == level && f.waived.is_none()).collect();
            for f in list.iter().take(SHOWN) {
                o += &format!("{}  {}  {:.3}-{:.3} s  line {}\n", word(name), f.check, f.from, f.to, f.line);
                o += &format!("      {}\n      fix: {}\n", plain(&f.message), c.fix);
            }
            o += &more(list.len(), c.id);
        }
    }
    for c in &r.checks {
        for u in c.unsure.iter().take(SHOWN) {
            o += &format!("{}  {}\n      {}\n", word("UNSURE"), c.id, plain(u));
        }
        o += &more(c.unsure.len(), c.id);
        if let Some(e) = &c.error {
            o += &format!("{}  {}  a fault of the program, please report it: {}\n", word("ERROR"), c.id, plain(e));
        }
    }
    for c in &r.checks {
        for f in &c.findings {
            if let Some(why) = &f.waived {
                o += &format!("waived  {}  {:.3}-{:.3} s  {}\n", c.id, f.from, f.to, plain(&f.message));
                o += &format!("      reason: {}\n", plain(why));
            }
        }
    }
    for c in &r.checks {
        if let Some(s) = &c.skipped {
            o += &format!("skip  {}: {}\n", c.id, plain(s));
        }
    }
    for n in &r.notes {
        o += &format!("note  {}\n", plain(n));
    }
    let (n, v) = (&r.counts, serde_json::to_value(r.verdict).expect("a word"));
    o += &format!("{}  {} checks: {} pass, {} fail, ", word(v.as_str().unwrap_or("")), r.checks.len(), n.pass, n.fail);
    o += &format!("{} info, {} unsure, {} skip; {} waived\n", n.info, n.unsure, n.skip, n.waived);
    if r.verdict == Verdict::Skip {
        o += "Nothing was tested, so this says nothing about the film.\n";
    }
    o
}

// ---------- for programs ----------
pub fn json(r: &Report) -> String {
    serde_json::to_string_pretty(r).expect("a report is JSON") + "\n"
}

/// SARIF 2.1.0. path: the film, relative to where the reader of the report stands.
pub fn sarif(r: &Report, checks: &[Box<dyn Check>], path: &str) -> String {
    let mut laws: Vec<&Law> = checks.iter().map(|c| c.law()).collect();
    laws.sort_by_key(|l| l.id);
    let rules: Vec<Value> = laws
        .iter()
        .map(|l| {
            json!({
                "id": l.id,
                "shortDescription": { "text": l.title },
                "fullDescription": { "text": l.law },
                "help": { "text": format!("{}\n\nWhy it holds: {}\n\nNot seen: {}", l.fix, l.proof, l.limits) },
                "defaultConfiguration": { "level": if l.grade == Level::Fail { "error" } else { "none" } },
            })
        })
        .collect();
    let file = json!({ "uri": uri(path) });
    let mut results = Vec::new();
    let mut add = |id: &str, mut v: Value| {
        v["ruleId"] = json!(id);
        if let Some(i) = laws.iter().position(|l| l.id == id) {
            v["ruleIndex"] = json!(i);
        }
        results.push(v);
    };
    for c in &r.checks {
        for f in &c.findings {
            let fail = f.level == Level::Fail;
            let place = json!({ "artifactLocation": file, "region": { "startLine": f.line.max(1) } });
            let mut v = json!({
                "level": if fail { "error" } else { "none" },
                "kind": if fail { "fail" } else { "informational" },
                "message": { "text": f.message },
                "locations": [{ "physicalLocation": place }],
                "properties": {},
            });
            // the numbers as the JSON report writes them
            let all = serde_json::to_value(f).expect("a finding is JSON");
            for k in ["from", "to", "seen", "measured", "limit", "unit", "bound", "basis"] {
                v["properties"][k] = all[k].clone();
            }
            if let Some(w) = &f.waived {
                v["suppressions"] = json!([{ "kind": "external", "status": "accepted", "justification": w }]);
            }
            add(c.id, v);
        }
        for u in &c.unsure {
            let place = json!([{ "physicalLocation": { "artifactLocation": file } }]);
            add(c.id, json!({ "level": "none", "kind": "open", "message": { "text": u }, "locations": place }));
        }
    }
    let mut call = json!({ "executionSuccessful": !r.broken() });
    if r.broken() {
        let said = |c: &CheckReport| {
            let e = c.error.as_ref()?;
            Some(json!({ "level": "error", "message": { "text": format!("{}: {e}", c.id) } }))
        };
        call["toolExecutionNotifications"] = r.checks.iter().filter_map(said).collect();
    }
    let v = json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": { "driver": { "name": r.tool, "version": r.version, "rules": rules } },
            "invocations": [call],
            "results": results,
        }],
    });
    serde_json::to_string_pretty(&v).expect("a report is JSON") + "\n"
}

fn uri(path: &str) -> String {
    let mut o = String::new();
    for b in path.replace('\\', "/").bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            o.push(b as char)
        } else {
            o += &format!("%{b:02X}")
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::{CheckConfig, Waive},
        testkit::*,
    };

    type Body = fn(&Cx, &mut Out);
    /// says whatever a test wants it to say
    struct Says(&'static Law, Body);
    impl Check for Says {
        fn law(&self) -> &'static Law {
            self.0
        }
        fn run(&self, cx: &Cx, out: &mut Out) {
            (self.1)(cx, out)
        }
    }
    const fn law(id: &'static str, grade: Level, needs: &'static [Need]) -> Law {
        Law { id, title: "t", law: "l", grade, needs, params: &[], proof: "p", limits: "n", fix: "f" }
    }
    static HARD: Law = law("a.hard", Level::Fail, &[]);
    static SOFT: Law = law("a.soft", Level::Info, &[]);
    static NEEDY: Law = law("a.needy", Level::Fail, &[Need::Camera]);
    fn find(id: &'static str) -> Finding {
        Finding {
            check: id,
            level: Level::Fail,
            from: 1.0,
            to: 2.0,
            line: 3,
            seen: vec![Seen { id: "op:x".into(), t: 1.0, bbox: Some([0.0, 0.0, 1.0, 1.0]) }],
            measured: 5.0,
            limit: 1.0,
            unit: "px",
            bound: 0.1,
            basis: Basis::Sample,
            message: "bad \x1b[31m\n".into(),
            waived: None,
        }
    }
    fn go(film: &Film, cfg: &Config, l: &'static Law, f: Body) -> CheckReport {
        run(film, cfg, &[Box::new(Says(l, f))]).checks.pop().unwrap()
    }
    fn film(sparse: bool) -> Film {
        if sparse {
            Make::sparse([10.0, 10.0], 10.0, 3.0).sample(at(0.0)).build()
        } else {
            Make::frames([10.0, 10.0], 10.0, 3.0, |_, t| at(t)).build()
        }
    }

    #[test]
    fn grades_cannot_be_broken() {
        let (f, s, cfg) = (film(false), film(true), Config::default());
        let fail: Body = |_, o| o.push(find("a.hard"));
        let soft: Body = |_, o| o.push(find("a.soft"));
        let between: Body = |_, o| o.push(Finding { basis: Basis::Between, ..find("a.hard") });
        assert_eq!(go(&f, &cfg, &HARD, fail).verdict, Verdict::Fail);
        assert_eq!(go(&s, &cfg, &HARD, fail).verdict, Verdict::Fail);
        assert_eq!(go(&f, &cfg, &SOFT, soft).verdict, Verdict::Info);
        assert_eq!(go(&f, &cfg, &HARD, between).verdict, Verdict::Fail);
        assert_eq!(go(&s, &cfg, &HARD, between).verdict, Verdict::Info);
        let near: Body = |_, o| o.push(Finding { measured: 1.05, ..find("a.hard") });
        let nan: Body = |_, o| o.push(Finding { measured: f64::NAN, ..find("a.hard") });
        assert_eq!(go(&f, &cfg, &HARD, near).verdict, Verdict::Unsure, "inside its error bound");
        assert_eq!(go(&f, &cfg, &HARD, nan).verdict, Verdict::Unsure);
        let with = |id: &str, level, off| Config {
            checks: [(id.into(), CheckConfig { level, off, ..Default::default() })].into(),
            ..Default::default()
        };
        assert_eq!(go(&f, &with("a.hard", Some(Level::Info), false), &HARD, fail).verdict, Verdict::Info);
        assert_eq!(go(&f, &with("a.hard", None, true), &HARD, fail).verdict, Verdict::Skip);
        let up = with("a.soft", Some(Level::Fail), false);
        assert_eq!(go(&f, &up, &SOFT, soft).verdict, Verdict::Info, "a config cannot raise a grade");
    }

    #[test]
    fn any_number_of_threads_says_the_same() {
        static LAWS: [Law; 9] = [
            law("t.0", Level::Fail, &[]),
            law("t.1", Level::Fail, &[]),
            law("t.2", Level::Fail, &[]),
            law("t.3", Level::Fail, &[]),
            law("t.4", Level::Fail, &[]),
            law("t.5", Level::Fail, &[]),
            law("t.6", Level::Fail, &[]),
            law("t.7", Level::Fail, &[Need::Camera]),
            law("t.8", Level::Fail, &[]),
        ];
        // some take long, some find something, one stops halfway
        let quick: Body = |_, o| (0..3).for_each(|_| o.tested());
        let slow: Body = |_, o| {
            let sum = (0..200_000u64).fold(7u64, |a, k| a.wrapping_mul(6364136223846793005).wrapping_add(k));
            o.push(Finding { message: format!("sum {sum}"), ..find("t.3") })
        };
        let stops: Body = |_, _| panic!("stopped");
        let bodies = [quick, stops, quick, slow, quick, slow, quick, quick, slow];
        let checks: Vec<Box<dyn Check>> =
            LAWS.iter().zip(bodies).map(|(l, b)| Box::new(Says(l, b)) as Box<dyn Check>).collect();
        let waive = |check: &str, line| Waive {
            check: check.into(),
            of: None,
            from: None,
            to: None,
            reason: "known".into(),
            line,
        };
        let cfg = Config { waive: vec![waive("t.3", 1), waive("t.8", 2), waive("t.0", 3)], ..Default::default() };
        let say = |threads| {
            let (r, used) = run_all(&film(false), &cfg, &checks, threads);
            (serde_json::to_string(&r).unwrap(), used)
        };
        let one = say(1);
        assert!(
            one.0.contains("stopped") && one.0.matches("sum ").count() == 3 && one.1 == [true, false, false],
            "{one:?}"
        );
        for round in 0..20 {
            for threads in [0, 2, 3, 8, 40] {
                assert_eq!(say(threads), one, "round {round}, {threads} threads");
            }
        }
    }

    #[test]
    fn nothing_tested_is_never_a_pass() {
        let (f, cfg) = (film(false), Config::default());
        let r = go(&f, &cfg, &HARD, |_, _| {});
        assert_eq!((r.verdict, r.skipped.as_deref()), (Verdict::Skip, Some("nothing to test")));
        assert_eq!(go(&f, &cfg, &NEEDY, |_, _| panic!("must not run")).skipped.as_deref(), Some("needs a camera"));
        assert_eq!(go(&f, &cfg, &HARD, |_, o| o.tested()).verdict, Verdict::Pass);
        let twice: Body = |_, o| {
            o.tested();
            o.unsure("x");
            o.unsure("x")
        };
        let r = go(&f, &cfg, &HARD, twice);
        assert_eq!((r.verdict, r.unsure.len()), (Verdict::Unsure, 1));
        let all = run(&f, &cfg, &[Box::new(Says(&HARD, |_, _| {}))]);
        assert_eq!(all.verdict, Verdict::Skip);
        // one open question among passes leaves the film open; a FAIL is a FAIL all the same
        let fine: Body = |_, o| o.tested();
        let film_verdict = |list: Vec<(&'static Law, Body)>| {
            let c: Vec<Box<dyn Check>> = list.into_iter().map(|(l, b)| Box::new(Says(l, b)) as _).collect();
            run(&f, &cfg, &c).verdict
        };
        assert_eq!(film_verdict(vec![(&HARD, twice), (&SOFT, fine)]), Verdict::Unsure);
        assert_eq!(film_verdict(vec![(&HARD, fine), (&SOFT, fine)]), Verdict::Pass);
        assert_eq!(film_verdict(vec![(&HARD, |_, o| o.push(find("a.hard"))), (&SOFT, twice)]), Verdict::Fail);
        assert!(text(&all, false).contains("Nothing was tested"));
    }

    #[test]
    fn a_waiver_hides_nothing() {
        let f = film(false);
        let with = |of: Option<&str>, from, to| {
            let of = of.map(|s| s.to_string());
            let w = Waive { check: "a.hard".into(), of, from, to, reason: "on purpose".into(), line: 7 };
            Config { waive: vec![w], ..Default::default() }
        };
        let go = |c: &Config| run(&f, c, &[Box::new(Says(&HARD, |_, o| o.push(find("a.hard"))))]);
        let r = go(&with(Some("op:x"), Some(1.0), Some(2.0)));
        assert_eq!((r.verdict, r.counts.waived), (Verdict::Pass, 1));
        assert!(text(&r, false).contains("reason: on purpose"));
        assert!(sarif(&r, &[], "a").contains("suppressions"));
        for c in [with(Some("op:y"), None, None), with(None, Some(1.5), None), with(None, None, Some(1.5))] {
            let r = go(&c);
            assert_eq!(r.verdict, Verdict::Fail);
            assert!(r.notes[0].contains("line 7"));
        }
    }

    #[test]
    fn a_crash_is_our_fault() {
        let checks: [Box<dyn Check>; 2] =
            [Box::new(Says(&HARD, |_, _| panic!("oh {}", 1))), Box::new(Says(&SOFT, |_, o| o.tested()))];
        let r = run(&film(false), &Config::default(), &checks);
        assert!(r.broken());
        assert_eq!(r.checks[0].error.as_deref(), Some("oh 1"));
        assert_eq!(r.checks[1].verdict, Verdict::Pass, "the others still run");
        assert!(text(&r, false).contains("fault of the program"));
        assert!(sarif(&r, &[], "a").contains("\"executionSuccessful\": false"));
    }

    #[test]
    fn numbers_are_written_as_far_as_they_are_known() {
        let odd: Body = |_, o| {
            let seen = vec![Seen { id: "s".into(), t: 9.575000000000001, bbox: None }];
            let (from, to) = (9.575000000000001, 9.58 + 1e-15);
            o.push(Finding {
                from,
                to,
                seen,
                measured: 0.1 + 0.2,
                limit: 1.0 / 3.0,
                bound: 2.4000000000000003e-8,
                ..find("a.hard")
            });
            o.push(Finding {
                from: 1e-9,
                to: 700.0 / 30.0,
                measured: -1234567.891,
                limit: 1e150,
                bound: 0.0,
                ..find("a.hard")
            });
        };
        let checks: Vec<Box<dyn Check>> = vec![Box::new(Says(&HARD, odd))];
        let r = run(&film(false), &Config::default(), &checks);
        let v: Value = serde_json::from_str(&json(&r)).unwrap();
        let f = &v["checks"][0]["findings"];
        assert_eq!((&f[1]["from"], &f[1]["to"], &f[1]["seen"][0]["t"]), (&json!(9.575), &json!(9.58), &json!(9.575)));
        assert_eq!(
            (&f[1]["measured"], &f[1]["limit"], &f[1]["bound"]),
            (&json!(0.3), &json!(0.333333333), &json!(2.4e-8))
        );
        assert_eq!((&f[0]["from"], &f[0]["to"]), (&json!(0.0), &json!(23.333333)));
        assert_eq!((&f[0]["measured"], &f[0]["limit"]), (&json!(-1234567.89), &json!(1e150)));
        let s: Value = serde_json::from_str(&sarif(&r, &checks, "a")).unwrap();
        let p = &s["runs"][0]["results"][1]["properties"];
        assert_eq!((&p["from"], &p["measured"], &p["unit"]), (&json!(9.575), &json!(0.3), &json!("px")));
    }

    #[test]
    fn reports_are_stable_and_clean() {
        let two: Body = |_, o| {
            o.push(Finding { from: 2.0, ..find("a.hard") });
            o.push(find("a.hard"))
        };
        let checks: Vec<Box<dyn Check>> =
            vec![Box::new(Says(&SOFT, |_, o| o.unsure("who knows"))), Box::new(Says(&HARD, two))];
        let go = || run(&film(false), &Config::default(), &checks);
        let a = go();
        assert_eq!(json(&a), json(&go()));
        assert_eq!(a.checks[0].id, "a.hard");
        assert_eq!(a.checks[0].findings[0].from, 1.0);
        assert!(!text(&a, false).contains('\x1b'), "a film must not colour the terminal");
        assert!(text(&a, true).contains("\x1b[1;31mFAIL"));
        let s: Value = serde_json::from_str(&sarif(&a, &checks, "my films/a#1.jsonl")).unwrap();
        let (rules, results) = (&s["runs"][0]["tool"]["driver"]["rules"], s["runs"][0]["results"].as_array().unwrap());
        assert_eq!(rules.as_array().unwrap().len(), 2);
        let kinds: Vec<&str> = results.iter().map(|r| r["kind"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["fail", "fail", "open"]);
        for r in results {
            assert_eq!(rules[r["ruleIndex"].as_u64().unwrap() as usize]["id"], r["ruleId"]);
            assert!(r["kind"] == "fail" || r["level"] == "none", "SARIF: only a fail has a level");
        }
        let place = &results[0]["locations"][0]["physicalLocation"]["artifactLocation"];
        assert_eq!(place["uri"], "my%20films/a%231.jsonl");
    }
}
