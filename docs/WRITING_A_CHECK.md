# How to write a check

Two complete examples exist: `text.safe` in `crates/2d/src/text.rs` and `cam.solid` in `crates/3d/src/camera.rs`. Copy the nearest one.

## 1. Write the law first

One sentence that is true or false of a film. Not "the text looks good" but "settled text lies inside the declared safe rectangle". If you cannot write it that way, the check is INFO at most.

Then decide:

- **needs**: what the film must hold (`Need::Ops`, `Need::Camera`, `Need::Nodes`, `Need::Safe` and so on). If a need is missing the runner prints SKIP and never calls your check.
- **limits**: each with a name, a default, a unit and a source. A source is a standard, a convention, a physical fact, the user's own number, or the word "choice". Do not hide a choice.
- **proof**: why a finding cannot be wrong, and the error bound (usually rounding).
- **blind spots**: what it cannot see, said plainly.
- **fix**: one sentence for the author or agent.

## 2. Decide what is true between samples

[DESIGN.md](DESIGN.md) section 3 says it. With `frames` sampling a law about the picture is decided at the samples. With `sparse` sampling nothing is claimed between samples, except for solids and the camera path, where the straight path is what the law is about. If you need "for every moment", use the certified solver in `video2proof_core::solve`: give it a proven speed bound and it settles each span by its midpoint or splits it.

## 3. Write the check

```rust
pub fn checks() -> Vec<Box<dyn video2proof_core::contract::Check>> { vec![Box::new(MyCheck)] }
```

A check has a `Law` (id, title, law, grade, needs, params, proof, limits, fix) and a `run(&self, cx: &Cx, out: &mut Out)`. Call `out.tested()` for each thing you really tested, `out.push(Finding)` for a fault, `out.unsure(why)` when you cannot decide, and never panic on a film the reader accepted. Put the check in the `checks()` of its group's file. `lib.rs` need not change. The signatures are printed in [DESIGN.md](DESIGN.md) section 4.

A finding carries the time span, `seen` references (`op:title`, `node:hero`, `joint:rig/foot`), the measured value, the limit, the error `bound` and the `basis` (sample, between, record). The runner lowers a FAIL that lies within its own bound of the limit.

## 4. Write the three tests, named after the id

For `text.safe`: `good_text_safe`, `bad_text_safe`, `prop_text_safe` (dots become underscores).

- **good_**: a film without the fault gives no finding.
- **bad_**: a film with the fault gives a finding with the right seconds and boxes.
- **prop_**: random films from `video2proof_core::testkit` (`Rng`, `Make`), each decided again by a slow method that does not share your helper functions (dense sampling, plain enumeration). Films within the stated bound of the limit are left out, and their number is printed so you can see the test still bites. Compare, and fail on any disagreement.

Also keep a golden film: `tests/golden/ID__NAME.jsonl` with the expected report in `ID__NAME.txt`. `VIDEO2PROOF_BLESS=1 cargo test` writes the reports; read the change before you keep it.

Two properties hold for every check: scaling the frame and all coordinates by k keeps the verdict when limits are shares, and shifting all times by d shifts the findings by d (testkit has `scaled` and `shifted`).

Then mutate: plant a bug in a scratch copy (drop a term of the speed bound, shift a depth) and check that your property test fails. A property test that cannot fail proves nothing.

## 5. Plant the fault in the demo films

`crates/cli/tests/demo.rs` requires that each existing check finds its planted fault in the bad demo films and finds none in the good ones. A check that only warns until the user states a number stands in its list `WARN`. Change `crates/cli/demo/make.mjs` (for the walking person `crates/3d/tests/golden/make.mjs`) if your check is right and the film is wrong, run `node make.mjs`, and save the films again to examples/ with `video2proof demo --write examples`.

## 6. Write the page

`VIDEO2PROOF_BLESS=1 cargo test -p video2proof --test docs` writes `docs/checks/ID.md` from your law, your tests and your golden film `ID__bad.jsonl`, and the table in docs/CHECKS.md. Correct the numbers of checks that the test names. What you write below the last mark of the page stays. The grade is only as high as your tests.
