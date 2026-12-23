//! Golden films: tests/golden/ID__NAME.jsonl with the report they must give beside them.
#[test]
fn golden() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let n = film_core::testkit::golden(&dir, video2proof_2d::checks);
    assert!(n > 0, "no golden film was found");
}
