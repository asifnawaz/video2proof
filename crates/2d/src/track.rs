//! Follows one operation from sample to sample, by the partner rule of docs/DESIGN.md, section 3.
use crate::{
    geom::{alpha_range, holds, region},
    shape::covers,
};
use film_core::{
    film::Film,
    model::{Op, OpKind, Paint, Rect},
};

/// One operation over neighbouring samples with no cut between them.
#[derive(Debug, Clone)]
pub struct Track {
    /// "op:ID", or for a text without an id "text:STRING", or its kind
    pub name: String,
    pub steps: Vec<Step>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub sample: usize,
    /// index in ops of that sample
    pub op: usize,
}
impl Step {
    pub fn get<'a>(&self, film: &'a Film) -> &'a Op {
        &film.samples[self.sample].ops.as_ref().expect("a step has ops")[self.op]
    }
}

pub fn name(o: &Op) -> String {
    match (&o.id, &o.text) {
        (Some(id), _) => format!("op:{id}"),
        (None, Some(t)) => format!("text:{}", t.string),
        _ => match o.kind {
            OpKind::Fill => "fill",
            OpKind::Stroke => "stroke",
            OpKind::Text => "text",
            OpKind::Image => "image",
        }
        .into(),
    }
}

/// The name without a copy of its letters: two are equal when the names are.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tag<'a> {
    Id(&'a str),
    Text(&'a str),
    Kind(u8),
}
fn tag(o: &Op) -> Tag<'_> {
    match (&o.id, &o.text) {
        (Some(id), _) => Tag::Id(id),
        (None, Some(t)) => Tag::Text(&t.string),
        _ => Tag::Kind(o.kind as u8),
    }
}

/// All tracks of the operations that keep accepts, in order of their first sample.
pub fn tracks(film: &Film, keep: impl Fn(&Op) -> bool) -> Vec<Track> {
    let mut out: Vec<Track> = Vec::new();
    // a partner: its name, its kind and its number among those of that name; and its track, as of the sample before
    let mut live: Vec<((Tag, u8, usize), usize)> = Vec::new();
    let mut names: Vec<(Tag, usize)> = Vec::new();
    for (i, s) in film.samples.iter().enumerate() {
        if i > 0 && film.cut_after(i - 1) {
            live.clear();
        }
        let ops = s.ops.as_deref().unwrap_or(&[]);
        // the number counts every operation of a name, kept or not; the names of which none is kept do not matter
        let kept: Vec<bool> = ops.iter().map(&keep).collect();
        names.clear();
        names.extend(ops.iter().zip(&kept).filter(|x| *x.1).map(|(o, _)| (tag(o), 0)));
        names.sort_unstable();
        names.dedup();
        let mut now = Vec::new();
        for (k, (o, kept)) in ops.iter().zip(kept).enumerate() {
            let n = tag(o);
            let Ok(at) = names.binary_search_by(|x| x.0.cmp(&n)) else { continue };
            let nth = names[at].1;
            names[at].1 += 1;
            if !kept {
                continue;
            }
            let key = (n, o.kind as u8, nth);
            let step = Step { sample: i, op: k };
            let t = match live.binary_search_by(|x| x.0.cmp(&key)) {
                Ok(at) => {
                    let t = live[at].1;
                    out[t].steps.push(step);
                    t
                }
                Err(_) => {
                    out.push(Track { name: name(o), steps: vec![step] });
                    out.len() - 1
                }
            };
            now.push((key, t));
        }
        now.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        live = now;
    }
    out
}

/// Largest alpha the operation can show, paint included. An unknown paint counts as fully opaque.
pub fn alpha(o: &Op) -> f64 {
    let paint = match &o.paint {
        None => 1.0,
        Some(Paint::Solid(c)) => c[3],
        Some(Paint::Linear { stops, .. }) => stops.iter().map(|s| s.1[3]).fold(0.0, f64::max),
        Some(Paint::Range { range }) => range[0][3].max(range[1][3]),
    };
    o.alpha * paint
}

/// How sure it is that later operations paint over all of a rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cover {
    No,
    Maybe,
    Yes,
}

/// Is r, a part of operation op, wholly under one later operation?
pub fn covered(ops: &[Op], op: usize, r: Rect) -> Cover {
    let of = |o: &Op| {
        let kind = cover_kind(o);
        if kind == Cover::No || !region(o).is_some_and(|b| holds(b, r)) {
            return Cover::No;
        }
        match covers(o, r) {
            Some(true) => kind,
            Some(false) => Cover::No,
            None => Cover::Maybe,
        }
    };
    ops[op + 1..].iter().map(of).max().unwrap_or(Cover::No)
}

/// How sure it is that nothing shows through the operation where its shape is. What its shape covers is in shape.rs.
pub fn cover_kind(o: &Op) -> Cover {
    if !matches!(o.kind, OpKind::Fill | OpKind::Image) || alpha(o) < 0.999 {
        return Cover::No;
    }
    let plain = o.blend.as_deref().is_none_or(|b| b == "normal") && !o.inexact;
    if plain && alpha_range(o).0 >= 0.999 {
        Cover::Yes
    } else {
        Cover::Maybe
    }
}
