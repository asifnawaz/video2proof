//! The command line. See docs/DESIGN.md, section 7.
mod args;
mod demo;
mod explain;

use args::{Args, Format};
use film_core::{
    config::{Config, Loudness, Profile},
    film::{write_lines, Film},
    model::Line,
    registry::{did_you_mean, Registry},
    report,
};
use film_core::{name, CONFIG_FILE, NAME};
use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, IsTerminal, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

/// {me} is the name of the program; a tab goes to the second column.
const HELP: &str = "{me} checks videos made by code. It reads a film (docs/FORMAT.md) and proves faults with seconds and boxes.

{me} check FILE	a film, or - for stdin; .glb .gltf .mp4 .mov .webm .mkv are recorded first
  --animation NAME	of a .glb or .gltf: play this one only. All play together by default
  --profile NAME	vertical, square or wide: the safe zone for text
  --loudness NAME	ebu-r128, aes-td1008, apple-podcasts or spotify: how loud it should be
  --config PATH	default: {me}.toml beside the film or above it, up to the folder with .git
  --only ID[,ID]	run these checks only
  --format text|json|sarif	default text
  --output PATH	write the report there
  --strict	UNSURE also gives exit code 1
{me} explain ID	law, limits and their source, proof, blind spots, how to fix
{me} explain --all	every check in one table; --format json for tools
{me} record FILE -o OUT.jsonl [--fps N] [--from S] [--to S] [--size WxH] [--camera NAME] [--animation NAME]
{me} demo [2d|3d|sound|person]	check a built-in film with known faults; --write DIR saves the films
{me} --version | --help

exit code: 0 no FAIL, 1 a FAIL (or UNSURE with --strict), 2 wrong use or a file that cannot be read, 3 an error inside {me}
";

/// The end of a run that did not get to a verdict: exit code 2 and what to do about it.
type Stop = String;

pub fn registry() -> Result<Registry, Stop> {
    Registry::new(film_2d::checks().into_iter().chain(film_3d::checks()).collect())
}

fn main() -> ExitCode {
    let args: Vec<String> = match std::env::args_os().skip(1).map(|a| a.into_string()).collect() {
        Ok(a) => a,
        Err(a) => return fail(&format!("{} is not Unicode text", a.to_string_lossy())),
    };
    match std::panic::catch_unwind(|| run(args)) {
        Ok(Ok(code)) => ExitCode::from(code),
        Ok(Err(m)) => fail(&m),
        Err(_) => {
            eprintln!("{NAME}: an error inside the program. Please report it with the film that caused it");
            ExitCode::from(3)
        }
    }
}

fn help() -> Result<u8, Stop> {
    let line = |l: &str| l.split_once('\t').map_or(l.to_string(), |(a, b)| format!("{a:<30}{b}"));
    say(&HELP.replace("{me}", NAME).lines().map(|l| line(l) + "\n").collect::<String>())
}

fn fail(m: &str) -> ExitCode {
    eprintln!("{NAME}: {}", report::plain(m));
    ExitCode::from(2)
}

fn run(args: Vec<String>) -> Result<u8, Stop> {
    let mut it = args.into_iter();
    let command = it.next().unwrap_or_default();
    let rest: Vec<String> = it.collect();
    if rest.iter().any(|a| a == "--help" || a == "-h") {
        return help();
    }
    match command.as_str() {
        "check" => check(Args::read(
            rest,
            &["profile", "loudness", "config", "only", "format", "output", "animation"],
            &["strict"],
        )?),
        "explain" => explain::run(Args::read(rest, &["format"], &["all"])?),
        "record" => record(Args::read(rest, &["output", "fps", "from", "to", "size", "camera", "animation"], &[])?),
        "demo" => demo::run(Args::read(rest, &["write"], &[])?),
        "--version" | "-V" => say(concat!(name!(), " ", env!("CARGO_PKG_VERSION"), "\n")),
        "--help" | "-h" | "help" => help(),
        "" => Err(format!("say what to do, such as {NAME} check film.jsonl. {NAME} --help lists all")),
        c if Path::new(c).exists() => Err(format!("to check a film, write: {NAME} check {c}")),
        c => {
            let hint = did_you_mean(c, &["check", "explain", "record", "demo"]);
            Err(format!("there is no command {c}{hint}. {NAME} --help lists all"))
        }
    }
}

