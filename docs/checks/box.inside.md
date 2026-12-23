# box.inside

A declared inner box stays in its outer box. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/boxes.rs](../../crates/2d/src/boxes.rs).

Needs 2D operations (ops); declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

The operations of a stay inside the region of b, to within tol, while both are drawn.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `tol` | 0.5 | px | half a pixel: nobody can see less (choice) |

Change one in video2proof.toml:

```toml
[check."box.inside"]
tol = 0.5
```

## Why a finding is right

Each edge of the union of the regions of a, and of b, is a linear function of time between samples. A fault is an edge of a that lies past the same edge of b by more than tol: a linear condition, solved exactly up to rounding.

## What it does not see

The outer shape is its box, so a label inside the corner of a round card passes. Only the times when both are drawn are tested.

## How to fix a finding

Move or shrink the inner box, or make the outer box larger.

## Tests

- `good_box_inside` in `crates/2d/src/boxes.rs`: a film without the fault gives no finding.
- `bad_box_inside` in `crates/2d/src/boxes.rs`: a film with the fault gives it, at the right time.
- `prop_box_inside` in `crates/2d/src/boxes.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/box.inside__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/box.inside__bad.jsonl --only box.inside
FAIL  box.inside  0.000-1.000 s  line 3
      "label" (120,902 500x49) reaches 120.0 px past the right edge of "card" (100,880 400x100), and was declared inside
      fix: move or shrink the inner box, or make the outer box larger
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
