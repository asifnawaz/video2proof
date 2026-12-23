# solid.overlap

Solids apart. Grade: **FAIL** (3D). Code: [crates/3d/src/touch.rs](../../crates/3d/src/touch.rs).

Needs nodes in the samples. Without that the check is SKIP, not PASS.

## The law

Two solids do not enter each other.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `depth` | 0.005 | m | choice: 5 mm, so that things that rest on each other pass |

Change one in video2proof.toml:

```toml
[check."solid.overlap"]
depth = 0.005
```

## Why a finding is right

Two boxes meet when they overlap along each of 15 axes: 6 face normals and 9 cross products of edges. The least of these overlaps is the shortest way to pull them apart, since those axes are all the face normals of the difference of the two boxes. The error is rounding, 1e-9 of the largest coordinate.

## What it does not see

Only nodes marked solid, and only as boxes. Two nodes in one family tree are a built thing and are not compared; a root that holds the whole scene does not count as a family. With one sample per frame a thing that flies through another between two frames is not found.

## How to fix a finding

Move one of them, or take the mark solid off a thing that is hollow.

## Tests

- `good_solid_overlap` in `crates/3d/src/touch_tests.rs`: a film without the fault gives no finding.
- `bad_solid_overlap` in `crates/3d/src/touch_tests.rs`: a film with the fault gives it, at the right time.
- `prop_solid_overlap` in `crates/3d/src/touch_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/solid.overlap__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/solid.overlap__bad.jsonl --only solid.overlap
FAIL  solid.overlap  0.500-1.000 s  line 10
      solids "crate" and "shelf" are 0.4000 m into each other (limit 0.0050), worst at 0.750 s
      fix: move one of them, or take the mark solid off a thing that is hollow
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
