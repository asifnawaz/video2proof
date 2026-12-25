# pixel.freeze

The picture changes. Grade: **INFO** (2D or pixels). Code: [crates/2d/src/pixels.rs](../../crates/2d/src/pixels.rs).

Needs decoded pixels (pixels). Without that the check is SKIP, not PASS.

## The law

The picture does not stay still: the mean luma change from one decoded frame to the next is not under change for as long as still seconds.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `change` | 0.05 | luma levels | under this the picture is the same up to noise of the codec (choice) |
| `still` | 2 | s | a frozen frame this long reads as a fault (choice) |

Change one in video2proof.toml:

```toml
[check."pixel.freeze"]
change = 0.05
```

## Why a finding is right

The recorder gives the mean absolute luma difference to the previous frame; a run of frames under change is a time of a still picture. Arithmetic on recorded numbers.

## What it does not see

INFO only: a held frame can be meant. The first frame has no difference and is not counted. A mean hides a small change.

## How to fix a finding

Move something, or cut the held frame.

## Tests

- Golden film: `crates/2d/tests/golden/pixel.freeze__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/pixel.freeze__bad.jsonl --only pixel.freeze
INFO  pixel.freeze  0.400-3.000 s  line 7
      the picture does not change for 2.5 s (2.0 s is the most)
      fix: move something, or cut the held frame
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->

This check asks whether anything changes at all. Noise, or one small bright thing that moves, is enough to keep the mean over `change`. [`pixel.still`](pixel.still.md) asks whether the picture as a whole goes on, and finds a dead picture under a flickering spot.
