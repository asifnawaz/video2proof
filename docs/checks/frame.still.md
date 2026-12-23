# frame.still

The picture changes. Grade: **INFO** (2D or pixels). Code: [crates/2d/src/frame.rs](../../crates/2d/src/frame.rs).

Needs 2D operations (ops). Without that the check is SKIP, not PASS.

## The law

The operations of the frame do not stay exactly the same for as long as still seconds.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `still` | 3 | s | a picture that does not move for this long loses most viewers (choice) |

Change one in video2proof.toml:

```toml
[check."frame.still"]
still = 3
```

## Why a finding is right

Two samples are the same when every operation of one equals the same operation of the other, number for number. A run of equal samples, each held to the next, is a time in which nothing was drawn differently: exact. The first sample that differs ends the run and starts the next one.

## What it does not see

INFO only: a title card or a held frame can be meant. Operations drawn identically are not told apart from operations that move by less than a rounding. Sound is not read.

## How to fix a finding

Move something, or end the shot.

## Tests

- `prop_frame_still` in `crates/2d/src/frame.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/frame.still__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/frame.still__bad.jsonl --only frame.still
INFO  frame.still  0.000-4.000 s  line 2
      nothing is drawn differently for 4.0 s (3.0 s is the most)
      fix: move something, or end the shot
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