/// To stdout. A reader that stopped listening, such as head, is no error.
pub fn say(s: &str) -> Result<u8, Stop> {
    let mut o = io::stdout().lock();
    match o.write_all(s.as_bytes()).and_then(|_| o.flush()) {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => Err(format!("cannot write to stdout: {e}")),
        _ => Ok(0),
    }
}

fn check(a: Args) -> Result<u8, Stop> {
    let format = a.format()?;
    let path = a.one(concat!("the film: ", name!(), " check film.jsonl"))?;
    let all = registry()?;
    let (cfg_path, mut cfg) = config(a.get("config"), path)?;
    if let Some(p) = &cfg_path {
        cfg.validate(&all).map_err(|(n, m)| format!("{}:{n}: {m}", p.display()))?;
        if format == Format::Text {
            eprintln!("{NAME}: using {}", p.display());
        }
    }
    if let Some(p) = a.get("profile") {
        cfg.profile = Some(Profile::named(p)?);
    }
    if let Some(l) = a.get("loudness") {
        cfg.loudness = Some(Loudness::named(l)?);
    }
    let all = match a.get("only") {
        Some(ids) => all.only(&ids.split(',').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>())?,
        None => all,
    };
    if all.checks().is_empty() {
        return Err("--only names no check".into());
    }
    if let Some(o) = a.get("output") {
        if [Some(Path::new(path)), cfg_path.as_deref()].iter().flatten().any(|p| same(Path::new(o), p)) {
            return Err(format!("--output {o} would overwrite an input"));
        }
    }
    let mut film = film(path, animation(&a, path)?)?;
    film.add_intent(&cfg.intent)
        .map_err(|m| format!("{}: {m}", cfg_path.as_ref().map_or("config".into(), |p| p.display().to_string())))?;
    let mut r = report::run(&film, &cfg, all.checks());
    r.notes.extend(recorder_notes(&film));
    let shown = display(path);
    r.file = Some(shown.clone());
    let colour = a.get("output").is_none()
        && io::stdout().is_terminal()
        && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty());
    let text = match format {
        Format::Text => report::text(&r, colour),
        Format::Json => report::json(&r),
        Format::Sarif => report::sarif(&r, all.checks(), &shown),
    };
    match a.get("output") {
        Some(o) => fs::write(o, text).map_err(|e| format!("cannot write {o}: {e}"))?,
        None => {
            say(&text)?;
        }
    }
    Ok(if r.broken() {
        3
    } else if r.counts.fail > 0 || (a.has("strict") && r.counts.unsure > 0) {
        1
    } else {
        0
    })
}

/// What our own recorders say they could not write down. It changes no verdict.
fn recorder_notes(film: &Film) -> Vec<String> {
    let ours = film.header.recorder.as_deref().is_some_and(|r| r.starts_with(NAME));
    let list = film.header.ext.as_ref().and_then(|e| e.get("recorder_notes")).and_then(|n| n.as_array());
    let said = list.into_iter().flatten().filter_map(|n| n.as_str());
    said.filter(|_| ours).take(20).map(|n| format!("the recorder: {n}")).collect()
}

fn same(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

/// The film as a reader of the report finds it: relative to this folder, or its bare name.
fn display(path: &str) -> String {
    let p = Path::new(path);
    if path == "-" {
        return "stdin".into();
    }
    if p.is_relative() {
        return path.to_string();
    }
    let here = std::env::current_dir().unwrap_or_default();
    match p.strip_prefix(&here) {
        Ok(r) => r.display().to_string(),
        Err(_) => p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()),
    }
}

/// The animation that is asked for; only a scene has some.
fn animation(a: &Args, path: &str) -> Result<Option<String>, Stop> {
    let scene =
        Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case("glb") || e.eq_ignore_ascii_case("gltf"));
    match a.get("animation") {
        Some(_) if !scene => Err(format!("--animation is for .glb and .gltf, and {path} is neither")),
        n => Ok(n.map(String::from)),
    }
}

