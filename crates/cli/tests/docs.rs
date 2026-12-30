//! The docs must stay true. The films of docs/FORMAT.md are read by the real reader and its appendix is the real source.
//! docs/CHECKS.md and the pages in docs/checks are written from what the program says. Every block of a page that starts
//! with "$ " is run, and what it prints must be what the page shows. VIDEO2PROOF_BLESS=1 writes all of it anew: read the
//! change before you keep it.
use film_core::{
    contract::{Law, Level, Need},
    film::{parse_line, Film},
    registry::Registry,
};
use std::{collections::BTreeSet, fs, path::Path, process::Command};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
fn read(p: &str) -> String {
    fs::read_to_string(format!("{ROOT}/{p}")).unwrap_or_else(|e| panic!("{p}: {e}")).replace("\r\n", "\n")
}
/// Compares a page with what it should hold, or writes it. Returns the complaint.
fn keep(p: &str, want: &str) -> Option<String> {
    let now = fs::read_to_string(format!("{ROOT}/{p}")).unwrap_or_default().replace("\r\n", "\n");
    if now == want {
        return None;
    }
    if std::env::var_os("VIDEO2PROOF_BLESS").is_some() {
        fs::write(format!("{ROOT}/{p}"), want).unwrap();
        return None;
    }
    let line = now
        .lines()
        .zip(want.lines())
        .position(|(a, b)| a != b)
        .unwrap_or(now.lines().count().min(want.lines().count()));
    let at = |s: &str| s.lines().nth(line).unwrap_or("(the end)").to_string();
    Some(format!("{p}:{}: not what the program says\n  page:    {}\n  program: {}", line + 1, at(&now), at(want)))
}
fn settle(wrong: Vec<String>) {
    assert!(
        wrong.is_empty(),
        "{}\nVIDEO2PROOF_BLESS=1 cargo test -p video2proof --test docs writes them",
        wrong.join("\n")
    );
}

/// The first column of the table that follows a heading.
fn fields(page: &str, heading: &str) -> BTreeSet<String> {
    let part = page.split(heading).nth(1).unwrap_or_else(|| panic!("no {heading}")).split("\n## ").next().unwrap();
    let cells = part.lines().filter(|l| l.starts_with("| `")).flat_map(|l| l.split('|').nth(1).unwrap().split(','));
    cells.map(|c| c.trim().trim_matches('`').to_string()).collect()
}
/// The fields of a struct of model.rs.
fn members(model: &str, of: &str) -> BTreeSet<String> {
    let body = model.split(&format!("pub struct {of} {{\n")).nth(1).unwrap().split("\n}").next().unwrap();
    let named =
        body.lines().filter_map(|l| l.trim().strip_prefix("pub ")).map(|l| l.split(':').next().unwrap().to_string());
    named.filter(|n| n != "ext").map(|n| if n == "bbox" { "box".to_string() } else { n }).collect()
}
#[test]
fn the_tables_of_the_format_page_name_every_field_and_no_other() {
    let (page, model) = (read("docs/FORMAT.md"), read("crates/core/src/model.rs"));
    assert_eq!(fields(&page, "\n## 3. Header"), members(&model, "Header"));
    assert_eq!(fields(&page, "\n## 4. 2D"), members(&model, "Op"));
    assert_eq!(fields(&page, "\n## 9. Sound"), members(&model, "Sound"));
}

#[test]
fn the_format_page_is_true() {
    let page = read("docs/FORMAT.md");
    let films: Vec<&str> = page.split("```json\n").skip(1).map(|b| b.split("\n```").next().unwrap()).collect();
    assert_eq!(films.len(), 5);
    for f in &films {
        for l in f.lines() {
            parse_line(l).unwrap_or_else(|e| panic!("{e}: {l}"));
        }
        // the page shows one frame of the 3D film and says so
        let whole = f
            .replace("\"fps\":24,\"duration\":1,", "\"fps\":24,\"duration\":0.04,")
            .replace("\"to\":1}", "\"to\":0.04}");
        Film::parse(&whole).unwrap_or_else(|e| panic!("{e}\n{f}"));
    }
    // the appendix is model.rs
    let (head, _) = page.rsplit_once("```rust\n").unwrap();
    let want = format!("{head}```rust\n{}\n```\n", read("crates/core/src/model.rs").trim());
    settle(keep("docs/FORMAT.md", &want).into_iter().collect());
}

