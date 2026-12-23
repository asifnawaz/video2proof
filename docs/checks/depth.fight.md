# depth.fight

Surfaces do not fight for depth. Grade: **FAIL** (3D). Code: [crates/3d/src/surface.rs](../../crates/3d/src/surface.rs).

Needs a camera; nodes in the samples; a node with a mesh; a node with a material. Without that the check is SKIP, not PASS.

## The law

Two surfaces that look different do not share one step of the depth buffer where they are seen.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `steps` | 0.5 | depth steps | physical fact: closer than half a step, at least half of the pixels get the same number for both |
| `area` | 16 | pixels | choice: a patch of 4 by 4 pixels can be seen to flicker |

Change one in video2proof.toml:

```toml
[check."depth.fight"]
steps = 0.5
```

## Why a finding is right

Depth after projection is linear on the screen for each triangle, so the difference of two of them is too. The part of their common area where it is under the limit is cut out exactly, as a polygon, and its rim is moved in by half the diagonal of a pixel: the pixels whose middle lies in the patch cover what is left, so there are at least so many. From that all parts are taken where another surface is nearer by over two steps, each moved out by the same length and counted in full. So the reported number is the least that is seen. One step is 1 / (2^bits - 1) of the depth range, the same as z^2 (far - near) / (near far 2^bits) at distance z.

## What it does not see

Two materials that are the same in everything that the film says of them (colour, light, textures) give UNSURE: where two such walls lie in one plane, nobody sees which one wins. Needs depth_bits, so nothing is said about a float depth buffer. Only true meshes with opaque materials, a depth test and no depth offset. Where one of the two writes no depth or has holes, the answer is UNSURE: the order of drawing decides. Two triangles with the same three corners give the same numbers and do not fight. A patch that is made of triangles smaller than 2 pixels is not found. When things in front cover the patch in part, the answer may be UNSURE. A logarithmic depth buffer is not known to the format.

## How to fix a finding

Move one surface off the other, set a depth offset on the material, or raise near.

## Tests

- `good_depth_fight` in `crates/3d/src/surface_tests.rs`: a film without the fault gives no finding.
- `bad_depth_fight` in `crates/3d/src/surface_tests.rs`: a film with the fault gives it, at the right time.
- `prop_depth_fight` in `crates/3d/src/surface_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/depth.fight__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/depth.fight__bad.jsonl --only depth.fight
FAIL  depth.fight  0.500-1.000 s  line 10
      "poster" and "wall" lie in one depth step on at least 16267 pixels and will flicker (limit 16), worst at 0.500 s
      fix: move one surface off the other, set a depth offset on the material, or raise near
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
