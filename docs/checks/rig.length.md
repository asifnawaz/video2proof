# rig.length

Bones keep their length. Grade: **FAIL** (3D). Code: [crates/3d/src/rig.rs](../../crates/3d/src/rig.rs).

Needs a rig. Without that the check is SKIP, not PASS.

## The law

Every bone of a rig declared rigid keeps its rest length, up to the scale of the root.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `stretch` | 0.01 | share | choice: 1 percent of the length of the bone |

Change one in video2proof.toml:

```toml
[check."rig.length"]
stretch = 0.01
```

## Why a finding is right

A turn about a joint keeps distances, so in a rigid rig the distance from a joint to its parent is that of the rest pose times the scale of the root. When the root is scaled unevenly, the factor lies between its smallest and largest scale, and only a length outside that range counts. The error is rounding, 1e-9 of the largest coordinate over the length.

## What it does not see

Only rigs with rigid true. A bone that keeps its length and points the wrong way is left to rig.side. Volume loss of the skin is not seen.

## How to fix a finding

Turn joints and do not move them; bound the reach of inverse kinematics; or declare the rig not rigid when it should stretch.

## Tests

- `good_rig_length` in `crates/3d/src/rig_tests.rs`: a film without the fault gives no finding.
- `bad_rig_length` in `crates/3d/src/rig_tests.rs`: a film with the fault gives it, at the right time.
- `prop_rig_length` in `crates/3d/src/rig_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/rig.length__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/rig.length__bad.jsonl --only rig.length
FAIL  rig.length  0.250-1.000 s  line 4
      the bone to "thumb" is 75.0 percent longer than at rest (limit 1.0), worst at 0.750 s
      fix: turn joints and do not move them; bound the reach of inverse kinematics; or declare the rig not rigid when it should stretch
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
