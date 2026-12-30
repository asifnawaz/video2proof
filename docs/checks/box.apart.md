# box.apart

A declared pair does not overlap. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/boxes.rs](../../crates/2d/src/boxes.rs).

Needs 2D operations (ops); declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

Two operations declared apart do not enter each other by more than tol.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `tol` | 0.5 | px | half a pixel: nobody can see less (choice) |

Change one in video2proof.toml:

```toml
[check."box.apart"]
tol = 0.5
```

## Why a finding is right

Every drawn operation of one id is paired with every drawn operation of the other. Two rectangles enter each other by the smaller of their overlaps along x and along y; each overlap is the least of four linear functions of time, so the fault is a set of linear conditions, solved exactly. Shapes with one convex ring are tested by separating axes at the samples. The only error is rounding.

## What it does not see

A ring that is not convex, or several rings, is not tested, and a ring is tested only at samples of a film of frames, and only to INFO (it has no property test against a second method). An operation is its box cut by its clip, so a thin diagonal shape counts as its whole box unless it has a ring. Two that nearly touch do not overlap; a tol under 0 asks for a gap, so -10 wants 10 px between them. A text over a thing is not seen when nobody declared the two apart.

## How to fix a finding

Move one of them away, or end one of them before the other arrives.

## Tests

- `good_box_apart` in `crates/2d/src/boxes.rs`: a film without the fault gives no finding.
- `bad_box_apart` in `crates/2d/src/boxes.rs`: a film with the fault gives it, at the right time.
- `prop_box_apart` in `crates/2d/src/boxes.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/box.apart__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/box.apart__bad.jsonl --only box.apart
FAIL  box.apart  0.600-1.000 s  line 9
      "bus" (760,1300 300x200) and "tree" (900,1000 120x500) overlap by 120.0 px, and were declared apart
      fix: move one of them away, or end one of them before the other arrives
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
