# touch.gap

Contact holds. Grade: **FAIL** (3D). Code: [crates/3d/src/touch.rs](../../crates/3d/src/touch.rs).

Needs declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

A declared contact neither floats above what it stands on nor sinks into it.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `gap` | 0.02 | m | choice: 2 cm, about the thickness of a sole; the gap of a contact replaces it |

Change one in video2proof.toml:

```toml
[check."touch.gap"]
gap = 0.02
```

## Why a finding is right

Above a plane the height of a point is a dot product. The distance to a solid box is that to its nearest face, edge or corner. Two boxes that meet are as deep in each other as the least overlap over 15 axes; when they are apart, the closest points are a corner and a face, or lie on an edge of each, and all are tried. Bounds hold all of a node, so its lowest corner is at or under its lowest point: that proves floating, and sinking needs the true mesh or a solid. A mesh below that is flat, or exactly a box, is measured the same way, where a vertex of the node lies over it. In a sparse film the distance of a joint to a solid changes no faster than v + v_on + w D + e (|c| + |b|), which settles the time between samples.

## What it does not see

Only declared contacts. A node on a mesh that is neither flat nor a box is UNSURE, and so is one that has none of its lowest 64 vertices over it; a joint on a mesh is measured to the nearest triangle, so one that is deep under an open surface reads as sunk only when it lies under a face. With one sample per frame nothing between frames is tested, because nobody sees it.

## How to fix a finding

Move the foot, or its target for inverse kinematics, onto the surface; set offset to the height of the joint over the sole; or shorten the time of the contact.

## Tests

- `good_touch_gap` in `crates/3d/src/touch_tests.rs`: a film without the fault gives no finding.
- `bad_touch_gap` in `crates/3d/src/touch_tests.rs`: a film with the fault gives it, at the right time.
- `prop_touch_gap` in `crates/3d/src/touch_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/touch.gap__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/touch.gap__bad.jsonl --only touch.gap
FAIL  touch.gap  0.250-1.000 s  line 6
      "joint:hand/foot" on "ground:floor" floats by 0.1500 m (limit 0.0200), worst at 0.750 s
      fix: move the foot, or its target for inverse kinematics, onto the surface; set offset to the height of the joint over the sole; or shorten the time of the contact
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
