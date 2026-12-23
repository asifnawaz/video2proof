# text.size

Text is big enough. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/legible.rs](../../crates/2d/src/legible.rs).

Needs 2D operations (ops). Without that the check is SKIP, not PASS.

## The law

Settled text has a font size of at least min_share of the frame height.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `min_share` | 0.02 | of frame height | no standard fits all screens: this default only gives INFO (choice). A FAIL needs the user's own number |
| `tol` | 0.5 | px | half a pixel: nobody can see less (choice) |
| `hold` | 0.3 | s | shorter moments are part of a move (choice) |

Change one in video2proof.toml:

```toml
[check."text.size"]
min_share = 0.02
```

## Why a finding is right

The font size is a number in the recording, linear between samples, so the time it is under the limit is where a linear function is above 0, solved exactly up to rounding. The limit is the user's own number, or an INFO default.

## What it does not see

The font size, not the size of the letters on screen: a font with small letters looks smaller. Fading text is not tested.

## How to fix a finding

Make the text larger.

## Tests

- `good_text_size` in `crates/2d/src/legible.rs`: a film without the fault gives no finding.
- `bad_text_size` in `crates/2d/src/legible.rs`: a film with the fault gives it, at the right time.
- `prop_text_size` in `crates/2d/src/legible.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/text.size__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/text.size__bad.jsonl --only text.size
INFO  text.size  0.000-1.000 s  line 2
      "Mind the gap" is set at 24.0 px, and 38.4 px (0.02 of the frame height) is the least
      fix: make the text larger
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
