# spin.alias

Spins turn the right way. Grade: **FAIL** (3D). Code: [crates/3d/src/rig.rs](../../crates/3d/src/rig.rs).

Needs declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

A declared spin moves by less than half a repeat from one frame to the next, so it does not look still, slow or backwards.

## Limits

None of its own.

## Why a finding is right

A shape that looks the same after 1/fold of a turn moves by fold x turns / fps repeats a frame. The eye joins each frame to the nearest look-alike. That is the true one only when the step is under half a repeat (sampling theorem); at half it is undecided, and above it another one is nearer. No rounding matters: it is one product and one division.

## What it does not see

Arithmetic on the declared numbers: whether the thing does turn at that speed is not tested. Motion blur makes the effect weaker in a real video.

## How to fix a finding

Turn slower, use fewer spokes, or break the symmetry with one spoke that looks different.

## Tests

- `good_spin_alias` in `crates/3d/src/rig_tests.rs`: a film without the fault gives no finding.
- `bad_spin_alias` in `crates/3d/src/rig_tests.rs`: a film with the fault gives it, at the right time.
- `prop_spin_alias` in `crates/3d/src/rig_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/spin.alias__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/spin.alias__bad.jsonl --only spin.alias
FAIL  spin.alias  0.000-1.000 s  line 4
      "node:wheel" moves 0.90 repeats a frame (6 fold, 0.6 turns a second at 4 fps) and seems to turn backwards
      fix: turn slower, use fewer spokes, or break the symmetry with one spoke that looks different
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
