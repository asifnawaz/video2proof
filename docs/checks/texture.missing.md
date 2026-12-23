# texture.missing

Textures loaded. Grade: **FAIL** (3D). Code: [crates/3d/src/surface.rs](../../crates/3d/src/surface.rs).

Needs nodes in the samples; a node with a material. Without that the check is SKIP, not PASS.

## The law

Every texture of a material that is drawn did load.

## Limits

None of its own.

## Why a finding is right

A plain fact in the film: the recorder saw that the picture was not there when the node was drawn.

## What it does not see

It relies on the recorder. A texture that loaded with the wrong picture is not seen, and the node may lie outside the frame.

## How to fix a finding

Wait for all textures before the first frame, and check the path of the file.

## Tests

- `good_texture_missing` in `crates/3d/src/surface_tests.rs`: a film without the fault gives no finding.
- `bad_texture_missing` in `crates/3d/src/surface_tests.rs`: a film with the fault gives it, at the right time.
- `prop_texture_missing` in `crates/3d/src/surface_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/texture.missing__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/texture.missing__bad.jsonl --only texture.missing
FAIL  texture.missing  0.000-1.000 s  line 5
      texture "wood.png" (map) of material "crate" did not load, on "crate"
      fix: wait for all textures before the first frame, and check the path of the file
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
