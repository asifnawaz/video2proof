# line.cross

Line of action kept. Grade: **FAIL** (3D). Code: [crates/3d/src/view.rs](../../crates/3d/src/view.rs).

Needs a camera; declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

A cut keeps the camera on its side of the declared line of action.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `neutral_deg` | 10 | deg | choice: a camera within 10 degrees of the line is on neither side |

Change one in video2proof.toml:

```toml
[check."line.cross"]
neutral_deg = 10
```

## Why a finding is right

The side of the line is the sign of (up x (b - a)) . (eye - a), and seen from above its angle to the line is asin of that over the two lengths. Two signs on the two sides of a cut, both beyond the neutral angle, are two sides. The error is rounding, under 1e-6 degree.

## What it does not see

Only cuts are judged; a camera may cross the line in one shot. Two cuts by way of a neutral shot pass. Heights are left out. In a sparse film the camera may have moved since its last sample, so a finding is INFO.

## How to fix a finding

Move the second camera to the side of the first, cut by way of a neutral shot, or list the cut in crosses.

## Tests

- `good_line_cross` in `crates/3d/src/view_tests.rs`: a film without the fault gives no finding.
- `bad_line_cross` in `crates/3d/src/view_tests.rs`: a film with the fault gives it, at the right time.
- `prop_line_cross` in `crates/3d/src/view_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/line.cross__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/line.cross__bad.jsonl --only line.cross
FAIL  line.cross  0.500-0.750 s  line 7
      the cut at 0.500 s takes the camera over the line from node:ann to node:bob: 76.0 degrees right of it before, 76.0 degrees left after
      fix: move the second camera to the side of the first, cut by way of a neutral shot, or list the cut in crosses
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
