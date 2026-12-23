# pixel.flash

No more than three flashes in a second. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/pixels.rs](../../crates/2d/src/pixels.rs).

Needs decoded pixels (pixels). Without that the check is SKIP, not PASS.

## The law

At no time do cells that make up more than a quarter of a 10 degree field of view, wherever in the frame it lies, each go through more than three flashes (pairs of opposing luminance changes of 0.10 or more, the darker state under 0.80) within one second.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `change` | 0.1 | relative luminance | WCAG 2.2 SC 2.3.1, general flash: 10 percent or more of the maximum relative luminance |
| `dark` | 0.8 | relative luminance | WCAG 2.2 SC 2.3.1, general flash: the darker image is below 0.80 |
| `area` | 0.25 | of the field | WCAG 2.2 SC 2.3.1: flashes on no more than 25 percent of any 10 degree visual field pass |
| `field` | 341 | px of a 1024 px wide screen | WCAG 2.2, note 1 to the flash thresholds: 341 x 256 px on a screen of 1024 x 768 is a good estimate of 10 degrees. The height follows from the width |

Change one in video2proof.toml:

```toml
[check."pixel.flash"]
change = 0.1
```

## Why a finding is right

For each cell the series of mean relative luminance is cut into its turning points; a change is a swing between two neighbouring turning points of at least change with the darker one under dark (a ramp over several frames is one change, a wiggle under change is none). A flash is a pair of opposing changes, so more than three flashes in a second is a chain of eight alternating changes within less than one second. The film is taken to fill a screen of 1024 x 768 px as far as its shape lets it, and the field of view is a rectangle of 341 x 256 px there. The share of the field that flashes is linear in each direction while no edge of the field passes an edge of a cell, so it is largest at a place where edges meet, and all those places are tried. This is arithmetic on the recorded numbers, frame by frame.

## What it does not see

This is not a medical clearance and not a certification. Red flashes, the second half of the WCAG rule, are not tested. A cell is a mean: a flash finer than a cell or a weak one is missed, and a cell counts whole when only a part of it flashes, so the area is known to one cell. The size of the field is an estimate for a film that fills the screen; set field for a film that is watched from nearer (smaller) or shown small (larger). Needs one sample per frame.

## How to fix a finding

Slow the flicker to three flashes a second or fewer, lower the contrast of the flicker below 0.10, or keep it under a quarter of any third of the picture.

## Tests

- `good_pixel_flash` in `crates/2d/src/pixels.rs`: a film without the fault gives no finding.
- `bad_pixel_flash` in `crates/2d/src/pixels.rs`: a film with the fault gives it, at the right time.
- `prop_pixel_flash` in `crates/2d/src/pixels.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/pixel.flash__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/pixel.flash__bad.jsonl --only pixel.flash
FAIL  pixel.flash  0.100-1.000 s  line 3
      100 percent of a 10 degree field of view flashes more than three times in a second (up to 4 flashes in one second)
      fix: slow the flicker to three flashes a second or fewer, lower the contrast of the flicker below 0.10, or keep it under a quarter of any third of the picture
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
