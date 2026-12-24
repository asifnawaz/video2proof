# For coding agents

video2proof checks a video that you made by code. It reads a film file (a recording of what was drawn) and reports faults with seconds and boxes. It does not look at taste.

## Run it

```sh
video2proof check film.jsonl --format json
```

If `video2proof` is not installed: `cargo install --path crates/cli` from this repository.

To get a film: use a recorder (canvas 2D, three.js, Blender: recorders/README.md), or give video2proof a .glb, .gltf, .mp4, .mov, .webm or .mkv file directly.

A canvas page: import the recorder first, let the page give back `rec.film().toJSONL()`, and write that text from the script that drives the browser (examples/canvas2d/page.html). A .glb plays all its animations together; if video2proof refuses because two of them move one thing, pick one with `--animation NAME`.

Add `--profile vertical` (or `square`, `wide`) if the film does not declare a safe rectangle, `--only ID` to run one check, `--strict` to make UNSURE fail too.

## Read the result

Exit code: 0 no FAIL; 1 a FAIL (or UNSURE with --strict); 2 you used it wrongly or the file is bad (read the message: it names the line and the likely fix); 3 an error inside video2proof (report it).

In the JSON:

- `verdict`: one word for the whole film. FAIL: a check failed. UNSURE: no check failed, and at least one could not decide. PASS: none of these, and at least one check passed or gave INFO. SKIP: nothing was tested. `counts` gives the numbers.
- `notes`: what a recorder could not write down, a waiver that matches nothing, a profile that does not fit.
- `checks[]`: each has `id`, `verdict`, `fix`, `findings[]`, `unsure[]` (reasons), `skipped` (reason or null).
- `findings[]`: `level` (FAIL or INFO), `from` and `to` in seconds, `seen` (references like `op:title`, `node:pillar`), `measured`, `limit`, `unit`, `bound`, `basis`, `line` (the film line), `message`.

What to do with each verdict:

| verdict | meaning | do |
|---|---|---|
| FAIL | proven by a stated law | fix it; the check's `fix` says how; render again and check again |
| UNSURE | the film cannot settle the law | read `unsure`; give the film what is missing, or tell the user |
| SKIP | the check tested nothing | not a pass. Read `skipped` (for example "needs a camera"); supply it if the check matters |
| INFO | a fact worth a look | read it; do not rewrite the video only for INFO |
| PASS | tested and found nothing | done for that check |

Exit code 0 only says that there is no FAIL: the verdict may still be UNSURE. Use `--strict` if an open question must stop you. Never report a film as checked when its verdict is SKIP or UNSURE. Say what was not decided, and which checks were skipped.

## Rules for you

1. Fix the video, not the check. Do not add a waiver (`[[waive]]` in video2proof.toml) unless the user says the fault is wanted; a waiver needs a reason and stays visible in the output.
2. Do not edit a limit to make a FAIL go away. Limits have sources; `video2proof explain ID` shows them.
3. Declare intent honestly. A film says which things are subjects, which touch, which stay apart. Do not declare what is not true so that a check is skipped.
4. There are 43 checks, and in most films many are SKIP, since they need a camera, lights, pixels or declared intent. A good result means that the checks counted under `pass` passed, nothing more. `video2proof explain --all` lists them; docs/checks has a page for each.
5. Declare the intent that you know: subjects, contacts, what stays apart, a scene that is meant to be dark. Put it in the film or in video2proof.toml (docs/FORMAT.md, section 6). Name the operations (`rec.tag('title')`) and meshes that it mentions.
6. Declare every hard cut (`cuts` in the header, `cut(t)` or a new camera id in a recorder). A cut that is not declared looks like a camera that flies through walls.

## The loop

1. Render and write the film (`film.jsonl`).
2. `video2proof check film.jsonl --format json`.
3. If the exit code is 1, for each finding go to the object in `seen` and the time in `from` to `to`, change the code, and repeat from 1.
4. Stop when the exit code is 0 and you have read every UNSURE, and tell the user the counts, including SKIP and UNSURE.

## Developing video2proof itself

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

See CONTRIBUTING.md and docs/WRITING_A_CHECK.md. Do not add dependencies, do not copy code from other projects, and do not make a check FAIL without its good, bad and property tests.
