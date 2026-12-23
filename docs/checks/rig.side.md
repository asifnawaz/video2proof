# rig.side

Joints on their own side. Grade: **FAIL** (3D). Code: [crates/3d/src/rig.rs](../../crates/3d/src/rig.rs).

Needs a rig. Without that the check is SKIP, not PASS.

## The law

Every joint of a rig declared rigid sits on the side of its parent where the rest pose has it, and is not mirrored.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `off_deg` | 10 | deg | choice: in a rigid rig the angle is 0; a thumb on the wrong side is off by far more |

Change one in video2proof.toml:

```toml
[check."rig.side"]
off_deg = 10
```

## Why a finding is right

A joint of a rigid rig only turns. Its own turn does not move it, and the turn of its parent moves it with the parent, so in the space of the parent it stays at its rest place: the angle between the two directions is 0. A turn also keeps the sign of the determinant, so a joint whose sign against its parent differs from the rest pose is a mirror image: no turn makes a right hand from a left one. The error of the angle is rounding.

## What it does not see

Only rigs with rigid true. It finds a thumb, finger or limb that is mounted on the wrong side or mirrored after the rest pose. A hand that is wrong in the rest pose itself, or a skin bound to the wrong joints, looks right to it. A thumb bent too far is left to rig.limit.

## How to fix a finding

Keep the translation of the joint at rest and only turn it; do not scale by -1 to make the other hand, but build a mirrored rig with its own rest pose.

## Tests

- `good_rig_side` in `crates/3d/src/rig_tests.rs`: a film without the fault gives no finding.
- `bad_rig_side` in `crates/3d/src/rig_tests.rs`: a film with the fault gives it, at the right time.
- `prop_rig_side` in `crates/3d/src/rig_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/rig.side__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/rig.side__bad.jsonl --only rig.side
FAIL  rig.side  0.500-1.000 s  line 5
      "thumb" sits 106 degrees away from where "wrist" holds it at rest (limit 10)
      fix: keep the translation of the joint at rest and only turn it; do not scale by -1 to make the other hand, but build a mirrored rig with its own rest pose
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
