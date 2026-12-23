# view.size

Subject large enough. Grade: **FAIL** (3D). Code: [crates/3d/src/view.rs](../../crates/3d/src/view.rs).

Needs a camera; nodes in the samples; declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

A declared subject is at least min_height of the frame tall.

## Limits

None of its own.

## Why a finding is right

Projection keeps convex sets convex in front of the camera, so the picture of the subject lies in the rectangle around its projected corners. When that rectangle is too low, so is the subject. The true vertices are used when they are in the film. The error is rounding, 1e-9 of the frame.

## What it does not see

The height is that of the whole subject, also where it leaves the frame. A subject known by its bounds only is measured by them, so bounds that are too large can hide a fault. A subject that reaches behind the camera is taken as large.

## How to fix a finding

Move the camera closer, use a longer lens, or make the subject larger.

## Tests

- `good_view_size` in `crates/3d/src/view_tests.rs`: a film without the fault gives no finding.
- `bad_view_size` in `crates/3d/src/view_tests.rs`: a film with the fault gives it, at the right time.
- `prop_view_size` in `crates/3d/src/view_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/view.size__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/view.size__bad.jsonl --only view.size
FAIL  view.size  0.500-1.000 s  line 8
      "node:crate" is 6.42 percent of the frame tall (limit 10.00), worst at 0.750 s
      fix: move the camera closer, use a longer lens, or make the subject larger
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
