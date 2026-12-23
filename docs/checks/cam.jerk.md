# cam.jerk

Smooth camera. Grade: **INFO** (3D). Code: [crates/3d/src/camera.rs](../../crates/3d/src/camera.rs).

Needs a camera. Without that the check is SKIP, not PASS.

## The law

The camera does not change its acceleration at a stroke.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `move` | 20 | m/s2 | choice: twice the pull of gravity |
| `turn` | 360 | deg/s2 | choice |

Change one in video2proof.toml:

```toml
[check."cam.jerk"]
move = 20
```

## Why a finding is right

Third differences of the place, and second differences of the turning speed, at samples. No law fixes a limit for smooth movement, so this is INFO: at most the three largest jumps of each kind are listed.

## What it does not see

Only for one sample per frame, and only within a shot. A shake made on purpose is listed too.

## How to fix a finding

Ease in and out with a curve whose second derivative does not jump, such as a quintic.

## Tests

- Golden film: `crates/3d/tests/golden/cam.jerk__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/cam.jerk__bad.jsonl --only cam.jerk
INFO  cam.jerk  0.500-0.750 s  line 4
      the movement of the camera jumps by 64 m/s2 in acceleration (limit 20)
      fix: ease in and out with a curve whose second derivative does not jump, such as a quintic
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
