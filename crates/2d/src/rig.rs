//! For the property tests of this crate only: random keyed motion, the film it makes, and the slow way to decide a law
//! (look at the picture every 1/8 ms) with the two properties every check has (scale, shift in time).
use film_core::{config::Config, contract::Check, film::Film, model::*, report::CheckReport, solve::merge, testkit::*};

pub const FPS: f64 = 30.0;
pub const DURATION: f64 = 1.6;
pub const STEPS: usize = 12800;

/// Keyed numbers for several actors on shared times.
pub struct Anim {
    pub sparse: bool,
    pub times: Vec<f64>,
    /// actor, key, number
    pub keys: Vec<Vec<Vec<f64>>>,
}
impl Anim {
    pub fn random(r: &mut Rng, sparse: bool, actors: usize, mk: &mut dyn FnMut(&mut Rng, usize) -> Vec<f64>) -> Anim {
        let mut times = vec![0.0];
        while times[times.len() - 1] < 1.0 {
            times.push(times[times.len() - 1] + r.range(0.1, 0.5));
        }
        times.push(DURATION);
        let keys = (0..actors).map(|a| times.iter().map(|_| mk(r, a)).collect()).collect();
        Anim { sparse, times, keys }
    }
    /// straight lines between the keys
    pub fn look(&self, actor: usize, t: f64) -> Vec<f64> {
        let k = (self.times.iter().rposition(|x| *x <= t).unwrap_or(0)).min(self.times.len() - 2);
        let u = (t - self.times[k]) / (self.times[k + 1] - self.times[k]);
        let (a, b) = (&self.keys[actor][k], &self.keys[actor][k + 1]);
        a.iter().zip(b).map(|(x, y)| (1.0 - u) * x + u * y).collect()
    }
    /// what the finished video shows at time t
    pub fn world(&self, t: f64) -> Vec<Vec<f64>> {
        let t = if self.sparse { t } else { ((t * FPS) + 1e-9).floor() / FPS };
        (0..self.keys.len()).map(|a| self.look(a, t.min(DURATION))).collect()
    }
    /// The film: ops(world) makes the operations of one instant. setup puts in the header and definitions.
    pub fn film(&self, size: [f64; 2], setup: &dyn Fn(&mut Make), ops: &dyn Fn(&[Vec<f64>]) -> Vec<Op>) -> Film {
        let make = |t: f64| {
            let w: Vec<Vec<f64>> = (0..self.keys.len()).map(|a| self.look(a, t)).collect();
            Sample { ops: Some(ops(&w)), ..at(t) }
        };
        let mut m = Make::sparse(size, FPS, DURATION);
        if self.sparse {
            for t in &self.times {
                m.sample(make(*t));
            }
        } else {
            m.header.sampling = Sampling::Frames;
            m.samples = (0..(DURATION * FPS).round() as usize).map(|k| make(k as f64 / FPS)).collect();
        }
        setup(&mut m);
        m.build()
    }
}

/// The runs, at least min_len long, in which pred holds, found by looking at every 1/8 ms. None when a run or a gap is
/// within a few steps of the limit, so that the slow way and the exact way may differ by a rounding of time.
pub fn brute(a: &Anim, min_len: f64, pred: &dyn Fn(&[Vec<f64>]) -> bool) -> Option<Vec<(f64, f64)>> {
    let step = DURATION / STEPS as f64;
    let (mut raw, mut start) = (Vec::new(), None);
    for i in 0..=STEPS {
        let on = i < STEPS && pred(&a.world((i as f64 + 0.5) * step));
        match (on, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                raw.push((s as f64 * step, i as f64 * step));
                start = None;
            }
            _ => {}
        }
    }
    if raw.iter().any(|r| (r.1 - r.0 - min_len).abs() < 4.0 * step) {
        return None;
    }
    if raw.windows(2).any(|w| w[1].0 - w[0].1 < 4.0 * step) {
        return None;
    }
    Some(raw.into_iter().filter(|r| r.1 - r.0 >= min_len).collect())
}

/// The findings of a report must be the runs, to within a few steps of time.
pub fn agree(round: usize, rep: &CheckReport, runs: &[(f64, f64)]) {
    agree_where(round, rep, runs, &|_| true)
}
/// the same, for the findings that keep accepts
pub fn agree_where(
    round: usize,
    rep: &CheckReport,
    runs: &[(f64, f64)],
    keep: &dyn Fn(&film_core::contract::Finding) -> bool,
) {
    let step = DURATION / STEPS as f64;
    let got = merge(rep.findings.iter().filter(|f| keep(f)).map(|f| (f.from, f.to)).collect(), 1e-9);
    assert_eq!(got.len(), runs.len(), "round {round}: {got:?} against {runs:?}\n{:?}", rep.findings);
    for (a, b) in got.iter().zip(runs) {
        assert!((a.0 - b.0).abs() < 3.0 * step && (a.1 - b.1).abs() < 3.0 * step, "round {round}: {a:?} against {b:?}");
    }
}

/// The two properties of every check: a film twice as large (limits in pixels doubled in big) keeps the verdict and
/// doubles the boxes, and a film shifted by 6 frames keeps the verdict and shifts the findings by 0.2 s.
pub fn properties(mk: &dyn Fn() -> Box<dyn Check>, film: &Film, got: &CheckReport, base: &Config, big: &Config) {
    let (k, d) = (scaled(film, 2.0), shifted(film, 6));
    let twice = one(mk(), &k, big);
    assert_eq!(twice.verdict, got.verdict);
    assert_eq!(twice.findings.len(), got.findings.len());
    for (a, b) in got.findings.iter().zip(&twice.findings) {
        for (x, y) in a.seen.iter().zip(&b.seen) {
            let (x, y) = (x.bbox.unwrap(), y.bbox.unwrap());
            assert!((0..4).all(|i| (x[i] * 2.0 - y[i]).abs() < 1e-6), "{x:?} {y:?}");
        }
    }
    let late = one(mk(), &d, base);
    assert_eq!(late.verdict, got.verdict);
    assert_eq!(late.findings.len(), got.findings.len());
    for (a, b) in got.findings.iter().zip(&late.findings) {
        assert!((a.from + 0.2 - b.from).abs() < 1e-6 && (a.to + 0.2 - b.to).abs() < 1e-6, "{a:?} {b:?}");
    }
}

/// A config with limits set.
pub fn limits(check: &str, params: &[(&str, f64)]) -> Config {
    use film_core::config::CheckConfig;
    Config {
        checks: [(
            check.to_string(),
            CheckConfig { params: params.iter().map(|(k, v)| (k.to_string(), *v)).collect(), ..Default::default() },
        )]
        .into(),
        ..Default::default()
    }
}
