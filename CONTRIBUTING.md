# Contributing

video2proof is small on purpose. Thanks for reading this before you change it.

## The rule that shapes everything

A check may say FAIL only with three things: a stated law (one sentence that is true or false of a film), unit tests on a known-good and a known-bad film, and a property test against a slow second method. Without all three it ships as INFO. A test in `crates/cli/tests/grades.rs` fails the build if a FAIL law lacks `good_`, `bad_` or `prop_` tests. Read [docs/WRITING_A_CHECK.md](docs/WRITING_A_CHECK.md).

## Setup

You need Rust 1.92 or later and nothing else. Node, jq, ffmpeg and a Chromium-family browser are optional: tests that need one of them leave its part out when it is missing.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

All three must pass. Dependencies are `serde` and `serde_json` only; a new dependency needs a strong reason in the pull request.

## Where things live

| path | holds |
|---|---|
| `crates/core` | format, reader, solver, maths, colour, runner, reports, test kit |
| `crates/2d` | checks on 2D operations and pixels |
| `crates/3d` | checks on the 3D scene |
| `crates/record` | recorders that are built in: glTF, GLB, video |
| `recorders` | recorders that run in your program: canvas 2D, three.js, Blender, film writers; their tests are listed in recorders/README.md |
| `crates/cli` | the command line, demo films, guard tests |
| `regression` | 166 small films and what must be said about them (`expected.txt`). `node regression/make.mjs 2d` and `3d` record them again. A false finding that is repaired adds its film here |
| `docs/FORMAT.md` | the film format; its appendix is a copy of `model.rs` and a test keeps them equal |

## Pull requests

- One change, one reason. Say what is true after it that was not true before.
- Run the three commands above and paste the last line of each.
- A new check, or a changed limit, needs a golden film and its page. `VIDEO2PROOF_BLESS=1 cargo test -p video2proof --test docs` writes the page in docs/checks, the table in docs/CHECKS.md, the appendix of FORMAT.md and every command output in the docs; read the change before you keep it.
- Report real numbers, and say what does not work.

## Ideas from other projects

Take ideas, never code. Add the project and its licence to docs/INSPIRATION.md.

## Wrong findings

A FAIL on a good film is the worst bug this tool can have. Use the "false finding" issue template and attach the film (or the smallest part that shows it).

## Style of writing

Plain words. No hype. Every command in the docs is run by a test, and its real output stands in the page.
