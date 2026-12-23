# pixel.black

The picture is not black. Grade: **INFO** (2D or pixels). Code: [crates/2d/src/pixels.rs](../../crates/2d/src/pixels.rs).

Needs decoded pixels (pixels). Without that the check is SKIP, not PASS.

## The law

The picture is not black: 99 percent or more of the pixels are not at code 0 for as long as hold seconds.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `share` | 0.99 | of the pixels | nearly all of the frame (choice) |
| `hold` | 0.5 | s | a fade through black is shorter than this (choice) |

Change one in video2proof.toml:

```toml
[check."pixel.black"]
share = 0.99
```

## Why a finding is right

The recorder counts the pixels at code 0 in each decoded frame; a run of frames over share is a black time. Arithmetic on recorded numbers.

## What it does not see

INFO only: black can be meant, as a beat or an ending. Code 0 is not the same as a dark picture.

## How to fix a finding

Draw something, or shorten the gap.

## Tests

- Golden film: `crates/2d/tests/golden/pixel.black__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/pixel.black__bad.jsonl --only pixel.black
INFO  pixel.black  0.000-1.000 s  line 2
      the picture is black for 1.0 s (0.5 s is the most)
      fix: draw something, or shorten the gap
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
