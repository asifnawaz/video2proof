# box.frame

A declared subject is in the frame. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/boxes.rs](../../crates/2d/src/boxes.rs).

Needs 2D operations (ops); declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

A subject declared frame any shows some of itself inside the frame, and one declared frame whole stays wholly inside it.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `tol` | 0.5 | px | half a pixel: nobody can see less (choice) |

Change one in video2proof.toml:

```toml
[check."box.frame"]
tol = 0.5
```

## Why a finding is right

The region of the subject (its boxes cut by their clips, joined) moves in straight lines between samples, so each edge is a linear function of time. A fault is a side where the box lies past the frame by more than tol, which is where a linear function is above 0. That is solved exactly; the only error is rounding, 1e-9 of the largest coordinate.

## What it does not see

The subject is the union of the regions of its operations: with frame any, a subject made of far apart parts may be counted as in frame while no part is. A subject that is not drawn at all is not tested.

## How to fix a finding

Move the subject into the frame, or declare that it may leave: leave frame out of the subject.

## Tests

- `good_box_frame` in `crates/2d/src/boxes.rs`: a film without the fault gives no finding.
- `bad_box_frame` in `crates/2d/src/boxes.rs`: a film with the fault gives it, at the right time.
- `prop_box_frame` in `crates/2d/src/boxes.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/box.frame__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/box.frame__bad.jsonl --only box.frame
FAIL  box.frame  0.500-1.000 s  line 8
      "bus" reaches 180.0 px past the right edge of the frame and was declared whole
      fix: move the subject into the frame, or declare that it may leave: leave frame out of the subject
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
