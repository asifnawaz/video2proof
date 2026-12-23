# cam.solid

Camera outside solids. Grade: **FAIL** (3D). Code: [crates/3d/src/camera.rs](../../crates/3d/src/camera.rs).

Needs a camera; nodes in the samples. Without that the check is SKIP, not PASS.

## The law

The camera is never inside a solid, and does not pass through one between two frames.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `depth` | 0 | m | physical fact: a camera has no place inside a solid |

Change one in video2proof.toml:

```toml
[check."cam.solid"]
depth = 0
```

## Why a finding is right

At a sample the camera is put into the local space of the box and compared with its six faces. Between two samples the signed distance to the box changes no faster than v_cam + v + w D + e (|c| + |b|), the speeds of camera and box on the assumed path, so each cell of time is settled by its midpoint or split. The error of a depth is rounding, 1e-9 of the largest coordinate.

## What it does not see

Only nodes marked solid are tested, and only as boxes. A node whose matrix has shear is tested at the samples alone. Nothing is tested across a cut.

## How to fix a finding

Move the camera path around the solid, or take the mark solid off a thing that is hollow. If the picture cuts there, declare the cut (cuts in the header, or cut(t) of the recorder).

## Tests

- `good_cam_solid` in `crates/3d/src/camera.rs`: a film without the fault gives no finding.
- `bad_cam_solid` in `crates/3d/src/camera.rs`: a film with the fault gives it, at the right time.
- `prop_cam_solid` in `crates/3d/src/camera.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/cam.solid__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/cam.solid__bad.jsonl --only cam.solid
FAIL  cam.solid  0.145-0.155 s  line 4
      the camera passes through solid "wall", 0.050 m from its nearest face at 0.150 s
      fix: move the camera path around the solid, or take the mark solid off a thing that is hollow. If the picture cuts there, declare the cut (cuts in the header, or cut(t) of the recorder)
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
