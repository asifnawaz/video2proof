# move.pop

No jumps. Grade: **INFO** (3D). Code: [crates/3d/src/touch.rs](../../crates/3d/src/touch.rs).

Needs a camera; nodes in the samples. Without that the check is SKIP, not PASS.

## The law

A node does not jump, appear or vanish in the picture from one frame to the next with no cut.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `jump` | 0.1 | share of the diagonal | choice |
| `size` | 0.02 | share of the frame area | choice: smaller things may blink |

Change one in video2proof.toml:

```toml
[check."move.pop"]
jump = 0.1
```

## Why a finding is right

At samples: a jump is longer than the diagonal of the thing itself and longer than the share of the frame, both seen through the second camera, so a camera that whips does not count. No law says that a jump is wrong, so this is INFO.

## What it does not see

Fast things that are small jump by nature. Things that fade in from opacity 0 do not count. Only for one sample per frame. A thing behind another is still reported.

## How to fix a finding

Interpolate over more frames, fade it in, or list a cut at that time.

## Tests

- Golden film: `crates/3d/tests/golden/move.pop__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/move.pop__bad.jsonl --only move.pop
INFO  move.pop  0.500-0.750 s  line 7
      "crate" jumps 25 percent of the diagonal in one frame
      fix: interpolate over more frames, fade it in, or list a cut at that time
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
