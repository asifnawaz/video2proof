# cam.near

Nothing cut by the near plane. Grade: **FAIL** (3D). Code: [crates/3d/src/camera.rs](../../crates/3d/src/camera.rs).

Needs a camera; nodes in the samples; a node with a mesh. Without that the check is SKIP, not PASS.

## The law

The near plane does not cut the surface of a subject inside the picture.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `cut` | 0.01 | share | choice: a hole with a rim of 1 percent of the frame height is seen |

Change one in video2proof.toml:

```toml
[check."cam.near"]
cut = 0.01
```

## Why a finding is right

A triangle with corners on both sides of the near plane is drawn on one side of a line only. The line is straight in clip space, and its part in the frame is cut out exactly. Nothing drawn can lie before the near plane, so nothing covers the hole. In a closed mesh the inner side of the line is inside the body, so the front of the body is missing there, whichever way the cut triangle faces; in an open mesh only triangles that are drawn count. The lengths of all such lines of a node are added up.

## What it does not see

Only true meshes. A subject known by its bounds only is UNSURE when they reach the near plane inside the picture. When the camera is so deep in a thing that the rim lies outside the picture, only cam.solid finds it. Things that are no subject are INFO, since a wall may be cut on purpose. In an open mesh, faces that look away count only on a material with two sides.

## How to fix a finding

Move the camera back, or make near smaller.

## Tests

- `good_cam_near` in `crates/3d/src/camera.rs`: a film without the fault gives no finding.
- `bad_cam_near` in `crates/3d/src/camera.rs`: a film with the fault gives it, at the right time.
- `prop_cam_near` in `crates/3d/src/camera.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/cam.near__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/cam.near__bad.jsonl --only cam.near
FAIL  cam.near  0.750-1.000 s  line 9
      the near plane cuts "crate" open along 346.4 percent of the frame height, 0.100 m before the camera
      fix: move the camera back, or make near smaller
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
