# touch.slide

Contact does not slide. Grade: **FAIL** (3D). Code: [crates/3d/src/touch.rs](../../crates/3d/src/touch.rs).

Needs declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

A declared contact does not slide from where it landed, in the space of what it stands on.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `slide` | 0.02 | m | choice: 2 cm over the whole contact; the slide of a contact replaces it |

Change one in video2proof.toml:

```toml
[check."touch.slide"]
slide = 0.02
```

## Why a finding is right

The place is written in the space of the thing below, so riding on a moving deck is no slide. The distance from the landing place is measured along the surface, exactly, at each sample. A node is followed at the middle of the lowest corners it landed with. In a stiff movement the length moved is a convex function of the place, so when the middle moved by d, one of those corners moved by at least d.

## What it does not see

Only declared contacts. The landing place is that of the first sample in the time of the contact, and of the first one after a cut. A wheel or a ball that rolls does move its axle: do not declare it as one contact. A turn on the spot is not found.

## How to fix a finding

Lock the foot in the space of the floor for the time of the contact, or match the speed of the body to the steps.

## Tests

- `good_touch_slide` in `crates/3d/src/touch_tests.rs`: a film without the fault gives no finding.
- `bad_touch_slide` in `crates/3d/src/touch_tests.rs`: a film with the fault gives it, at the right time.
- `prop_touch_slide` in `crates/3d/src/touch_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/touch.slide__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/touch.slide__bad.jsonl --only touch.slide
FAIL  touch.slide  0.250-1.000 s  line 6
      "joint:hand/foot" on "ground:floor" slid 0.3000 m from where it landed (limit 0.0200), worst at 0.750 s
      fix: lock the foot in the space of the floor for the time of the contact, or match the speed of the body to the steps
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
