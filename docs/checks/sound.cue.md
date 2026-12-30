# sound.cue

A declared sound comes with its picture. Grade: **FAIL** (sound). Code: [crates/2d/src/sound.rs](../../crates/2d/src/sound.rs).

Needs the sound of a video (sound); declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

At each declared cue a sound begins no more than early seconds before and no more than late seconds after the picture.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `early` | 0.04 | s | EBU R37-2007, table 1: sound before picture, at most 40 ms at the output |
| `late` | 0.06 | s | EBU R37-2007, table 1: sound after picture, at most 60 ms at the output |

Change one in video2proof.toml:

```toml
[check."sound.cue"]
early = 0.04
```

## Why a finding is right

A sound begins where the level rises by 10 dB or more over the loudest step from 20 to 50 ms before. All such times within a quarter of a second of the cue are found. FAIL needs one of two things: silence all around the cue, or a sound that begins at the wrong time while none of its strength begins in the right one: all that is heard there is 12 dB weaker, or it is the end of the same sound and only falls. The time is known to one step of 5 ms, and that is the bound.

## What it does not see

Only what is declared is checked, with cues in the film or [[cue]] in the config: nobody can tell from a picture what should be heard. It hears that something begins, not whether it is the right sound. A sound that swells slowly, or one under a louder bed, is UNSURE.

## How to fix a finding

Move the sound to its picture.

## Tests

- `good_sound_cue` in `crates/2d/src/sound_tests.rs`: a film without the fault gives no finding.
- `bad_sound_cue` in `crates/2d/src/sound_tests.rs`: a film with the fault gives it, at the right time.
- `prop_sound_cue` in `crates/2d/src/sound_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/sound.cue__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/sound.cue__bad.jsonl --only sound.cue
FAIL  sound.cue  2.000-2.170 s  line 3
      the cue "cup" at 2 s: its sound begins 170 ms after it (60 is the most)
      fix: move the sound to its picture
UNSURE  sound.cue
      the cue "door" at 1 s: no clear beginning of a sound near it. It may swell slowly or lie under a louder one
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->

## On what it was tried

On 30 December 2026, with the default limits: 43 clips of speech in nine languages, one of noise, 14 pieces of music, 249 short sounds of desktop themes, editors and games, and 13 finished videos with a sound track, of which 11 are silent, all made by other people; and two sets of 120 films made by a script in four sizes, five frame rates, three rates of samples, one to six channels and four codecs, half of them with one planted fault. The first set showed faults in the program, so three things changed after it: how a constant offset is taken off (`sound.gap` had missed two silences), how `sound.stop` treats a fade, and the limit of `sound.click`. The numbers of planted faults are those of the second set.

Nobody declares cues in films that are lying about, so this was tried only on waves made by the tests: a knock from 200 ms before to 200 ms after the picture, over noise of different strength. There was no wrong verdict; a sound that is a little too early and still rings may be UNSURE.
