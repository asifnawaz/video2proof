//! The command explain: what a check claims, and why it may.
use crate::{
    args::{Args, Format},
    registry, say,
};
use film_core::contract::{Law, Level};

pub fn run(a: Args) -> Result<u8, String> {
    let (all, format) = (registry()?, a.format()?);
    if format == Format::Sarif {
        return Err("explain knows the formats text and json".into());
    }
    let json = |v: &dyn Fn() -> serde_json::Result<String>| say(&(v().map_err(|e| e.to_string())? + "\n"));
    if a.has("all") {
        if !a.words().is_empty() {
            return Err("give an id or --all, not both".into());
        }
        let laws: Vec<&Law> = all.laws().collect();
        return match format {
            Format::Json => json(&|| serde_json::to_string_pretty(&laws)),
            _ => say(&table(&laws)),
        };
    }
    let law = all.law(a.one("a check, such as text.safe, or --all")?)?;
    match format {
        Format::Json => json(&|| serde_json::to_string_pretty(law)),
        _ => say(&page(law)),
    }
}

fn grade(l: &Law) -> &'static str {
    match l.grade {
        Level::Fail => "FAIL",
        Level::Info => "INFO",
    }
}

fn page(l: &Law) -> String {
    let mut o = format!("{}  {}  (can report {})\n\n", l.id, l.title, grade(l));
    o += &format!("law     {}\n", l.law);
    for p in l.params {
        o += &format!("limit   {} = {} {}  {}\n", p.name, p.default, p.unit, p.source);
    }
    let needs: Vec<&str> = l.needs.iter().map(|n| n.words()).collect();
    if !needs.is_empty() {
        o += &format!("needs   {}\n", needs.join("; "));
    }
    o += &format!("proof   {}\nlimits  {}\nfix     {}\n", l.proof, l.limits, l.fix);
    if let Some(p) = l.params.first() {
        o += &format!(
            "\nTo change a limit, write in {}:\n[check.\"{}\"]\n{} = {}\n",
            film_core::CONFIG_FILE,
            l.id,
            p.name,
            p.default
        );
    }
    o
}

/// A Markdown table, so that docs/CHECKS.md can be made from it.
fn table(laws: &[&Law]) -> String {
    let cell = |s: &str| s.replace('|', "\\|");
    let mut o = String::from("| check | grade | law | limits |\n|---|---|---|---|\n");
    for l in laws {
        let p: Vec<String> =
            l.params.iter().map(|p| format!("`{}` {} {}: {}", p.name, p.default, p.unit, cell(p.source))).collect();
        let p = if p.is_empty() { "none".into() } else { p.join("; ") };
        o += &format!("| `{}` | {} | {} | {p} |\n", l.id, grade(l), cell(l.law));
    }
    o
}
