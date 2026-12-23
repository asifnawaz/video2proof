# cam.roll

Camera level. Grade: **FAIL** (3D). Code: [crates/3d/src/camera.rs](../../crates/3d/src/camera.rs).

Needs a camera; declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

The camera stays level within max_roll_deg.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `steep_deg` | 10 | deg | choice: a camera this close to straight up or down has no level |

Change one in video2proof.toml:

```toml
[check."cam.roll"]
steep_deg = 10
```

## Why a finding is right

The roll is the angle between the right-hand axis of the camera and the horizontal: asin(right . up). It is 0 exactly when the horizon runs level through the middle of the picture. The error is that of a view matrix that may be off square by 1e-4, under 0.012 degree.

## What it does not see

Only when level is declared. Lines that lean because of perspective are not roll.

## How to fix a finding

Set the roll of the camera to 0, or give look_at the true up direction.

## Tests

- `good_cam_roll` in `crates/3d/src/camera.rs`: a film without the fault gives no finding.
- `bad_cam_roll` in `crates/3d/src/camera.rs`: a film with the fault gives it, at the right time.
- `prop_cam_roll` in `crates/3d/src/camera.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/cam.roll__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/cam.roll__bad.jsonl --only cam.roll
FAIL  cam.roll  0.500-1.000 s  line 5
      the camera leans by 4.50 degrees (limit 2.00), worst at 0.750 s
      fix: set the roll of the camera to 0, or give look_at the true up direction
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
