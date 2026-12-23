//! Command line words: --name value, --name=value, switches, and plain words.
use film_core::registry::did_you_mean;
use std::collections::BTreeMap;

pub struct Args {
    words: Vec<String>,
    values: BTreeMap<String, String>,
    switches: Vec<String>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
    Sarif,
}

impl Args {
    pub fn read(args: Vec<String>, values: &[&str], switches: &[&str]) -> Result<Args, String> {
        let mut a = Args { words: vec![], values: BTreeMap::new(), switches: vec![] };
        let (mut it, mut plain) = (args.into_iter(), false);
        while let Some(w) = it.next() {
            if plain || w == "-" || !w.starts_with('-') {
                a.words.push(w);
                continue;
            }
            if w == "--" {
                plain = true;
                continue;
            }
            let (name, value) = match w.split_once('=') {
                Some((n, v)) => (n.to_string(), Some(v.to_string())),
                None => (w.clone(), None),
            };
            let name = if name == "-o" { "output" } else { name.strip_prefix("--").unwrap_or(&name) }.to_string();
            if switches.contains(&name.as_str()) {
                if value.is_some() {
                    return Err(format!("--{name} takes no value"));
                }
                a.switches.push(name);
            } else if values.contains(&name.as_str()) {
                let v = value.or_else(|| it.next()).ok_or(format!("--{name} needs a value"))?;
                if a.values.insert(name.clone(), v).is_some() {
                    return Err(format!("--{name} is given twice"));
                }
            } else {
                let known: Vec<&str> = values.iter().chain(switches).copied().collect();
                return Err(format!(
                    "there is no option {w} here{}. {} --help lists all",
                    did_you_mean(&name, &known),
                    film_core::NAME
                ));
            }
        }
        Ok(a)
    }
    pub fn get(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(|s| s.as_str())
    }
    pub fn has(&self, name: &str) -> bool {
        self.switches.iter().any(|s| s == name)
    }
    pub fn words(&self) -> &[String] {
        &self.words
    }
    pub fn one(&self, what: &str) -> Result<&str, String> {
        match self.words.as_slice() {
            [w] => Ok(w),
            [] => Err(format!("name {what}")),
            [_, x, ..] => Err(format!("one at a time: \"{x}\" is one too many")),
        }
    }
    pub fn number(&self, name: &str, above0: bool) -> Result<Option<f64>, String> {
        let Some(s) = self.get(name) else { return Ok(None) };
        match s.parse::<f64>() {
            Ok(x) if x.is_finite() && x >= 0.0 && (x > 0.0 || !above0) => Ok(Some(x)),
            _ => Err(format!("--{name} {s} is not a number {} 0", if above0 { "above" } else { "of at least" })),
        }
    }
    pub fn format(&self) -> Result<Format, String> {
        match self.get("format") {
            None | Some("text") => Ok(Format::Text),
            Some("json") => Ok(Format::Json),
            Some("sarif") => Ok(Format::Sarif),
            Some(f) => Err(format!("there is no format {f}. Known: text, json, sarif")),
        }
    }
}