// ---------- the pages of the checks ----------
const HAND: &str = "<!-- written by hand from here on -->";

fn sources() -> Vec<(String, String)> {
    let mut out = vec![];
    for k in ["2d", "3d"] {
        for f in fs::read_dir(format!("{ROOT}/crates/{k}/src")).unwrap() {
            let name = format!("crates/{k}/src/{}", f.unwrap().file_name().to_str().unwrap());
            out.push((name.clone(), read(&name)));
        }
    }
    out.sort();
    out
}
fn grade(l: &Law) -> &'static str {
    if l.grade == Level::Fail {
        "FAIL"
    } else {
        "INFO"
    }
}
fn golden(l: &Law, name: &str) -> Option<String> {
    let of = |k: &str| format!("crates/{k}/tests/golden/{}__{name}.jsonl", l.id);
    ["2d", "3d"].map(of).into_iter().find(|p| Path::new(&format!("{ROOT}/{p}")).exists())
}
fn page(l: &Law, src: &[(String, String)]) -> String {
    let flat = |n: &Need| matches!(n, Need::Ops | Need::Pixels);
    let kind = match l.needs {
        n if n.contains(&Need::Sound) => "sound",
        n if n.iter().any(flat) => "2D or pixels",
        _ => "3D",
    };
    let (code, _) = src.iter().find(|s| s.1.contains(&format!("id: \"{}\"", l.id))).expect("the source of the check");
    let needs: Vec<&str> = l.needs.iter().map(|n| n.words()).collect();
    let mut o = format!(
        "# {}\n\n{}. Grade: **{}** ({kind}). Code: [{code}](../../{code}).\n\nNeeds {}. Without that the check is SKIP, not PASS.\n\n\
         ## The law\n\n{}\n\n## Limits\n\n",
        l.id,
        l.title,
        grade(l),
        needs.join("; "),
        l.law
    );
    if l.params.is_empty() {
        o += "None of its own.\n\n";
    } else {
        o += "| name | default | unit | source |\n|---|---|---|---|\n";
        for p in l.params {
            o += &format!("| `{}` | {} | {} | {} |\n", p.name, p.default, p.unit, p.source.replace('|', "\\|"));
        }
        let p = &l.params[0];
        o += &format!(
            "\nChange one in video2proof.toml:\n\n```toml\n[check.\"{}\"]\n{} = {}\n```\n\n",
            l.id, p.name, p.default
        );
    }
    o += &format!("## Why a finding is right\n\n{}\n\n## What it does not see\n\n{}\n\n", l.proof, l.limits);
    o += &format!("## How to fix a finding\n\n{}.\n\n## Tests\n\n", {
        let (a, b) = l.fix.split_at(1);
        a.to_uppercase() + b
    });
    for (kind, what) in [
        ("good", "a film without the fault gives no finding"),
        ("bad", "a film with the fault gives it, at the right time"),
        ("prop", "random films, decided again by a second and slower method"),
    ] {
        let name = format!("{kind}_{}", l.id.replace('.', "_"));
        if let Some((f, _)) = src.iter().find(|s| s.1.contains(&format!("fn {name}()"))) {
            o += &format!("- `{name}` in `{f}`: {what}.\n");
        }
    }
    let film = golden(l, "bad").unwrap_or_else(|| panic!("{} has no golden film", l.id));
    o += &format!("- Golden film: `{film}`.\n\n## Example\n\n");
    o + &format!("```text\n$ video2proof check {film} --only {}\n```\n\n{HAND}\n", l.id)
}

