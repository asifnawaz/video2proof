# pixel.dull

Something happens in the picture. Grade: **INFO** (2D or pixels). Code: [crates/2d/src/calm.rs](../../crates/2d/src/calm.rs).

Needs decoded pixels (pixels). Without that the check is SKIP, not PASS.

## The law

There is no stretch of dull seconds or more in which, at every frame, the tiles whose mean luma is more than change levels away from what it was back seconds earlier are a single one, or make up less than share of the picture.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `dull` | 10 | s | twice the longest such stretch of a typical video (choice, from 250 finished videos) |
| `share` | 0.004 | of the picture | 4 tiles of 1200, the size of a small detail (choice, from 250 finished videos) |
| `change` | 8 | luma levels | over a sway or a drifting cloud (choice, from 250 finished videos) |
| `back` | 0.25 | s | long enough for a slow move to show, short enough to tell when it stops (choice) |

Change one in video2proof.toml:

```toml
[check."pixel.dull"]
dull = 10
```

## Why a finding is right

The arithmetic of pixel.still, with a larger change: a sway, a drifting cloud or a slow light stays under it, a thing that goes from one place to another does not.

## What it does not see

INFO only: a long quiet view can be meant, and a sound or a voice may carry it. A picture that stands still counts too. A thing of nearly the luma of what lies behind it, or one smaller than a few tiles, can cross the picture without being seen. The limits come from one set of drawn videos; other kinds may need others.

## How to fix a finding

Let something happen in the scene, or shorten it.

## Tests

- `good_pixel_dull` in `crates/2d/src/calm.rs`: a film without the fault gives no finding.
- `bad_pixel_dull` in `crates/2d/src/calm.rs`: a film with the fault gives it, at the right time.
- `prop_pixel_dull` in `crates/2d/src/calm.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/pixel.dull__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/pixel.dull__bad.jsonl --only pixel.dull
INFO  pixel.dull  0.000-11.500 s  line 2
      only small changes for 11.5 s: at most one tile, or less than 0.4 percent of the picture, moves (10.0 s is the most)
      fix: let something happen in the scene, or shorten it
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
