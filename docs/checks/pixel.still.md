# pixel.still

The picture as a whole does not stand still. Grade: **INFO** (2D or pixels). Code: [crates/2d/src/calm.rs](../../crates/2d/src/calm.rs).

Needs decoded pixels (pixels). Without that the check is SKIP, not PASS.

## The law

There is no stretch of still seconds or more in which, at every frame, the tiles whose mean luma is more than change levels away from what it was back seconds earlier are a single one, or make up less than share of the picture.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `still` | 2 | s | as in pixel.freeze: a frozen picture this long reads as a fault (choice) |
| `share` | 0.002 | of the picture | 2 tiles of 1200, a speck (choice, from 250 finished videos) |
| `change` | 2 | luma levels | over the noise of a codec in the mean of a tile (choice, from 250 finished videos) |
| `back` | 0.25 | s | long enough for a slow move to show, short enough to tell when it stops (choice) |

Change one in video2proof.toml:

```toml
[check."pixel.still"]
still = 2
```

## Why a finding is right

A tile is a thirtieth of the width, and the recorder gives its mean 8-bit luma in tenths of a level. Each frame is compared with the one that was on show back seconds earlier, in whole frames, and the tiles that differ are counted. A single one is always let pass, so one spot that flickers does not hide a dead picture of any shape. Arithmetic on recorded numbers, which are rounded: a change is known to 0.1 levels.

## What it does not see

INFO only: a held picture can be meant. The picture has stood up to back seconds longer than the stretch, since a frame counts only when nothing has changed for that long. A small thing that moves in one or two tiles is not seen, and that is the purpose: pixel.freeze asks whether anything changes at all. In a film written by hand with only a few tiles, one tile is a large part of the picture, and it is let pass there too. A loop that comes round exactly once in back seconds looks still, and so does a change of colour that keeps the luma, or a slow fade under change in back seconds.

## How to fix a finding

Let something in the scene go on, or cut the held picture.

## Tests

- `good_pixel_still` in `crates/2d/src/calm.rs`: a film without the fault gives no finding.
- `bad_pixel_still` in `crates/2d/src/calm.rs`: a film with the fault gives it, at the right time.
- `prop_pixel_still` in `crates/2d/src/calm.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/pixel.still__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/pixel.still__bad.jsonl --only pixel.still
INFO  pixel.still  1.300-3.700 s  line 15
      at most one tile, or less than 0.2 percent of the picture, changes for 2.4 s (2.0 s is the most)
      fix: let something in the scene go on, or cut the held picture
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
