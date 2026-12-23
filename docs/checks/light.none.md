# light.none

Lit things have light. Grade: **FAIL** (3D). Code: [crates/3d/src/surface.rs](../../crates/3d/src/surface.rs).

Needs nodes in the samples; a node with a material; recorded lights. Without that the check is SKIP, not PASS.

## The law

While a material that needs light is drawn, something gives light, apart from moments shorter than hold, a dark start and times that are declared dark.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `hold` | 1 | s | a shorter darkness is a fade or a blink that is meant (choice). A film that is dark whenever something lit is drawn fails at any length |

Change one in video2proof.toml:

```toml
[check."light.none"]
hold = 1
```

## Why a finding is right

Rendering equation: the light that leaves a surface is what it emits plus a share of what arrives. When no light has an intensity over 0 and nothing drawn is emissive, nothing arrives, so a surface that emits nothing is black.

## What it does not see

A film that starts dark and in which a light comes on later is told as INFO: that is how a lamp is switched on. One lamp that points elsewhere, or is too far away, already passes. How bright the picture is, and where shadows fall, is not tested. An environment map must be listed as a light of kind environment, or as own_light of its material. A surface that lets light through, or has a shader of its own, may not be black: UNSURE.

## How to fix a finding

Add a light or an environment map, use a material that needs no light, or declare the time as dark in the intent.

## Tests

- `good_light_none` in `crates/3d/src/surface_tests.rs`: a film without the fault gives no finding.
- `bad_light_none` in `crates/3d/src/surface_tests.rs`: a film with the fault gives it, at the right time.
- `prop_light_none` in `crates/3d/src/surface_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/light.none__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/light.none__bad.jsonl --only light.none
FAIL  light.none  1.000-2.000 s  line 7
      nothing gives light, so "crate" is black
      fix: add a light or an environment map, use a material that needs no light, or declare the time as dark in the intent
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