fn film(path: &str, animation: Option<String>) -> Result<Film, Stop> {
    let shown = display(path);
    if path == "-" {
        return Film::read(io::stdin().lock()).map_err(|e| format!("{shown}:{}: {}", e.line, e.message));
    }
    let p = Path::new(path);
    if is_media(p) {
        let o = film_record::Options { animation, ..Default::default() };
        let lines = film_record::record(p, &o).map_err(|m| format!("{shown}: {m}"))?;
        return Film::from_lines(lines).map_err(|e| {
            format!(
                "{shown}: the recording broke a rule of the format at line {}: {}. This is a fault of the recorder",
                e.line, e.message
            )
        });
    }
    let f = File::open(p).map_err(|e| format!("cannot open {path}: {e}"))?;
    if f.metadata().is_ok_and(|m| m.is_dir()) {
        return Err(format!("{path} is a folder. Name one film"));
    }
    Film::read(BufReader::with_capacity(1 << 20, f)).map_err(|e| format!("{shown}:{}: {}", e.line, e.message))
}

fn is_media(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| film_record::KINDS.contains(&e.to_lowercase().as_str()))
}

fn config(named: Option<&str>, film: &str) -> Result<(Option<PathBuf>, Config), Stop> {
    let path = match named {
        Some(p) => Some(PathBuf::from(p)),
        None if film == "-" => None,
        None => find_config(Path::new(film)),
    };
    let Some(p) = path else { return Ok((None, Config::default())) };
    let text = fs::read_to_string(&p).map_err(|e| format!("cannot read {}: {e}", p.display()))?;
    let cfg = Config::parse(&text).map_err(|(n, m)| format!("{}:{n}: {m}", p.display()))?;
    Ok((Some(p), cfg))
}

/// Beside the film; when a folder above it holds .git, also in the folders up to that one.
fn find_config(film: &Path) -> Option<PathBuf> {
    let full = film.canonicalize().ok()?;
    let folders: Vec<&Path> = full.ancestors().skip(1).collect();
    let end = folders.iter().position(|f| f.join(".git").exists()).unwrap_or(0);
    folders[..=end].iter().map(|f| f.join(CONFIG_FILE)).find(|p| p.is_file())
}

fn record(a: Args) -> Result<u8, Stop> {
    let path = a.one(concat!("the file to record: ", name!(), " record scene.glb -o film.jsonl"))?;
    let out = a.get("output").ok_or("record needs -o OUT.jsonl")?;
    if !is_media(Path::new(path)) {
        return Err(format!(
            "{path}: record takes {}. A page or a script has its own recorder; see recorders/",
            film_record::KINDS.join(", ")
        ));
    }
    if same(Path::new(path), Path::new(out)) {
        return Err(format!("-o {out} would overwrite the input"));
    }
    let size = a.get("size").map(|s| {
        let two = s
            .split_once(['x', 'X'])
            .and_then(|(w, h)| Some([w.trim().parse::<u32>().ok()?, h.trim().parse::<u32>().ok()?]));
        two.filter(|[w, h]| *w > 0 && *h > 0)
            .map(|s| s.map(f64::from))
            .ok_or(format!("--size {s} is not WxH, such as 1080x1920"))
    });
    let o = film_record::Options {
        fps: a.number("fps", true)?,
        from: a.number("from", false)?,
        to: a.number("to", false)?,
        size: size.transpose()?,
        camera: a.get("camera").map(String::from),
        animation: animation(&a, path)?,
    };
    let lines = film_record::record(Path::new(path), &o)?;
    let err = |e: io::Error| format!("cannot write {out}: {e}");
    let samples = lines.iter().filter(|l| matches!(l, Line::Sample(_))).count();
    if out == "-" {
        let mut w = BufWriter::new(io::stdout().lock());
        write_lines(&mut w, &lines).and_then(|_| w.flush()).map_err(err)?;
    } else {
        // a film that broke off halfway must not look finished
        let part = PathBuf::from(format!("{out}.part"));
        let mut w = BufWriter::new(File::create(&part).map_err(err)?);
        write_lines(&mut w, &lines).and_then(|_| w.flush()).map_err(err)?;
        drop(w);
        fs::rename(&part, out).map_err(err)?;
    }
    eprintln!("{NAME}: {samples} samples written to {out}");
    Ok(0)
}
