# view.hidden

Subject not covered. Grade: **FAIL** (3D). Code: [crates/3d/src/view.rs](../../crates/3d/src/view.rs).

Needs a camera; nodes in the samples; declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

At least min_visible of the silhouette of a declared subject, as far as it is in the frame, is not behind an opaque surface.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `sole` | 0.02 | share of the height | Own choice: the sole of a shoe, 2 to 3 cm, is 1 to 2 percent of the height of a person. 0.2 is the most |

Change one in video2proof.toml:

```toml
[check."view.hidden"]
sole = 0.02
```

## Why a finding is right

A thing is left out when a plane of it has the camera and all of the subject on one side, since no line of sight crosses that plane twice: a floor under a subject hides nothing of it. To stand on a floor is not to be behind it, so when only the bounds of the subject are known, they may lie below a surface that looks up by the share sole of their height. The frame around the subject is split into cells. In a cell that no rim of a drawn surface crosses, a surface covers all or nothing, and depth is linear on the screen for each triangle, so its range in the cell is known. The faces that look one way are taken as a surface of their own, so the front of a thing counts and not its back. A cell counts as hidden only when an opaque surface covers all of it and is nearer than every part of the subject there. All other cells count as seen. So the reported share is the most that can be seen. Cells are split, to 2048 across the subject, until the answer is settled, or until it is certain that it never will be. In a cell where a few faces lie side by side, with all that covers them wholly before them, the parts of the faces are cut out and their areas are added up.

## What it does not see

Only true meshes, and solid boxes without a mesh, with a known opaque material can hide a subject for certain. When something else may hide it, the answer is UNSURE and not PASS. A subject known by its bounds only fails when the bounds are hidden wholly, and only passes when no part of them is hidden: which part of the bounds it fills is not known. When nearly all of such a subject is in the lowest part of its bounds and sunk in the floor, that is not found: set sole to 0 to be told. When the camera is inside the bounds of a thing without a true mesh, that thing may be anywhere in the picture. Something with holes, without depth test or depth write, or with a shader of its own may hide it and may not. Textures with holes count as opaque unless the material says holes or transparent. Walls of fog and depth of field are not seen.

## How to fix a finding

Move the camera or the thing in front, or let the subject be hidden by giving it a from and a to.

## Tests

- `good_view_hidden` in `crates/3d/src/view_tests.rs`: a film without the fault gives no finding.
- `bad_view_hidden` in `crates/3d/src/view_tests.rs`: a film with the fault gives it, at the right time.
- `prop_view_hidden` in `crates/3d/src/view_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/view.hidden__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/view.hidden__bad.jsonl --only view.hidden
FAIL  view.hidden  0.500-1.000 s  line 11
      at most 0.0 percent of "node:crate" is seen (limit 50.0), worst at 0.750 s
      fix: move the camera or the thing in front, or let the subject be hidden by giving it a from and a to
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
