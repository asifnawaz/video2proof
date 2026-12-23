# frame.blank

Something is drawn. Grade: **INFO** (2D or pixels). Code: [crates/2d/src/frame.rs](../../crates/2d/src/frame.rs).

Needs 2D operations (ops). Without that the check is SKIP, not PASS.

## The law

The frame does not stay without a visible operation for as long as blank seconds.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `blank` | 0.5 | s | an empty frame this long reads as a fault, not a beat (choice) |

Change one in video2proof.toml:

```toml
[check."frame.blank"]
blank = 0.5
```

## Why a finding is right

An operation is visible when its alpha can be above 0 and its box, cut by its clip, has an area. A sample with none is blank, and a run of blank samples, each held to the next, is exact.

## What it does not see

INFO only: a blank beat can be meant. The background is not an operation, so a film that shows only its background counts as blank.

## How to fix a finding

Draw something, or shorten the gap.

## Tests

- Golden film: `crates/2d/tests/golden/frame.blank__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/frame.blank__bad.jsonl --only frame.blank
INFO  frame.blank  1.000-2.000 s  line 12
      no operation is visible for 1.0 s (0.5 s is the most)
      fix: draw something, or shorten the gap
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
