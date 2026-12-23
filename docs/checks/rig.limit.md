# rig.limit

Joints within their limits. Grade: **FAIL** (3D). Code: [crates/3d/src/rig.rs](../../crates/3d/src/rig.rs).

Needs a rig. Without that the check is SKIP, not PASS.

## The law

A joint stays inside its declared limit.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `slack` | 0.1 | deg | choice: rounding of tools; the limit is the user's |

Change one in video2proof.toml:

```toml
[check."rig.limit"]
slack = 0.1
```

## Why a finding is right

The rotation away from rest is inverse(rest) x inverse(parent) x joint. Every rotation is one twist about the declared axis followed by one swing whose axis is square to it, and the two are unique unless the swing is 180 degrees. Both angles are compared with the declared numbers. The error is under 0.002 degree, from the 1e-5 that a matrix may be off square.

## What it does not see

Only declared limits. A joint without a parent has nothing to turn against. A twist is known up to whole turns, so 350 degrees reads as -10. The limits of a hand are those that you write for each finger and thumb; there is no table of human joints here.

## How to fix a finding

Clamp the joint, or correct the axis: it is given in the space of the joint at rest.

## Tests

- `good_rig_limit` in `crates/3d/src/rig_tests.rs`: a film without the fault gives no finding.
- `bad_rig_limit` in `crates/3d/src/rig_tests.rs`: a film with the fault gives it, at the right time.
- `prop_rig_limit` in `crates/3d/src/rig_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/rig.limit__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/rig.limit__bad.jsonl --only rig.limit
FAIL  rig.limit  0.750-1.000 s  line 6
      "thumb" turns to 90.0 degrees about its axis (limits 0.0 to 60.0)
      fix: clamp the joint, or correct the axis: it is given in the space of the joint at rest
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
