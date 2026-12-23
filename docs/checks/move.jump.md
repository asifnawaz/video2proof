# move.jump

Nothing jumps. Grade: **INFO** (2D or pixels). Code: [crates/2d/src/frame.rs](../../crates/2d/src/frame.rs).

Needs 2D operations (ops). Without that the check is SKIP, not PASS.

## The law

An operation with an id does not move by more than share of the frame diagonal from one frame to the next, with no cut between.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `share` | 0.1 | of the diagonal | a tenth of the screen in one frame reads as a jump, not a move (choice) |

Change one in video2proof.toml:

```toml
[check."move.jump"]
share = 0.1
```

## Why a finding is right

The operation is followed by its id and its place among operations of that id; its corners are numbers, so the move between two samples is a difference. In a sparse film it is divided by the frames between the samples.

## What it does not see

INFO only: a fast whip is sometimes meant. An operation that appears or vanishes, or changes its id, is not followed. Operations without an id are not tested.

## How to fix a finding

Add frames in between, ease the move, or mark the cut in the header.

## Tests

- Golden film: `crates/2d/tests/golden/move.jump__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/move.jump__bad.jsonl --only move.jump
INFO  move.jump  0.400-0.500 s  line 7
      op:bus moves 600 px in one frame, and 220 px is 0.1 of the diagonal
      fix: add frames in between, ease the move, or mark the cut in the header
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
