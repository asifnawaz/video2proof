# pixel.rest

The picture comes to rest somewhere. Grade: **INFO** (2D or pixels). Code: [crates/2d/src/calm.rs](../../crates/2d/src/calm.rs).

Needs decoded pixels (pixels). Without that the check is SKIP, not PASS.

## The law

A film of at least film seconds has a stretch of rest seconds or more in which, at every frame, the tiles whose mean luma is more than change levels away from what it was back seconds earlier are a single one, or make up less than share of the picture.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `rest` | 1 | s | time to take in a picture (choice, from 250 finished videos) |
| `film` | 5 | s | a shorter film may be one move (choice) |
| `share` | 0.004 | of the picture | 4 tiles of 1200, the size of a small detail (choice, from 250 finished videos) |
| `change` | 8 | luma levels | over a sway or a drifting cloud (choice, from 250 finished videos) |
| `back` | 0.25 | s | long enough for a slow move to show, short enough to tell when it stops (choice) |

Change one in video2proof.toml:

```toml
[check."pixel.rest"]
rest = 1
```

## Why a finding is right

The arithmetic of pixel.dull. All such stretches are found, and the longest of them is shorter than rest.

## What it does not see

INFO only: weather, water, a crowd or a camera that travels keeps a film in motion, and that can be meant. A film with parts that have no tiles is UNSURE when the rest of it has no calm stretch.

## How to fix a finding

Hold the picture for a second after something has happened, or let the background move less.

## Tests

- `good_pixel_rest` in `crates/2d/src/calm.rs`: a film without the fault gives no finding.
- `bad_pixel_rest` in `crates/2d/src/calm.rs`: a film with the fault gives it, at the right time.
- `prop_pixel_rest` in `crates/2d/src/calm.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/pixel.rest__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/pixel.rest__bad.jsonl --only pixel.rest
INFO  pixel.rest  0.000-6.000 s  line 2
      the picture never rests: its longest calm stretch lasts 0.2 s (1.0 s is the least)
      fix: hold the picture for a second after something has happened, or let the background move less
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
