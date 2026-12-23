# view.frame

Subject in frame. Grade: **FAIL** (3D). Code: [crates/3d/src/view.rs](../../crates/3d/src/view.rs).

Needs a camera; nodes in the samples; declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

A declared subject is in the picture: some of it (any), or all of it (whole).

## Limits

| name | default | unit | source |
|---|---|---|---|
| `margin` | 0 | share | the frame itself; a margin is the number of the user, as a share of width and height, for whole only |

Change one in video2proof.toml:

```toml
[check."view.frame"]
margin = 0
```

## Why a finding is right

What the camera sees is convex: the inner side of six planes. When all corners of a box lie beyond one of them, so does everything in the box, and none of it is seen. With the true mesh, each triangle is also cut to the frame, and nothing is seen when nothing is left. For whole, one drawn vertex beyond a plane is a part that is not seen. The error is rounding, 1e-9 of the largest coordinate.

## What it does not see

Things that cover the subject are left to view.hidden. A subject known by its bounds only passes any when its bounds reach into the frame, and is UNSURE for whole when they reach out of it. An opacity of 0 is not looked at.

## How to fix a finding

Turn or move the camera toward the subject, widen the lens, or give the subject a from and a to that fit.

## Tests

- `good_view_frame` in `crates/3d/src/view_tests.rs`: a film without the fault gives no finding.
- `bad_view_frame` in `crates/3d/src/view_tests.rs`: a film with the fault gives it, at the right time.
- `prop_view_frame` in `crates/3d/src/view_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/view.frame__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/view.frame__bad.jsonl --only view.frame
FAIL  view.frame  0.750-1.000 s  line 9
      "node:crate" sticks out of the picture by 7.4 percent, beyond the right edge
      fix: turn or move the camera toward the subject, widen the lens, or give the subject a from and a to that fit
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
