# pixel.clip

Highlights are not burnt out. Grade: **INFO** (2D or pixels). Code: [crates/2d/src/pixels.rs](../../crates/2d/src/pixels.rs).

Needs decoded pixels (pixels). Without that the check is SKIP, not PASS.

## The law

Highlights are not burnt out: 10 percent or more of the pixels are not at code 255 for as long as hold seconds.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `share` | 0.1 | of the pixels | a tenth of the frame (choice) |
| `hold` | 0.5 | s | a flash of white is shorter than this (choice) |

Change one in video2proof.toml:

```toml
[check."pixel.clip"]
share = 0.1
```

## Why a finding is right

The recorder counts the pixels at code 255 in each decoded frame; a run of frames over share is a burnt time. Arithmetic on recorded numbers.

## What it does not see

INFO only: a white page is code 255 and can be meant. The count is of the picture as decoded, after the codec.

## How to fix a finding

Lower the highlights, or accept a white page.

## Tests

- Golden film: `crates/2d/tests/golden/pixel.clip__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/pixel.clip__bad.jsonl --only pixel.clip
INFO  pixel.clip  0.000-1.000 s  line 2
      highlights are burnt out for 1.0 s (0.5 s is the most)
      fix: lower the highlights, or accept a white page
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
