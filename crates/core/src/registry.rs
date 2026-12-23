//! The list of checks a run may use, and the search for a name that was meant.
use crate::contract::{Check, Law};

pub struct Registry {
    checks: Vec<Box<dyn Check>>,
}

impl Registry {
    /// Sorted by id. An error names the law that breaks a rule of docs/DESIGN.md, section 4.
    pub fn new(mut checks: Vec<Box<dyn Check>>) -> Result<Registry, String> {
        checks.sort_by_key(|c| c.law().id);
        for c in &checks {
            sound(c.law())?;
        }
        if let Some(w) = checks.windows(2).find(|w| w[0].law().id == w[1].law().id) {
            return Err(format!("two checks have the id {}", w[0].law().id));
        }
        Ok(Registry { checks })
    }
    pub fn checks(&self) -> &[Box<dyn Check>] {
        &self.checks
    }
    pub fn laws(&self) -> impl Iterator<Item = &'static Law> + '_ {
        self.checks.iter().map(|c| c.law())
    }
    pub fn law(&self, id: &str) -> Result<&'static Law, String> {
        self.laws().find(|l| l.id == id).ok_or_else(|| {
            let ids: Vec<&str> = self.laws().map(|l| l.id).collect();
            format!("there is no check \"{id}\"{}", did_you_mean(id, &ids))
        })
    }
    /// Keeps only these ids.
    pub fn only(mut self, ids: &[&str]) -> Result<Registry, String> {
        for id in ids {
            self.law(id)?;
        }
        self.checks.retain(|c| ids.contains(&c.law().id));
        Ok(self)
    }
}

fn sound(l: &Law) -> Result<(), String> {
    let part = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    if !matches!(l.id.split_once('.'), Some((a, b)) if part(a) && part(b)) {
        return Err(format!("the id \"{}\" is not of the form area.name in small letters", l.id));
    }
    for (name, s) in [("title", l.title), ("law", l.law), ("proof", l.proof), ("limits", l.limits), ("fix", l.fix)] {
        if s.trim().is_empty() {
            return Err(format!("{}: {name} is empty", l.id));
        }
    }
    match l.params.iter().find(|p| p.source.trim().is_empty() || !p.default.is_finite()) {
        Some(p) => Err(format!("{}: parameter {} needs a finite default and a source", l.id, p.name)),
        None => Ok(()),
    }
}

/// The known word nearest to w, when it is near enough to be what was meant.
pub fn closest<'a>(w: &str, known: &[&'a str]) -> Option<&'a str> {
    let most = (w.chars().count() / 3).max(1);
    known.iter().map(|k| (distance(w, k), *k)).filter(|d| d.0 <= most).min().map(|d| d.1)
}
pub fn did_you_mean(w: &str, known: &[&str]) -> String {
    closest(w, known).map_or(String::new(), |k| format!(". Did you mean \"{k}\"?"))
}

/// Edits to turn a into b: insert, delete, replace, or swap two neighbours.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().take(64).collect(), b.chars().take(64).collect());
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i
    }
    d[0] = (0..=b.len()).collect();
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let mut v = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]));
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
        }
    }
    d[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        assert_eq!(closest("text.saef", &["text.safe", "text.size"]), Some("text.safe"));
        assert_eq!(closest("wdth", &["width", "weight"]), Some("width"));
        assert_eq!(closest("banana", &["width", "weight"]), None);
        assert_eq!(distance("", "abc"), 3);
    }
}
