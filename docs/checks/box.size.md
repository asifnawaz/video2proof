# box.size

A declared subject is big enough. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/boxes.rs](../../crates/2d/src/boxes.rs).

Needs 2D operations (ops); declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

A subject declared with min_height is at least that share of the frame height tall, in the part that is in the frame.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `tol` | 0.5 | px | half a pixel: nobody can see less (choice) |

Change one in video2proof.toml:

```toml
[check."box.size"]
tol = 0.5
```

## Why a finding is right

The height in the frame is the least of four linear functions of time (its own height and the distances from each edge to the far edge of the frame), so being under the limit is a union of linear conditions, solved exactly. A subject that is not in the frame is left to box.frame. The limit is the user's own number.

## What it does not see

Only the height is tested, not the width. The subject is the union of the regions of its operations.

## How to fix a finding

Make the subject larger, or lower min_height if it may be small.

## Tests

- `good_box_size` in `crates/2d/src/boxes.rs`: a film without the fault gives no finding.
- `bad_box_size` in `crates/2d/src/boxes.rs`: a film with the fault gives it, at the right time.
- `prop_box_size` in `crates/2d/src/boxes.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/box.size__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/box.size__bad.jsonl --only box.size
FAIL  box.size  0.000-1.000 s  line 3
      "bird" is 40.0 px tall in the frame, and at least 96.0 px (0.05 of the frame height) was declared
      fix: make the subject larger, or lower min_height if it may be small
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