#[test]
fn the_check_pages_say_what_the_program_says() {
    let all = Registry::new(film_2d::checks().into_iter().chain(film_3d::checks()).collect()).ok().unwrap();
    let (src, mut wrong) = (sources(), vec![]);
    for l in all.laws() {
        let p = format!("docs/checks/{}.md", l.id);
        let old = fs::read_to_string(format!("{ROOT}/{p}")).unwrap_or_default();
        let tail = old.split_once(HAND).map_or("", |s| s.1).trim();
        let mut want = page(l, &src);
        if !tail.is_empty() {
            want += &format!("\n{tail}\n");
        }
        wrong.extend(keep(&p, &played(&want)));
    }
    let known: Vec<String> = all.laws().map(|l| format!("{}.md", l.id)).collect();
    for f in fs::read_dir(format!("{ROOT}/docs/checks")).unwrap() {
        let f = f.unwrap().file_name().into_string().unwrap();
        if !known.contains(&f) {
            wrong.push(format!("docs/checks/{f}: no such check"));
        }
    }
    // the table of all checks
    let text = read("docs/CHECKS.md");
    let (open, shut) = ("<!-- table -->\n", "<!-- end of table -->");
    let (head, rest) = text.split_once(open).expect("the mark before the table");
    let (_, tail) = rest.split_once(shut).expect("the mark after the table");
    let mut table = String::from("| check | grade | law |\n|---|---|---|\n");
    for l in all.laws() {
        table += &format!("| [`{0}`](checks/{0}.md) | {1} | {2} |\n", l.id, grade(l), l.law.replace('|', "\\|"));
    }
    wrong.extend(keep("docs/CHECKS.md", &format!("{head}{open}{table}{shut}{tail}")));
    // pages that tell how many checks there are
    let n = all.laws().count();
    let fails = all.laws().filter(|l| l.grade == Level::Fail).count();
    for p in ["README.md", "AGENTS.md", "CHANGELOG.md", "docs/CHECKS.md"] {
        let say = format!("{n} checks");
        if !read(p).contains(&say) {
            wrong.push(format!("{p}: should say \"{say}\""));
        }
    }
    let say = format!("{fails} can report FAIL and {} report INFO", n - fails);
    if !read("docs/CHECKS.md").contains(&say) {
        wrong.push(format!("docs/CHECKS.md: should say \"{say}\""));
    }
    settle(wrong);
}

// ---------- the commands ----------
fn there(tool: &str) -> bool {
    let quiet = |c: &mut Command| c.arg("--version").output().is_ok();
    quiet(&mut Command::new(tool))
}
/// The page with the output of each command as the program gives it now. A block needs its tools; without them it stays.
#[cfg(unix)]
fn played(text: &str) -> String {
    let bin = Path::new(env!("CARGO_BIN_EXE_video2proof")).parent().unwrap().display().to_string();
    let path = format!("{bin}:{}", std::env::var("PATH").unwrap_or_default());
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, block)) = rest.split_once("```text\n$ ") {
        let (body, after) = block.split_once("```").expect("the end of a block");
        out += before;
        out += "```text\n";
        let commands: Vec<&str> =
            body.lines().enumerate().filter_map(|(i, l)| if i == 0 { Some(l) } else { l.strip_prefix("$ ") }).collect();
        if ["node", "jq"].iter().any(|t| commands.iter().any(|c| c.split_whitespace().any(|w| w == *t)) && !there(t)) {
            out += "$ ";
            out += body;
        } else {
            for c in commands {
                let o = Command::new("sh").args(["-c", c]).current_dir(ROOT).env("PATH", &path).output().unwrap();
                assert!(o.stderr.is_empty(), "$ {c}\n{}", String::from_utf8_lossy(&o.stderr));
                out += &format!("$ {c}\n{}", String::from_utf8(o.stdout).unwrap());
            }
        }
        out += "```";
        rest = after;
    }
    out + rest
}
#[cfg(not(unix))]
fn played(text: &str) -> String {
    text.into()
}

#[test]
fn the_commands_in_the_docs_print_what_the_docs_show() {
    let mut wrong = vec![];
    for p in ["README.md", "AGENTS.md", "docs/CHECKS.md", "docs/DESIGN.md", "examples/README.md", "recorders/README.md"]
    {
        let now = read(p);
        wrong.extend(keep(p, &played(&now)));
    }
    settle(wrong);
}
